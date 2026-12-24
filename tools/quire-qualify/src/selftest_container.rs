//! `quire selftest` in a container with no network (FR-047-AC-16): a build of
//! this source must pass every shipped test there, and the same run must fail
//! when one fault is seeded in the program.
//!
//! It verifies a source build, not a release.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ix_trace_rs::implements;
use serde_json::Value;

use crate::{read, Error, Result};

/// The seeded fault: the name of the diagnostic for a type no module declares.
const NEEDLE: &str = "UnknownArchetype";
const REPLACEMENT: &str = "UnknownArchetypX";
/// The shipped test that must notice it.
const NOTICED_BY: &str = "it_050_unknown_archetype_reports_unknown";

/// Build, stage, and run the rehearsal of the checkout at `root`. Returns the
/// lines that state what was observed.
#[implements("FR-047-AC-16")]
pub fn run(root: &Path) -> Result<String> {
    let list = text(&root.join("selftest-tests.txt"))?;
    let tests = list
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(' '))
        .collect::<Vec<_>>();
    let targets = tests
        .iter()
        .map(|(target, _)| *target)
        .collect::<BTreeSet<_>>();

    let built = cargo(
        root,
        &["build", "--release", "-p", "quire-cli", "--bin", "quire"],
        false,
    )?;
    let program = executable(&built, "bin", "quire")?;
    // The stage sits beside the build output, which the caller owns.
    let stage = program
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| refused("the built program has no target folder"))?
        .join("verify-selftest-container");
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(write_error(&stage))?;
    }
    fs::create_dir_all(&stage).map_err(write_error(&stage))?;
    let installed = stage.join("quire");
    fs::copy(&program, &installed).map_err(write_error(&installed))?;

    let stated = output(Command::new(&installed).arg("--version"))?;
    // `quire 1.2.3 (engine 4.5.6)`: the record holds the line, the cache the version.
    let stated = stated.trim();
    let version = stated
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| refused(format!("no version in {stated:?}")))?;
    let cache = stage.join(format!(
        "cache/quire/selftest/v{version}/{}-unknown-linux-gnu",
        std::env::consts::ARCH
    ));
    fs::create_dir_all(&cache).map_err(write_error(&cache))?;
    let mut arguments = vec!["test", "--release", "--no-run", "-p", "quire-cli"];
    for target in &targets {
        arguments.extend(["--test", target]);
    }
    let messages = cargo(root, &arguments, true)?;
    for target in &targets {
        let runner = executable(&messages, "test", target)?;
        let staged = cache.join(target);
        fs::copy(&runner, &staged).map_err(write_error(&staged))?;
    }

    let faulted = stage.join("quire-faulted");
    let mut bytes = read(&installed)?;
    let seeded = seed(&mut bytes, NEEDLE, REPLACEMENT)?;
    // A copy first, so that the faulted file is executable too.
    fs::copy(&installed, &faulted).map_err(write_error(&faulted))?;
    fs::write(&faulted, bytes).map_err(write_error(&faulted))?;

    let image = format!("quire-selftest-rehearsal:{}", std::process::id());
    status(
        Command::new("docker")
            .args(["build", "--tag", &image, "--file"])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("selftest.Dockerfile"))
            .arg(&stage),
    )?;
    let expected = tests.iter().map(|(_, name)| *name).collect::<Vec<_>>();
    let verdict = rehearse(&image, &stage, &faulted, stated, &expected);
    let removed = status(Command::new("docker").args(["image", "rm", &image]));
    let failed = verdict?;
    removed?;
    Ok(format!(
        "self-test of {stated}: {count} of {count} passed\n\
         seeded fault: {NEEDLE:?} -> {REPLACEMENT:?}, {seeded} place(s)\n\
         self-test of the faulted program failed: {failed:?}",
        count = expected.len()
    ))
}

/// Run the unaltered and the faulted program. Returns the tests the fault failed.
fn rehearse(
    image: &str,
    stage: &Path,
    faulted: &Path,
    stated: &str,
    expected: &[&str],
) -> Result<Vec<String>> {
    let (clean, record) = selftest(image, &stage.join("clean"), None)?;
    let failed = failed_tests(&record, stated, expected)?;
    if !clean || !failed.is_empty() {
        return Err(refused(format!(
            "the self-test of the unaltered program did not pass: {failed:?}"
        )));
    }
    let (passed, record) = selftest(image, &stage.join("faulted"), Some(faulted))?;
    let failed = failed_tests(&record, stated, expected)?;
    if passed {
        return Err(refused("the self-test of the faulted program passed"));
    }
    require_noticed(&record, NOTICED_BY, REPLACEMENT)?;
    Ok(failed)
}

/// Require that `test` ran, failed and reported the `seeded` text. A timeout or
/// a runner that did not start shows nothing about the fault.
#[implements("FR-047-AC-16")]
pub fn require_noticed(record: &Value, test: &str, seeded: &str) -> Result<()> {
    let result = record["results"]
        .as_array()
        .and_then(|results| results.iter().find(|result| result["id"] == test))
        .ok_or_else(|| refused(format!("the record has no result for {test}")))?;
    if result["status"] != "fail" {
        return Err(refused(format!(
            "{test} did not fail on the seeded fault: its status is {}",
            result["status"]
        )));
    }
    let stated = ["detail", "stderr"].iter().any(|field| {
        result[*field]
            .as_str()
            .is_some_and(|text| text.contains(seeded))
    });
    if !stated {
        return Err(refused(format!("{test} failed without stating {seeded:?}")));
    }
    Ok(())
}

/// Run `selftest --run` with no network. Returns whether it exited 0, and the
/// run record copied out to `into`.
fn selftest(image: &str, into: &Path, replace: Option<&Path>) -> Result<(bool, Value)> {
    let name = format!("quire-selftest-rehearsal-{}", std::process::id());
    let mut command = Command::new("docker");
    command.args(["run", "--network", "none", "--name", &name]);
    if let Some(program) = replace {
        let mut mount = program.as_os_str().to_owned();
        mount.push(":/usr/local/bin/quire:ro");
        command.args([OsStr::new("--volume"), &mount]);
    }
    let ran = command
        .args([
            image,
            "quire",
            "selftest",
            "--run",
            "--out",
            "/tmp/record.json",
            "--kit",
            "/tmp/kit.md",
        ])
        .stdout(Stdio::null())
        .status()
        .map_err(start_error("docker"))?;
    fs::create_dir_all(into).map_err(write_error(into))?;
    let copied = ["record.json", "kit.md"].iter().try_for_each(|file| {
        status(
            Command::new("docker")
                .args(["cp", &format!("{name}:/tmp/{file}")])
                .arg(into.join(file)),
        )
    });
    status(
        Command::new("docker")
            .args(["rm", &name])
            .stdout(Stdio::null()),
    )?;
    copied?;
    let path = into.join("record.json");
    let record = serde_json::from_slice(&read(&path)?)
        .map_err(|error| refused(format!("parse {}: {error}", path.display())))?;
    Ok((ran.success(), record))
}

/// The tests a record does not report as passed. A record of another version,
/// or without exactly one result for each shipped test, is refused.
#[implements("FR-047-AC-16")]
pub fn failed_tests(record: &Value, stated: &str, expected: &[&str]) -> Result<Vec<String>> {
    if record["toolVersion"].as_str() != Some(stated) {
        return Err(refused(format!(
            "the record names version {}",
            record["toolVersion"]
        )));
    }
    let results = record["results"]
        .as_array()
        .ok_or_else(|| refused("the record has no results"))?;
    let named = results
        .iter()
        .filter_map(|result| result["id"].as_str())
        .collect::<BTreeSet<_>>();
    if results.len() != expected.len() || named != expected.iter().copied().collect() {
        return Err(refused(
            "the record does not hold one result for each shipped test",
        ));
    }
    Ok(results
        .iter()
        .filter(|result| result["status"] != "pass")
        .filter_map(|result| result["id"].as_str().map(str::to_owned))
        .collect())
}

/// Overwrite every `needle` in `bytes` with a `replacement` of the same length.
/// Returns the number of places; none is refused, so a fault is never assumed.
#[implements("FR-047-AC-16")]
pub fn seed(bytes: &mut [u8], needle: &str, replacement: &str) -> Result<usize> {
    if needle.len() != replacement.len() || needle.is_empty() || needle == replacement {
        return Err(refused(
            "a fault replaces text with other text of the same length",
        ));
    }
    let mut places = 0;
    let mut at = 0;
    while let Some(window) = bytes.get_mut(at..at + needle.len()) {
        if window == needle.as_bytes() {
            window.copy_from_slice(replacement.as_bytes());
            places += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    if places == 0 {
        return Err(refused(format!("the program does not hold {needle:?}")));
    }
    Ok(places)
}

/// The messages of one Cargo build. `runners` marks a self-test runner build.
fn cargo(root: &Path, arguments: &[&str], runners: bool) -> Result<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.current_dir(root).args(arguments).args([
        "--locked",
        "-j",
        "4",
        "--message-format=json",
    ]);
    if runners {
        command.env("QUIRE_SELFTEST_RUNNER_BUILD", "1");
    }
    output(&mut command)
}

/// The executable Cargo reported for the target `name` of kind `kind`.
fn executable(messages: &str, kind: &str, name: &str) -> Result<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact"
                && message["target"]["name"] == name
                && message["target"]["kind"][0] == kind
        })
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .ok_or_else(|| refused(format!("Cargo reported no {kind} executable {name}")))
}

/// Standard output of a command that must succeed.
fn output(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let done = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(start_error(&program))?;
    if !done.status.success() {
        return Err(refused(format!("{command:?} ended with {}", done.status)));
    }
    String::from_utf8(done.stdout).map_err(|error| refused(format!("{command:?}: {error}")))
}

fn status(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(start_error(&program))?;
    if !status.success() {
        return Err(refused(format!("{command:?} ended with {status}")));
    }
    Ok(())
}

fn text(path: &Path) -> Result<String> {
    String::from_utf8(read(path)?).map_err(|error| refused(format!("{}: {error}", path.display())))
}

fn refused(reason: impl Into<String>) -> Error {
    Error::SelftestRehearsal {
        reason: reason.into(),
    }
}

fn start_error(program: &str) -> impl FnOnce(io::Error) -> Error {
    let program = program.to_owned();
    move |source| Error::StartProgram { program, source }
}

fn write_error(path: &Path) -> impl FnOnce(io::Error) -> Error {
    let path = path.to_path_buf();
    move |source| Error::Write { path, source }
}
