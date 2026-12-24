//! Error-path ITs.
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol (agent-ix/quire-cli#43).

mod common;

use assert_cmd::prelude::*;
use ix_trace_rs::trace;
use predicates::prelude::*;

use common::{quire, validate_doc, validate_module};

fn write_tmp(contents: &str, suffix: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-err-{}-{suffix}", std::process::id()));
    std::fs::write(&p, contents).unwrap();
    p
}

// FR-002-AC-3, US-002-AC-3: the parser is tolerant —
// malformed-but-recognizable frontmatter surfaces as a parseable
// QuireDocument with a diagnostic on stderr.
#[trace("FR-002-AC-3")]
#[test]
fn it_012_malformed_frontmatter_still_parses() {
    let doc = write_tmp(
        "---\nid: FR-1\nbroken: [unterminated\n---\n# body\n",
        "frontmatter-bad.md",
    );
    let out = quire().arg("parse").arg(&doc).output().unwrap();
    // parse() returns a QuireDocument even on malformed frontmatter — we
    // require a clean successful parsed document,
    // and never a panic (134).
    assert_ne!(out.status.code(), Some(134), "parse panicked");
    assert_eq!(out.status.code(), Some(0));
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("stdout is one JSON document");
    assert!(parsed["sections"].is_array(), "no sections: {parsed}");
}

// FR-002-AC-3: stderr holds a non-fatal diagnostic naming the frontmatter line.
// The frontmatter is lines 1 to 4 of this document.
#[trace("FR-002-AC-3")]
#[test]
fn parse_names_the_line_of_broken_frontmatter() {
    let dir = tempfile::tempdir().unwrap();
    let doc = dir.path().join("broken.md");
    std::fs::write(&doc, "---\nid: FR-1\nbroken: [unterminated\n---\n# body\n").unwrap();
    let out = quire().arg("parse").arg(&doc).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&out.stderr).to_lowercase();
    assert!(
        stderr.contains("frontmatter"),
        "no frontmatter diagnostic: {stderr:?}"
    );
    assert!(
        (1..=4).any(|line| stderr.contains(&format!("line {line}"))),
        "no frontmatter line named: {stderr:?}"
    );
}

// FR-007-AC-1: exit code 0 on success.
#[trace("FR-007-AC-1")]
#[test]
fn it_026_exit_code_0_on_success() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .code(0);
}

// FR-007-AC-4: structural-validation failure exits 1. (AC-2
// path-safety and AC-3 unknown-archetype are their own failure modes, traced by
// `cli_sandbox::it_005_*` and `cli_validate::it_050_*`.)
#[trace("FR-007-AC-4")]
#[test]
fn it_026_exit_code_3_on_validation_failure() {
    quire()
        .arg("validate")
        .arg(validate_doc("broken-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3);
}

// FR-007-AC-4: a frontmatter-schema violation (`id` fails the
// schema pattern) also exits 3, naming the offending field.
#[trace("FR-007-AC-4")]
#[test]
fn it_026_exit_code_3_on_frontmatter_schema_violation() {
    let dir = tempfile::tempdir().unwrap();
    let doc = dir.path().join("bad-id.md");
    // Same body as the valid fixture so only the frontmatter `id` is wrong.
    let valid = std::fs::read_to_string(validate_doc("valid-fr.md")).unwrap();
    std::fs::write(&doc, valid.replace("id: FR-001", "id: bad id")).unwrap();
    quire()
        .arg("validate")
        .arg(&doc)
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stderr(
            predicate::str::contains("does not match").and(predicate::str::contains("(at id)")),
        );
}

// FR-007-AC-5, FR-014-AC-7: an argv error exits 3 — bare `validate`
// with no positional and no `--okf` trips the `required_unless_present` rule.
#[trace("FR-007-AC-5", "FR-014-AC-7")]
#[test]
fn it_026_exit_code_3_on_argv_error() {
    quire().arg("validate").assert().failure().code(3);
}

// FR-007-AC-6: no panic on malformed input — a doc full of NUL bytes,
// control chars, and broken UTF-8-ish data.
#[trace("FR-007-AC-6")]
#[test]
fn it_027_no_panic_on_random_garbage_input() {
    let garbage: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-fuzz-{}-it-027.md", std::process::id()));
    std::fs::write(&p, &garbage).unwrap();
    let out = quire().arg("parse").arg(&p).output().unwrap();
    // We accept any non-panic exit; 134 (SIGABRT) is the panic signal.
    assert_ne!(out.status.code(), Some(134));
}

// Deliberately untagged. The name used to cite an unrelated "empty document
// → valid empty QuireDocument JSON" case (`cli_parse::it_013_*`). The
// behaviour here is already
// bound by `cli_validate::it_050_unknown_archetype_reports_unknown`, which
// asserts strictly more (it also requires stdout to be empty). Tagging this
// test with that row's id would put two symbols on one row, so deleting either
// would leave the row green on the strength of the other — the collision
// agent-ix/quire-cli#45 removes. It stays as an errors-lane smoke check that
// claims nothing.
#[test]
fn unknown_archetype_exits_3_with_named_error() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .arg("--archetype")
        .arg("DEFINITELY_NOT_AN_ARCHETYPE")
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("UnknownArchetype"));
}

#[trace("FR-007-AC-8")]
#[test]
fn failed_primary_output_returns_internal_without_panicking() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    for args in [
        vec!["parse".to_owned(), "-".to_owned()],
        vec![
            "properties".to_owned(),
            "-".to_owned(),
            "--module".to_owned(),
            common::validate_module().display().to_string(),
            "--archetype".to_owned(),
            "FR".to_owned(),
        ],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_quire"))
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("CLI launches");
        drop(child.stdout.take().expect("owned output pipe"));
        let mut input = child.stdin.take().expect("owned input pipe");
        input
            .write_all(b"# Fictional document\nFictional content.\n")
            .expect("input written");
        drop(input);
        let result = child.wait_with_output().expect("CLI completes");
        assert_eq!(result.status.code(), Some(4));
        assert!(
            !result.stderr.is_empty(),
            "output failure must produce a diagnostic: {args:?}"
        );
    }
}

// FR-007-AC-3: invalid input exits 3. `validate` does so on the same file.
#[trace("FR-007-AC-3")]
#[test]
fn properties_on_a_document_that_is_not_utf8_exits_3() {
    let dir = tempfile::tempdir().unwrap();
    let doc = dir.path().join("bad.md");
    std::fs::write(&doc, b"# A\n\xe9\n").unwrap();
    quire()
        .arg("properties")
        .arg(&doc)
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3);
}

// FR-002-AC-6: a repeated key is named with both lines, at the top level and
// nested, and the payload holds the last value.
#[trace("FR-002-AC-6")]
#[test]
fn parse_names_a_repeated_key_with_both_lines() {
    let dir = tempfile::tempdir().unwrap();
    let doc = dir.path().join("twice.md");
    std::fs::write(
        &doc,
        "---\nid: FR-1\ntitle: first\ntitle: second\nrelationships:\n  - target: x\n    \
         type: a\n    type: b\n---\n# body\n",
    )
    .unwrap();
    let out = quire().arg("parse").arg(&doc).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["frontmatter"]["title"], "second");
    let stderr = String::from_utf8_lossy(&out.stderr);
    for named in [
        "twice.md: the key 'title' is given twice in one mapping, on line 3 and again on line 4",
        "the key 'relationships[0].type' is given twice in one mapping, on line 7 and again on \
         line 8",
    ] {
        assert!(stderr.contains(named), "{named:?} is not in {stderr}");
    }

    std::fs::write(&doc, "---\nid: FR-1\ntitle: once\n---\n# body\n").unwrap();
    let out = quire().arg("parse").arg(&doc).output().unwrap();
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
