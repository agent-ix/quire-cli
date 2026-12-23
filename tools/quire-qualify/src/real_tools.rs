//! The recorded run of the export tests that need real converters.
//!
//! This is the only module of the package that starts processes. It starts each
//! program directly, never through a shell.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitStatus};

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use syn::punctuated::Punctuated;
use syn::{Attribute, Item, LitStr, Token};

use crate::{read, Error, Result};

const SUITE: &str = "SUITE-004";

/// Each export test target, with its live-tool tests that carry no `#[ignore]`.
const TARGETS: [(&str, &[&str]); 3] = [
    (
        "cli_export",
        &["real_exports_give_equal_text_and_structure_across_directories_and_zones"],
    ),
    (
        "nfr010_mmdr_network",
        &["real_mmdr_completes_without_opening_network_sockets_for_each_guaranteed_type"],
    ),
    (
        "tc_fr035_pdf_diagram_width",
        &["real_pdf_scales_a_wide_diagram_to_the_text_area_and_keeps_a_narrow_one"],
    ),
];

/// Every program the tests or the record need, with its version argument.
const TOOLS: [(&str, &str); 14] = [
    ("bwrap", "--version"),
    ("cargo", "--version"),
    ("engineering-assurance", "--version"),
    ("git", "--version"),
    ("mmdr", "--version"),
    ("pandoc", "--version"),
    ("pdfimages", "-v"),
    ("pdfinfo", "-v"),
    ("pdftotext", "-v"),
    ("python3", "--version"),
    ("quoin", "--version"),
    ("strace", "--version"),
    ("typst", "--version"),
    ("unzip", "-v"),
];

/// One export test that needs real converters.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveTest {
    pub target: String,
    pub name: String,
    pub trace_ids: Vec<String>,
    pub ignored: bool,
}

/// How one test ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Pass,
    /// It ran and failed.
    Failed,
    /// It did not run, or printed no result line; the reason.
    NotExecuted(String),
}

#[derive(Debug, Serialize)]
struct Record {
    entries: Vec<Entry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    symbol: String,
    trace_ids: Vec<String>,
    outcome: &'static str,
    config: Config,
}

#[derive(Debug, Serialize)]
struct Config {
    tool_versions: String,
    source_commit: String,
    fixtures: &'static str,
    test_source: String,
    command: String,
    execution_state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    package: Package,
}

#[derive(Debug, Deserialize)]
struct Package {
    version: String,
}

/// The ignored tests of `source` and its tests that `named` lists, with the
/// criterion ids of their `#[trace]` attributes.
#[implements("FR-025-AC-7")]
pub fn select(target: &str, source: &str, named: &[&str]) -> Result<Vec<LiveTest>> {
    let file = syn::parse_file(source).map_err(|source| Error::ParseRustInput { source })?;
    let mut tests = Vec::new();
    for item in &file.items {
        let Item::Fn(function) = item else { continue };
        let has = |name: &str| function.attrs.iter().any(|a| a.path().is_ident(name));
        let name = function.sig.ident.to_string();
        let ignored = has("ignore");
        if !has("test") || !(ignored || named.contains(&name.as_str())) {
            continue;
        }
        let trace_ids = trace_ids(&function.attrs)?;
        if trace_ids.is_empty() {
            return Err(Error::UntracedLiveTest {
                test: format!("{target}::{name}"),
            });
        }
        tests.push(LiveTest {
            target: target.to_owned(),
            name,
            trace_ids,
            ignored,
        });
    }
    let missing: Vec<String> = named
        .iter()
        .filter(|name| !tests.iter().any(|t| !t.ignored && t.name == **name))
        .map(|name| format!("{target}::{name}"))
        .collect();
    if missing.is_empty() {
        Ok(tests)
    } else {
        Err(Error::MissingLiveTests { tests: missing })
    }
}

fn trace_ids(attributes: &[Attribute]) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for attribute in attributes.iter().filter(|a| a.path().is_ident("trace")) {
        let literals = attribute
            .parse_args_with(Punctuated::<LitStr, Token![,]>::parse_terminated)
            .map_err(|source| Error::ParseRustInput { source })?;
        ids.extend(literals.iter().map(LitStr::value));
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// The outcome of `name` in what `cargo test` printed.
#[implements("FR-025-AC-8")]
#[must_use]
pub fn outcome(output: &str, name: &str) -> Outcome {
    let result = output.lines().find_map(|line| {
        line.trim()
            .strip_prefix("test ")?
            .strip_prefix(name)?
            .strip_prefix(" ... ")
    });
    match result {
        Some("ok") => Outcome::Pass,
        Some("FAILED") => Outcome::Failed,
        _ => Outcome::NotExecuted("cargo printed no result line for this test".to_owned()),
    }
}

/// Run the live-tool tests of the repository at `root`, record them with
/// `quoin evidence record`, and fail unless every one passed.
#[implements("FR-025-AC-8")]
pub fn run(root: &Path) -> Result<String> {
    let mut tests = Vec::new();
    for (target, named) in TARGETS {
        let source = String::from_utf8_lossy(&read(&root.join(source_path(target)))?).into_owned();
        tests.extend(select(target, &source, named)?);
    }
    let version = app_version(root)?;

    let mut versions = BTreeMap::new();
    let mut missing = Vec::new();
    for (tool, argument) in TOOLS {
        match tool_version(tool, argument) {
            Ok(version) => versions.insert(tool, version),
            Err(reason) => {
                missing.push(reason);
                versions.insert(tool, "unavailable".to_owned())
            }
        };
    }
    let tool_versions =
        serde_json::to_string(&versions).map_err(|source| Error::EncodeRecord { source })?;
    let commit = first_line(
        Command::new("git")
            .current_dir(root)
            .args(["rev-parse", "HEAD"]),
    )
    .unwrap_or_else(|_| "unavailable".to_owned());

    let mut entries = Vec::new();
    let mut add = |test: &LiveTest, command: &str, outcome: Outcome| {
        let (state, error) = match outcome {
            Outcome::Pass => ("executed", None),
            Outcome::Failed => (
                "executed",
                Some("real-tool test failed; see the output of its command".to_owned()),
            ),
            Outcome::NotExecuted(reason) => ("not-executed", Some(reason)),
        };
        entries.push(Entry {
            symbol: format!("{}::{}", test.target, test.name),
            trace_ids: test.trace_ids.clone(),
            outcome: if error.is_none() { "pass" } else { "error" },
            config: Config {
                tool_versions: tool_versions.clone(),
                source_commit: commit.clone(),
                fixtures: "tests/fixtures/export",
                test_source: source_path(&test.target),
                command: command.to_owned(),
                execution_state: state,
                error,
            },
        });
    };
    // A nonzero `cargo` fails the run even when every selected test printed
    // `ok`: a test `select` does not see can fail, or the binary can crash.
    let mut cargo_failure = None;
    if missing.is_empty() {
        for group in groups(&tests) {
            let arguments = cargo_arguments(&group);
            let command = format!("cargo {}", arguments.join(" "));
            println!("Focused command: {command}");
            let (output, status) = cargo_output(root, &arguments)?;
            println!("{output}");
            if !status.success() {
                cargo_failure.get_or_insert((command.clone(), status));
            }
            for test in group {
                add(test, &command, outcome(&output, &test.name));
            }
        }
    } else {
        for test in &tests {
            add(
                test,
                "not run: a required tool is unavailable",
                Outcome::NotExecuted(missing.join("; ")),
            );
        }
    }

    let failed = entries.iter().filter(|e| e.outcome != "pass").count();
    let total = entries.len();
    record(root, &version, &Record { entries })?;
    if failed > 0 {
        Err(Error::LiveTestsFailed { failed, total })
    } else if let Some((command, status)) = cargo_failure {
        Err(Error::CargoFailed { command, status })
    } else {
        Ok(format!("{SUITE}: {total} real-tool tests passed"))
    }
}

fn source_path(target: &str) -> String {
    format!("tests/{target}.rs")
}

/// The ignored tests of a target run in one command, each named test in its own.
fn groups(tests: &[LiveTest]) -> Vec<Vec<&LiveTest>> {
    let mut groups = Vec::new();
    for (target, _) in TARGETS {
        let ignored: Vec<_> = tests
            .iter()
            .filter(|t| t.ignored && t.target == target)
            .collect();
        if !ignored.is_empty() {
            groups.push(ignored);
        }
    }
    groups.extend(tests.iter().filter(|t| !t.ignored).map(|t| vec![t]));
    groups
}

fn cargo_arguments<'a>(group: &[&'a LiveTest]) -> Vec<&'a str> {
    let Some(first) = group.first() else {
        return Vec::new();
    };
    let mut arguments = vec!["test", "--locked", "--test", &first.target, "--"];
    if first.ignored {
        arguments.push("--ignored");
    } else {
        arguments.extend(["--exact", &first.name]);
    }
    arguments
}

/// Everything `cargo` printed, and how it ended.
fn cargo_output(root: &Path, arguments: &[&str]) -> Result<(String, ExitStatus)> {
    let output = Command::new(program("cargo"))
        .current_dir(root)
        .args(arguments)
        .output()
        .map_err(|source| Error::StartProgram {
            program: "cargo".to_owned(),
            source,
        })?;
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok((printed, output.status))
}

/// `CARGO` and `QUOIN` select another executable, as in the Makefile.
fn program(tool: &str) -> String {
    let variable = match tool {
        "cargo" => "CARGO",
        "quoin" => "QUOIN",
        _ => return tool.to_owned(),
    };
    std::env::var(variable).unwrap_or_else(|_| tool.to_owned())
}

fn tool_version(tool: &str, argument: &str) -> std::result::Result<String, String> {
    first_line(Command::new(program(tool)).arg(argument))
        .map_err(|reason| format!("{tool}: {reason}"))
}

/// The first line a program prints on success, on either stream.
fn first_line(command: &mut Command) -> std::result::Result<String, String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot start: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = stdout.lines().chain(stderr.lines()).find(|l| !l.is_empty());
    match line {
        Some(line) if output.status.success() => Ok(line.to_owned()),
        _ => Err(format!("version command ended with {}", output.status)),
    }
}

fn app_version(root: &Path) -> Result<String> {
    let path = root.join("Cargo.toml");
    let text = String::from_utf8_lossy(&read(&path)?).into_owned();
    let manifest: Manifest =
        toml::from_str(&text).map_err(|source| Error::ParseManifest { path, source })?;
    Ok(manifest.package.version)
}

fn record(root: &Path, version: &str, record: &Record) -> Result<()> {
    let mut results = tempfile::NamedTempFile::new().map_err(|source| Error::Write {
        path: std::env::temp_dir(),
        source,
    })?;
    let text = serde_json::to_string(record).map_err(|source| Error::EncodeRecord { source })?;
    writeln!(results, "{text}").map_err(|source| Error::Write {
        path: results.path().to_path_buf(),
        source,
    })?;
    let status = Command::new(program("quoin"))
        .args(["evidence", "record", "--suite", SUITE, "--tool"])
        .arg(format!("quire-cli test-export-real {version}"))
        .args(["--adapter", "entries", "--kind", "Integration", "--repo"])
        .arg(root)
        .arg("--results")
        .arg(results.path())
        .status()
        .map_err(|source| Error::StartProgram {
            program: "quoin".to_owned(),
            source,
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::RecordRefused { status })
    }
}
