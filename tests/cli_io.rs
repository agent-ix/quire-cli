//! I/O contract ITs.
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol (agent-ix/quire-cli#43).

mod common;

use ix_trace_rs::trace;
use std::io::Write;
use std::process::Stdio;

use common::{quire, validate_module};

const SIMPLE_DOC: &str = "---\nid: FR-001\ntype: FR\n---\n# [FR-001] Hi\n";

// FR-002-AC-2, US-002-AC-4: `parse -` reads stdin, and its output is
// byte-identical to `parse <file>` on the same document — the criterion is an
// equivalence, so asserting only "the id appears" would pass on a stdin path
// that dropped every section.
#[trace("FR-002-AC-2", "FR-006-AC-4")]
#[test]
fn it_011_parse_dash_reads_stdin() {
    let mut child = quire()
        .arg("parse")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(SIMPLE_DOC.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let body = String::from_utf8(out.stdout).unwrap();
    assert!(body.contains("FR-001"));

    // FR-002-AC-2: identical output to the file-path invocation.
    let path = std::env::temp_dir().join(format!("quire-cli-it-011-{}.md", std::process::id()));
    std::fs::write(&path, SIMPLE_DOC).unwrap();
    let from_file = quire().arg("parse").arg(&path).output().unwrap();
    assert!(from_file.status.success());
    assert_eq!(
        body.as_bytes(),
        from_file.stdout.as_slice(),
        "`parse -` and `parse <file>` disagree on the same document"
    );
}

// FR-006-AC-2: no stdout/stderr interleaving on a SUCCESS run —
// `schema` for an archetype that exists produces a single JSON payload on
// stdout and no error on stderr. The failure-side half of the contract
// (FR-006-AC-1, empty stdout + non-empty stderr) is `cli_io` below, which walks
// every failure class rather than one.
#[trace("FR-006-AC-2")]
#[test]
fn it_024_stdout_and_stderr_do_not_interleave() {
    let out = quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(validate_module())
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    // Sanity: nothing on stdout looks like a diagnostic header.
    assert!(!stdout.contains("PathTraversal"));
    // The contract payload is a JSON object.
    assert!(stdout.trim_start().starts_with('{'));
    // No "QuireError" prefix in stderr on a clean run.
    assert!(
        !stderr.contains("QuireError"),
        "unexpected stderr: {stderr}"
    );
}

// FR-006-AC-3, NFR-005-AC-2: drive a deliberate error to get a
// diagnostic. With `--diagnostics-format=json` each line on stderr should
// parse as a JSON object with a `kind`.
#[trace("FR-006-AC-3", "NFR-005-AC-2")]
#[test]
fn it_025_diagnostics_format_json_produces_json_lines() {
    let out = quire()
        .arg("--diagnostics-format")
        .arg("json")
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg("foo/../bar")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    // At least one JSON-line diagnostic with a "kind" field.
    let mut found = false;
    for line in stderr.lines() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
            if v.get("kind").is_some() {
                found = true;
                break;
            }
        }
    }
    assert!(found, "no JSON diagnostic found in stderr: {stderr}");
}

// NFR-005-AC-1, NFR-005-AC-2, NFR-005-M-2, FR-006-AC-1: EVERY known failure class
// produces empty stdout with a non-empty stderr, and renders its
// stderr as `Diagnostic` JSON under `--diagnostics-format json`. an earlier test asserts
// that *at least one* line parses for *one* class, which an implementation
// mixing a bare `anyhow` message into the stream still satisfies; this walks
// each class and requires every non-empty line to carry `kind` + `severity`.
#[trace("NFR-005-AC-1", "NFR-005-AC-2", "FR-006-AC-1", "NFR-005-M-2")]
#[test]
fn it_031_every_error_class_renders_as_diagnostic_json() {
    let doc = std::env::temp_dir().join(format!("quire-cli-it-031-{}.md", std::process::id()));
    std::fs::write(&doc, SIMPLE_DOC).unwrap();
    let empty_module = tempfile::tempdir().expect("tmpdir");

    let module = validate_module();
    let module = module.to_str().unwrap();
    let valid = common::validate_doc("valid-fr.md");
    let valid = valid.to_str().unwrap();
    let placeholder = common::validate_doc("placeholder-fr.md");
    let placeholder = placeholder.to_str().unwrap();
    let doc = doc.to_str().unwrap().to_owned();

    let classes: Vec<(&str, Vec<&str>)> = vec![
        (
            "path-safety",
            vec!["validate", valid, "--module", "foo/../bar"],
        ),
        (
            "unknown-archetype",
            vec!["validate", valid, "--module", module, "--archetype", "NOPE"],
        ),
        (
            "missing-manifest",
            vec![
                "validate",
                valid,
                "--module",
                empty_module.path().to_str().unwrap(),
            ],
        ),
        (
            "structural-validation",
            vec!["validate", placeholder, "--module", module],
        ),
        (
            "section-not-found",
            vec!["lookup", &doc, "--block-id", "definitely-not-a-block"],
        ),
    ];

    for (class, args) in classes {
        let out = quire()
            .arg("--diagnostics-format")
            .arg("json")
            .args(&args)
            .output()
            .unwrap();
        assert!(
            !out.status.success(),
            "{class} was expected to fail; it exited {:?}",
            out.status.code()
        );
        assert!(out.stdout.is_empty(), "{class} wrote to stdout");
        let stderr = String::from_utf8(out.stderr).unwrap();
        let mut lines = 0;
        for line in stderr.lines().filter(|l| !l.trim().is_empty()) {
            lines += 1;
            let v: serde_json::Value = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("{class}: stderr line is not JSON ({e}): {line}"));
            assert!(
                v.get("kind").and_then(|k| k.as_str()).is_some(),
                "{class}: diagnostic carries no `kind`: {line}"
            );
            assert!(
                v.get("severity").and_then(|s| s.as_str()).is_some(),
                "{class}: diagnostic carries no `severity`: {line}"
            );
        }
        assert!(lines > 0, "{class} produced no diagnostic at all");
    }
}

// FR-008-AC-1: default JSON output is compact (one line).
#[trace("FR-008-AC-1")]
#[test]
fn it_028_parse_json_output_is_compact_by_default() {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-it-028-{}.md", std::process::id()));
    std::fs::write(&p, SIMPLE_DOC).unwrap();
    let out = quire().arg("parse").arg(&p).output().unwrap();
    assert!(out.status.success());
    let body = String::from_utf8(out.stdout).unwrap();
    // Compact: at most one trailing newline.
    let trimmed = body.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "expected compact JSON, got:\n{body}"
    );
}

// FR-008-AC-3: `--pretty` produces multi-line indented JSON.
#[trace("FR-008-AC-3")]
#[test]
fn it_029_pretty_flag_indents_json() {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-it-029-{}.md", std::process::id()));
    std::fs::write(&p, SIMPLE_DOC).unwrap();
    let out = quire()
        .arg("--pretty")
        .arg("parse")
        .arg(&p)
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8(out.stdout).unwrap();
    let internal_newlines = body.trim_end_matches('\n').matches('\n').count();
    assert!(
        internal_newlines > 0,
        "expected multi-line pretty output, got:\n{body}"
    );
}

// FR-008-AC-4: JSON field order matches Rust struct order, so two
// runs are byte-identical.
#[trace("FR-008-AC-4")]
#[test]
fn it_030_parse_json_field_order_is_stable_across_runs() {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-it-030-{}.md", std::process::id()));
    std::fs::write(&p, SIMPLE_DOC).unwrap();
    let one = quire().arg("parse").arg(&p).output().unwrap();
    let two = quire().arg("parse").arg(&p).output().unwrap();
    assert!(one.status.success() && two.status.success());
    // Byte-identical output -> stable field order.
    assert_eq!(one.stdout, two.stdout);
}

/// How a run of [`FAILURES`] is made to fail.
enum Failure {
    /// With these arguments; the diagnostic names this text.
    Arguments(&'static str, &'static str),
    /// The command has no failing argument: its output cannot be written.
    Output(&'static str),
}

/// One failing run per command: `{f}` is the fixture folder, and no command
/// finds `nowhere`.
const FAILURES: &[(&str, Failure)] = &[
    (
        "assurance",
        Failure::Arguments("--module nowhere --expect-module a@1.0.0", "nowhere"),
    ),
    (
        "check-lock",
        Failure::Arguments("nowhere/Cargo.lock", "nowhere/Cargo.lock"),
    ),
    (
        "clauses diff",
        Failure::Arguments(
            "--module nowhere --authority a --set s --before-version 1 --after-version 2",
            "nowhere",
        ),
    ),
    (
        "clauses evaluate",
        Failure::Arguments(
            "--module nowhere --authority a --set s --version 1",
            "nowhere",
        ),
    ),
    (
        "coverage",
        Failure::Arguments("--module nowhere", "nowhere"),
    ),
    (
        "edit",
        Failure::Arguments(
            "{f}/extract-mod/sample.md --heading Nowhere --content {f}/extract-mod/sample.md",
            "Nowhere",
        ),
    ),
    (
        "export",
        Failure::Arguments("nowhere.md --to pdf --output out.pdf", "nowhere.md"),
    ),
    (
        "extract",
        Failure::Arguments("nowhere.md --module {f}/extract-mod", "nowhere.md"),
    ),
    ("fix", Failure::Arguments("nowhere", "nowhere")),
    (
        "impact",
        Failure::Arguments("--repo nowhere --base a --head b", "nowhere"),
    ),
    (
        "lint",
        Failure::Arguments("nowhere.md --module {f}/lint-mod", "nowhere.md"),
    ),
    (
        "lookup",
        Failure::Arguments("{f}/extract-mod/sample.md --heading Nowhere", "Nowhere"),
    ),
    ("matrix", Failure::Arguments("--scope nowhere", "nowhere")),
    ("parse", Failure::Arguments("nowhere.md", "nowhere.md")),
    (
        "properties",
        Failure::Arguments("nowhere.md --module {f}/validate-mod", "nowhere.md"),
    ),
    ("provenance", Failure::Output("--json")),
    (
        "publish-check",
        Failure::Arguments("--module nowhere", "nowhere"),
    ),
    (
        "relations",
        Failure::Arguments("--scope nowhere", "nowhere"),
    ),
    (
        "schema",
        Failure::Arguments("NOWHERE --module {f}/validate-mod", "NOWHERE"),
    ),
    (
        "selftest",
        Failure::Arguments("--run --case nowhere", "nowhere"),
    ),
    ("symbols", Failure::Arguments("--scope nowhere", "nowhere")),
    (
        "trace",
        Failure::Arguments("--id X-1 --module nowhere", "nowhere"),
    ),
    ("update", Failure::Output("--check")),
    (
        "validate",
        Failure::Arguments("nowhere.md --module {f}/validate-mod", "nowhere.md"),
    ),
];

// NFR-005-AC-2: every command writes a failure as `Diagnostic` JSON lines that
// name what failed, and nothing on stdout. The two commands that can only fail
// on their output need `/dev/full` and are run on Linux alone.
#[trace("NFR-005-AC-2", "NFR-005-M-2")]
#[test]
fn every_command_names_its_failure_as_a_diagnostic() {
    let covered: Vec<&str> = FAILURES.iter().map(|(command, _)| *command).collect();
    assert_eq!(
        common::commands(),
        covered,
        "each command of the program needs a failing run here"
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let fixtures = common::fixture_root().display().to_string();
    for (command, failure) in FAILURES {
        let mut quire = quire();
        quire
            .current_dir(dir.path())
            .args(["--diagnostics-format", "json"])
            .args(command.split(' '));
        let named = match failure {
            Failure::Arguments(args, named) => {
                quire.args(args.replace("{f}", &fixtures).split_whitespace());
                *named
            }
            Failure::Output(args) => {
                if !cfg!(target_os = "linux") {
                    continue;
                }
                let full = std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .expect("/dev/full");
                quire.arg(args).stdout(Stdio::from(full));
                "No space left on device"
            }
        };
        let out = quire.output().expect("run quire");
        let stderr = String::from_utf8(out.stderr).expect("UTF-8 stderr");
        assert!(
            matches!(out.status.code(), Some(1..=4)),
            "`{command}` ended with {:?}: {stderr}",
            out.status.code()
        );
        assert!(out.stdout.is_empty(), "`{command}` wrote to stdout");
        let mut messages = Vec::new();
        for line in stderr.lines().filter(|line| !line.trim().is_empty()) {
            let diagnostic: serde_json::Value = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("`{command}`: stderr line is not JSON ({e}): {line}"));
            for member in ["kind", "severity", "message"] {
                assert!(
                    diagnostic[member].as_str().is_some_and(|v| !v.is_empty()),
                    "`{command}`: diagnostic has no `{member}`: {line}"
                );
            }
            messages.push(diagnostic["message"].to_string());
        }
        assert!(
            messages.iter().any(|message| message.contains(named)),
            "`{command}` does not name {named:?}: {stderr}"
        );
    }
}
