//! List and run the configured self-tests against the installed `quire` binary.
//!
//! The tests are a configured subset of the normal suite
//! (`selftest-tests.txt`). A release ships one runner executable per listed
//! test target; this command runs them with `QUIRE_SELFTEST_BINARY` naming
//! itself. It makes no network request.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context};
use clap::{ArgGroup, Parser};
use ix_cli_kit::evidence_kit::{
    self, AnomalySet, CaseResult, DocumentSource, RunRecord, Status as CaseStatus, Tool,
    ValidationInputs,
};
use ix_trace_rs::implements;

use crate::commands::{failure, Ctx};
use quire_cli::{io, safety};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
/// How long output is still read after the runner and its group are gone.
const DRAIN_GRACE: Duration = Duration::from_secs(2);
/// The target triple this binary, and so its matching runners, were built for.
const TARGET: &str = env!("QUIRE_TARGET");

struct SelfTestCase {
    target: &'static str,
    id: &'static str,
    criteria: &'static [&'static str],
}

include!(concat!(env!("OUT_DIR"), "/selftest_cases.rs"));
include!(concat!(env!("OUT_DIR"), "/anomaly_documents.rs"));
include!(concat!(env!("OUT_DIR"), "/validation_documents.rs"));
include!(concat!(env!("OUT_DIR"), "/criterion_statements.rs"));

/// The claimed functions of the tool evidence kit and their tests.
const FUNCTIONS: &str = include_str!("../../selftest-kit.json");

#[derive(Parser, Debug)]
#[command(group(
    ArgGroup::new("action")
        .required(true)
        .multiple(false)
        .args(["list", "run"])
))]
pub struct Args {
    /// List the configured self-tests.
    #[arg(long, group = "action")]
    list: bool,

    /// Run every configured test, or only the tests selected with `--case`.
    #[arg(long, group = "action")]
    run: bool,

    /// Select a test by id. Repeatable; duplicate ids run only once.
    #[arg(long, value_name = "CASE_ID", requires = "run")]
    case: Vec<String>,

    /// Also write the run record to this path.
    #[arg(long, value_name = "FILE", requires = "run")]
    out: Option<PathBuf>,

    /// Also write the tool evidence kit to this new file.
    #[arg(long, value_name = "PATH", requires = "run")]
    kit: Option<PathBuf>,
}

enum Destination {
    Explicit(PathBuf),
    EvidenceStore {
        canonical: PathBuf,
        output: Option<PathBuf>,
    },
}

#[implements("FR-047-AC-1", "FR-047-AC-2", "FR-047-AC-3")]
#[implements("FR-047-AC-6", "FR-047-AC-8", "FR-047-AC-13")]
#[implements("FR-047-AC-15", "FR-053-AC-2")]
pub fn run(_ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    if args.list {
        return list_cases();
    }
    if !args.run {
        bail!("choose either --list or --run");
    }
    for (argument, path) in [("--out", &args.out), ("--kit", &args.kit)] {
        if let Some(path) = path {
            safety::reject_dotdot(argument, &path.to_string_lossy())?;
        }
    }
    let selected = select_cases(SELF_TEST_CASES, &args.case).map_err(failure::invalid)?;
    ensure_supported_platform(std::env::consts::OS)?;
    let runners = runner_directory().map_err(failure::invalid)?;
    require_runners(&selected, &runners).map_err(failure::invalid)?;

    let timestamp = timestamp_rfc3339()?;
    let destination = destination(args.out.as_deref(), &timestamp).map_err(failure::invalid)?;
    if let Some(kit) = &args.kit {
        require_new_kit(kit, args.out.as_deref(), destination.retained_path())
            .map_err(failure::invalid)?;
    }
    // The record can be published; retain the file name without local directories.
    let location = destination
        .retained_path()
        .file_name()
        .context("self-test run record destination has no file name")
        .map_err(failure::invalid)?
        .to_string_lossy()
        .into_owned();

    let binary = std::env::current_exe().context("resolving current executable")?;
    let version_output = version_output(&binary)?;
    let results = selected
        .iter()
        .map(|case| run_case(case, &runners.join(case.target), &binary, CASE_TIMEOUT))
        .collect::<Vec<_>>();

    let record = RunRecord {
        schema_version: 1,
        tool: "quire-cli".to_owned(),
        anomaly_set: anomaly_set(&version_output),
        validation_inputs: validation_inputs(),
        tool_version: version_output,
        os: std::env::consts::OS.to_owned(),
        architecture: std::env::consts::ARCH.to_owned(),
        suite: "SELFTEST".to_owned(),
        timestamp,
        expected_tests: SELF_TEST_CASES
            .iter()
            .map(|case| case.id.to_owned())
            .collect(),
        results,
        retained_location: location,
    };
    let mut bytes = serde_json::to_vec_pretty(&record).context("encoding self-test run record")?;
    bytes.push(b'\n');
    let should_write_stdout = destination.retain(&bytes)?;
    if should_write_stdout {
        ix_cli_kit::streams::write_primary_stdout(&bytes).context("writing run record")?;
    }
    if let Some(kit) = &args.kit {
        write_kit(kit, &record)?;
    }

    if record
        .results
        .iter()
        .any(|case| case.status != CaseStatus::Pass)
    {
        return Err(failure::classified(
            ix_cli_kit::exit::Outcome::Partial,
            anyhow::anyhow!("one or more self-test cases did not pass"),
        ));
    }
    Ok(())
}

/// Transport authored intended-use and rating records without interpreting them.
#[implements("FR-047-AC-13")]
fn validation_inputs() -> ValidationInputs {
    ValidationInputs {
        provided: true,
        documents: CLI_VALIDATION_DOCUMENTS
            .iter()
            .map(|(path, raw)| DocumentSource {
                path: format!("quire-cli/{path}"),
                raw: (*raw).to_owned(),
            })
            .collect(),
    }
}

/// The authored anomaly documents of quire-cli and its linked engine.
#[implements("FR-047-AC-9")]
fn anomaly_set(producer_version: &str) -> AnomalySet {
    let documents = quire_rs::selftest::embedded_anomaly_documents()
        .iter()
        .map(|document| DocumentSource {
            path: format!("quire-rs/{}", document.path),
            raw: document.content.to_owned(),
        })
        .chain(
            CLI_ANOMALY_DOCUMENTS
                .iter()
                .map(|(path, raw)| DocumentSource {
                    path: format!("quire-cli/{path}"),
                    raw: (*raw).to_owned(),
                }),
        )
        .collect();
    AnomalySet {
        provided: true,
        producer_version: producer_version.to_owned(),
        documents,
    }
}

/// Refuse a kit path that is taken, or that the record will be written to.
#[implements("FR-053-AC-3")]
fn require_new_kit(kit: &Path, out: Option<&Path>, retained: &Path) -> anyhow::Result<()> {
    let absolute = |path: &Path| std::path::absolute(path).ok();
    let kit_path = absolute(kit);
    let is_record = out
        .into_iter()
        .chain([retained])
        .any(|record| absolute(record) == kit_path);
    // A link that leads nowhere is also something that is there.
    if fs::symlink_metadata(kit).is_ok() || is_record {
        bail!(
            "--kit {} exists or names the run record; name a new file",
            kit.display()
        );
    }
    Ok(())
}

/// Render the kit of one run and write it to a new file.
#[implements("FR-053-AC-1", "FR-053-AC-2", "FR-053-AC-4")]
fn write_kit(path: &Path, record: &RunRecord) -> anyhow::Result<()> {
    let kit = render_kit(record).context("rendering the tool evidence kit")?;
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::File::create_new(path))
        .and_then(|mut file| file.write_all(kit.as_bytes()))
        .with_context(|| {
            format!(
                "writing the tool evidence kit to {}; the run record is written",
                path.display()
            )
        })
}

#[implements("FR-053-AC-1")]
fn render_kit(record: &RunRecord) -> Result<String, evidence_kit::KitError> {
    // The record states the whole `--version` line, which begins with the
    // program's name; the kit's title already names the tool.
    let mut record = record.clone();
    if let Some(version) = record.tool_version.strip_prefix("quire ") {
        record.tool_version = version.to_owned();
    }
    let guide_url = format!(
        "https://github.com/agent-ix/quire-cli/blob/v{}/docs/how-to-run-quire-self-tests.md",
        env!("CARGO_PKG_VERSION")
    );
    let tool = Tool {
        name: "Quire CLI",
        program: "quire",
        program_variable: "QUIRE_SELFTEST_BINARY",
        guide_url: &guide_url,
        defect_note: "The records below are the anomaly documents that quire-cli and its \
                      quire-rs engine author. They are not a list of every open defect.",
        limits: &[
            "The tests run on Linux x86_64 and aarch64 only.",
            "The fault checks need `/bin/sh`, `cat`, `chmod`, `head` and `sed` on the machine.",
        ],
    };
    let shipped = SELF_TEST_CASES
        .iter()
        .map(|case| evidence_kit::ShippedTest {
            target: case.target,
            id: case.id,
            criteria: case.criteria,
        })
        .collect::<Vec<_>>();
    let statements = CRITERION_STATEMENTS
        .iter()
        .map(|(id, statement)| ((*id).to_owned(), (*statement).to_owned()))
        .collect::<BTreeMap<_, _>>();
    evidence_kit::render(
        &tool,
        &record,
        &evidence_kit::parse_functions(FUNCTIONS)?,
        &shipped,
        &statements,
    )
}

#[implements("FR-047-AC-12")]
fn ensure_supported_platform(os: &str) -> anyhow::Result<()> {
    if os != "linux" {
        return Err(failure::refused(anyhow::anyhow!(
            "unsupported-platform: self-test runners are built for Linux only, not {os}"
        )));
    }
    Ok(())
}

impl Destination {
    fn retained_path(&self) -> &Path {
        match self {
            Self::Explicit(path) => path,
            Self::EvidenceStore { canonical, .. } => canonical,
        }
    }

    fn retain(&self, bytes: &[u8]) -> anyhow::Result<bool> {
        match self {
            Self::Explicit(path) => {
                io::write_file(path, bytes)
                    .with_context(|| format!("writing self-test result to {}", path.display()))?;
                Ok(false)
            }
            Self::EvidenceStore { canonical, output } => {
                let parent = canonical
                    .parent()
                    .context("self-test evidence path has no parent directory")?;
                fs::create_dir_all(parent).with_context(|| {
                    format!("creating self-test evidence directory {}", parent.display())
                })?;
                io::write_file(canonical, bytes).with_context(|| {
                    format!("retaining self-test result at {}", canonical.display())
                })?;
                if let Some(output) = output {
                    io::write_file(output, bytes).with_context(|| {
                        format!("writing self-test result to {}", output.display())
                    })?;
                    Ok(false)
                } else {
                    Ok(true)
                }
            }
        }
    }
}

#[implements("FR-047-AC-8")]
fn destination(out: Option<&Path>, timestamp: &str) -> anyhow::Result<Destination> {
    let current = std::env::current_dir().context("resolving current directory")?;
    destination_from(&current, out, timestamp)
}

fn destination_from(
    current: &Path,
    out: Option<&Path>,
    timestamp: &str,
) -> anyhow::Result<Destination> {
    let current = fs::canonicalize(current).context("canonicalizing current directory")?;
    for ancestor in current.ancestors() {
        let evidence = ancestor.join("spec/evidence");
        if evidence.is_dir() {
            let canonical_evidence = fs::canonicalize(&evidence)
                .with_context(|| format!("canonicalizing evidence store {}", evidence.display()))?;
            let canonical = canonical_evidence
                .join("runs/SELFTEST")
                .join(format!("{timestamp}.json"));
            let canonical = canonicalize_for_write(&canonical)?;
            let output = out.map(canonicalize_for_write).transpose()?;
            return Ok(Destination::EvidenceStore { canonical, output });
        }
    }
    if let Some(path) = out {
        return Ok(Destination::Explicit(canonicalize_for_write(path)?));
    }
    bail!("no repository evidence store is available; pass --out <file>")
}

fn canonicalize_for_write(path: &Path) -> anyhow::Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .context("resolving current directory")?
            .join(path)
    };
    if absolute.exists() {
        return fs::canonicalize(&absolute)
            .with_context(|| format!("canonicalizing output path {}", absolute.display()));
    }
    let parent = absolute
        .parent()
        .context("output path has no parent directory")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("creating output directory {}", parent.display()))?;
    let parent = fs::canonicalize(parent)
        .with_context(|| format!("canonicalizing output directory {}", parent.display()))?;
    let name = absolute
        .file_name()
        .context("output path has no file name")?;
    Ok(parent.join(name))
}

#[implements("FR-047-AC-1")]
fn list_cases() -> anyhow::Result<()> {
    let output = SELF_TEST_CASES
        .iter()
        .map(|case| format!("{}\n", case.id))
        .collect::<String>();
    ix_cli_kit::streams::write_primary_stdout(output.as_bytes())
        .context("writing self-test case list")?;
    Ok(())
}

#[implements("FR-047-AC-3")]
fn select_cases<'a>(
    cases: &'a [SelfTestCase],
    requested: &[String],
) -> anyhow::Result<Vec<&'a SelfTestCase>> {
    if requested.is_empty() {
        return Ok(cases.iter().collect());
    }
    if let Some(id) = requested
        .iter()
        .find(|id| !cases.iter().any(|case| case.id == id.as_str()))
    {
        bail!("unknown self-test case id `{id}`");
    }
    Ok(cases
        .iter()
        .filter(|case| requested.iter().any(|id| id == case.id))
        .collect())
}

/// Where this version's runners for this target are installed.
#[implements("FR-047-AC-2")]
fn runner_directory() -> anyhow::Result<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let root = set("QUIRE_SELFTEST_CACHE_DIR")
        .or_else(|| set("XDG_CACHE_HOME"))
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .context("cannot locate the self-test runner cache: HOME is not set")?;
    let root =
        std::path::absolute(&root).with_context(|| format!("resolving {}", root.display()))?;
    Ok(root
        .join("quire/selftest")
        .join(format!("v{}", env!("CARGO_PKG_VERSION")))
        .join(TARGET))
}

/// Check, before any test starts, that every selected test's runner is
/// installed and holds that test.
#[implements("FR-047-AC-2")]
fn require_runners(selected: &[&SelfTestCase], directory: &Path) -> anyhow::Result<()> {
    if selected
        .iter()
        .any(|case| !directory.join(case.target).is_file())
    {
        let version = env!("CARGO_PKG_VERSION");
        let asset = format!("quire-selftest-runner-v{version}-{TARGET}.tar.gz");
        bail!(
            "no self-test runner is installed for quire {version} on {TARGET}; no test was started \
             and no network request was made. Download \
             https://github.com/agent-ix/quire-cli/releases/download/v{version}/{asset} and \
             extract it into {}",
            directory.display()
        );
    }
    let mut listed: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for case in selected {
        let runner = directory.join(case.target);
        if !listed.contains_key(case.target) {
            listed.insert(case.target, runner_test_ids(&runner)?);
        }
        if !listed
            .get(case.target)
            .is_some_and(|ids| ids.contains(case.id))
        {
            bail!(
                "self-test runner {} does not contain the configured test `{}`",
                runner.display(),
                case.id
            );
        }
    }
    Ok(())
}

fn runner_test_ids(runner: &Path) -> anyhow::Result<BTreeSet<String>> {
    let mut command = Command::new(runner);
    command.args(["--list", "--format", "terse"]);
    let output = execute_isolated(command, &[], CASE_TIMEOUT)
        .with_context(|| format!("listing the tests of {}", runner.display()))?;
    if !output.status.is_some_and(|status| status.success()) {
        bail!(
            "self-test runner {} could not list its tests",
            runner.display()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .map(str::to_owned)
        .collect())
}

fn timestamp_rfc3339() -> anyhow::Result<String> {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .context("formatting self-test timestamp")
}

#[implements("FR-047-AC-14")]
fn version_output(binary: &Path) -> anyhow::Result<String> {
    let output = Command::new(binary)
        .arg("--version")
        .output()
        .context("reading quire version output")?;
    if !output.status.success() {
        bail!("quire --version exited with {}", output.status);
    }
    let version =
        String::from_utf8(output.stdout).context("quire --version output is not UTF-8")?;
    Ok(version.trim().to_owned())
}

#[implements("FR-047-AC-4", "FR-047-AC-6", "FR-047-AC-7")]
fn run_case(case: &SelfTestCase, runner: &Path, binary: &Path, timeout: Duration) -> CaseResult {
    let result = |status, detail: String, stderr: String| CaseResult {
        id: case.id.to_owned(),
        status,
        criteria: case.criteria.iter().map(|id| (*id).to_owned()).collect(),
        detail,
        stderr,
    };
    let mut command = Command::new(runner);
    command.args(["--exact", case.id, "--test-threads=1"]);
    let output = match execute_isolated(
        command,
        &[("QUIRE_SELFTEST_BINARY", binary.as_os_str())],
        timeout,
    ) {
        Ok(output) => output,
        Err(error) => return result(CaseStatus::Error, format!("{error:#}"), String::new()),
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let Some(status) = output.status else {
        return result(
            CaseStatus::Error,
            format!("timeout after {} seconds", timeout.as_secs_f64()),
            stderr,
        );
    };
    if status.success() && stdout.contains("test result: ok. 1 passed;") {
        result(CaseStatus::Pass, String::new(), stderr)
    } else if !status.success() && stdout.contains(" 1 failed;") {
        result(CaseStatus::Fail, stdout.into_owned(), stderr)
    } else {
        result(
            CaseStatus::Error,
            format!("the runner did not report the test's outcome ({status}): {stdout}"),
            stderr,
        )
    }
}

struct ProcessOutput {
    /// `None` when the process was killed at its time limit.
    status: Option<ExitStatus>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Run a runner from an empty working directory and `HOME`, with only the
/// environment named here, in its own process group; the group is killed when
/// the runner exits or outlives `timeout`. Git may not discover a repository
/// above the working directory, whatever `TMPDIR` the caller had.
#[implements("FR-047-AC-5", "FR-047-AC-7")]
fn execute_isolated(
    mut command: Command,
    environment: &[(&str, &std::ffi::OsStr)],
    timeout: Duration,
) -> anyhow::Result<ProcessOutput> {
    let work = tempfile::tempdir().context("creating the test's temporary directory")?;
    let home = tempfile::tempdir().context("creating the test's empty HOME")?;
    let temporary_root = work
        .path()
        .parent()
        .context("the temporary directory has no parent")?;
    command
        .current_dir(work.path())
        .env_clear()
        .env("GIT_CEILING_DIRECTORIES", temporary_root)
        .env("HOME", home.path())
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", work.path())
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().context("starting the self-test runner")?;
    let stdout = drain(child.stdout.take().context("capturing runner stdout")?);
    let stderr = drain(child.stderr.take().context("capturing runner stderr")?);

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().context("waiting for the runner")? {
            break Some(status);
        }
        if started.elapsed() >= timeout {
            break None;
        }
        thread::sleep(Duration::from_millis(10));
    };
    // Descendants left in the group would otherwise outlive the test and hold
    // its output pipes open.
    let killed = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stderr(Stdio::null())
        .status();
    if status.is_none() {
        if !killed.is_ok_and(|kill| kill.success()) {
            child.kill().context("killing the timed-out runner")?;
        }
        child.wait().context("reaping the timed-out runner")?;
    }
    let deadline = Instant::now() + DRAIN_GRACE;
    Ok(ProcessOutput {
        status,
        stdout: stdout.collect(deadline)?,
        stderr: stderr.collect(deadline)?,
    })
}

/// A pipe being read on its own thread.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    done: mpsc::Receiver<std::io::Result<()>>,
}

fn drain(mut pipe: impl Read + Send + 'static) -> Drain {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let (sender, done) = mpsc::channel();
    let sink = Arc::clone(&bytes);
    thread::spawn(move || {
        let mut chunk = [0_u8; 8192];
        let result = loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break Ok(()),
                Ok(read) => match (sink.lock(), chunk.get(..read)) {
                    (Ok(mut sink), Some(read)) => sink.extend_from_slice(read),
                    _ => break Err(std::io::Error::other("runner output buffer is unusable")),
                },
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => break Err(error),
            }
        };
        // The receiver is gone once collection stopped waiting.
        let _ = sender.send(result);
    });
    Drain { bytes, done }
}

impl Drain {
    /// What the pipe carried, waiting no later than `deadline`: a process that
    /// left the runner's group can hold the pipe open indefinitely.
    fn collect(self, deadline: Instant) -> anyhow::Result<Vec<u8>> {
        let wait = deadline.saturating_duration_since(Instant::now());
        match self.done.recv_timeout(wait) {
            Ok(result) => result.context("reading runner output")?,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!("runner output reader panicked"),
        }
        let mut bytes = self
            .bytes
            .lock()
            .map_err(|_| anyhow::anyhow!("runner output reader panicked"))?;
        Ok(std::mem::take(&mut *bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-047-AC-12")]
    #[test]
    fn unsupported_platforms_are_refused() {
        ensure_supported_platform("linux").expect("linux runs self-tests");
        for os in ["macos", "windows", "freebsd"] {
            let error = ensure_supported_platform(os)
                .expect_err("unsupported operating systems must fail closed");
            assert!(error.to_string().contains("unsupported-platform"));
            assert_eq!(failure::outcome(&error), ix_cli_kit::exit::Outcome::Refused);
        }
    }

    /// A descendant that leaves the process group and keeps the output pipe
    /// open cannot hold the run: what the runner wrote is still judged.
    #[cfg(target_os = "linux")]
    #[trace("FR-047-AC-7")]
    #[test]
    fn an_escaped_descendant_holding_the_output_does_not_hang_the_run() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temporary directory");
        let runner = dir.path().join("escapes");
        fs::write(
            &runner,
            "#!/bin/sh\nsetsid sleep 15 &\necho 'test result: ok. 1 passed; 0 failed'\n",
        )
        .expect("runner");
        fs::set_permissions(&runner, fs::Permissions::from_mode(0o755)).expect("chmod");
        let case = SelfTestCase {
            target: "escapes",
            id: "escapes",
            criteria: &["FR-047-AC-7"],
        };

        let started = Instant::now();
        let result = run_case(&case, &runner, &runner, Duration::from_secs(5));

        assert!(started.elapsed() < Duration::from_secs(10));
        assert_eq!(result.status, CaseStatus::Pass, "{}", result.detail);
    }

    /// A test over its limit is an `error`, its descendants die with it, and
    /// the call returns, so the next test can run.
    #[cfg(target_os = "linux")]
    #[trace("FR-047-AC-7")]
    #[test]
    fn a_test_over_its_time_limit_is_an_error_and_its_descendants_are_killed() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temporary directory");
        let runner = dir.path().join("slow");
        fs::write(&runner, "#!/bin/sh\nsleep 30 &\necho \"$!\" >&2\nwait\n").expect("runner");
        fs::set_permissions(&runner, fs::Permissions::from_mode(0o755)).expect("chmod");
        let case = SelfTestCase {
            target: "slow",
            id: "slow",
            criteria: &["FR-047-AC-7"],
        };

        let started = Instant::now();
        let result = run_case(&case, &runner, &runner, Duration::from_millis(500));

        assert!(started.elapsed() < Duration::from_secs(20));
        assert_eq!(result.status, CaseStatus::Error);
        assert!(result.detail.contains("timeout"), "{}", result.detail);
        let descendant: u32 = result
            .stderr
            .trim()
            .parse()
            .expect("runner reports its child pid");
        let path = format!("/proc/{descendant}/stat");
        // The kernel can close the output pipes before publishing the task's final state.
        let deadline = Instant::now() + DRAIN_GRACE;
        loop {
            match fs::read_to_string(&path) {
                Ok(stat) if stat.contains(") Z ") => break,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Ok(stat) => {
                    assert!(Instant::now() < deadline, "descendant survived: {stat}");
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("reading descendant status: {error}"),
            }
        }
    }
}
