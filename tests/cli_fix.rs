//! `quire fix` ITs — unlinked-reference autofix (FR-015, ADR 0007).
//!
//! `fix` scans a bundle for bare artifact-id tokens that should be internal
//! relative-path links (upstream quire-rs FR-039). Dry-run reports
//! `would-fix`/`warning` and exits 1 when auto-fixes remain; `--write`
//! applies them in place and is idempotent. No `--module` is needed: the
//! check operates over the loaded corpus alone.

mod common;

use ix_trace_rs::trace;
use std::fs;

use assert_cmd::prelude::*;
use predicates::prelude::*;
use tempfile::TempDir;

use common::quire;

fn bundle(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (rel, body) in files {
        let path = dir.path().join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }
    dir
}

const FR008: &str = "---\nid: FR-008\ntype: FR\n---\n# FR-008\n";

// FR-015-AC-1: dry-run reports `would-fix` and exits 1; no write.
#[trace("FR-015-AC-1")]
#[test]
fn dry_run_reports_and_exits_one() {
    let dir = bundle(&[
        (
            "functional/FR-001-foo.md",
            "---\nid: FR-001\ntype: FR\n---\nSee FR-008 here.\n",
        ),
        ("functional/FR-008-byte.md", FR008),
    ]);
    let before = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();

    quire().arg("fix").arg(dir.path()).assert().code(1).stderr(
        predicate::str::contains("would-fix")
            .and(predicate::str::contains("FR-008"))
            .and(predicate::str::contains("[FR-008](./FR-008-byte.md)")),
    );

    // Untouched in dry-run.
    let after = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();
    assert_eq!(before, after);
}

// FR-015-AC-2: --write applies the link; a second run is a no-op (exit 0).
#[trace("FR-015-AC-2")]
#[test]
fn write_applies_and_is_idempotent() {
    let dir = bundle(&[
        (
            "functional/FR-001-foo.md",
            "---\nid: FR-001\ntype: FR\n---\nSee FR-008 here.\n",
        ),
        ("functional/FR-008-byte.md", FR008),
    ]);

    quire()
        .arg("fix")
        .arg(dir.path())
        .arg("--write")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    let rewritten = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();
    assert!(
        rewritten.contains("See [FR-008](./FR-008-byte.md) here."),
        "got: {rewritten}"
    );

    // Idempotent: nothing left to fix.
    quire()
        .arg("fix")
        .arg(dir.path())
        .arg("--write")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
    quire()
        .arg("fix")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

// FR-015-AC-3: a warn-only (unresolved) token warns, is never
// written, and does not by itself cause a nonzero exit.
#[trace("FR-015-AC-3")]
#[test]
fn warn_only_never_written_exit_zero() {
    let dir = bundle(&[(
        "functional/FR-001-foo.md",
        "---\nid: FR-001\ntype: FR\n---\nSee FR-900 cross-repo.\n",
    )]);
    let before = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();

    quire()
        .arg("fix")
        .arg(dir.path())
        .arg("--write")
        .assert()
        .success()
        .stderr(predicate::str::contains("FR-900").and(predicate::str::contains("unresolved")));

    let after = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();
    assert_eq!(before, after);
}

// FR-015-AC-4: a clean bundle exits 0 in both modes.
#[trace("FR-015-AC-4")]
#[test]
fn clean_bundle_exits_zero() {
    let dir = bundle(&[(
        "functional/FR-001-foo.md",
        "---\nid: FR-001\ntype: FR\n---\nNo references here.\n",
    )]);
    quire().arg("fix").arg(dir.path()).assert().success();
    quire()
        .arg("fix")
        .arg(dir.path())
        .arg("--write")
        .assert()
        .success();
}

// Multi-token inline-code span (`FR-008/FR-009`) must NOT be converted and
// must NOT corrupt the file (quire-rs FR-039-AC-10 + CLI overlap guard).
#[test]
fn multi_token_code_span_not_corrupted() {
    let dir = bundle(&[
        (
            "functional/FR-001-foo.md",
            "---\nid: FR-001\ntype: FR\n---\nSee `FR-008/FR-009` together.\n",
        ),
        ("functional/FR-008-byte.md", FR008),
        (
            "functional/FR-009-baz.md",
            "---\nid: FR-009\ntype: FR\n---\n# FR-009\n",
        ),
    ]);
    let before = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();
    quire()
        .arg("fix")
        .arg(dir.path())
        .arg("--write")
        .assert()
        .success();
    let after = fs::read_to_string(dir.path().join("functional/FR-001-foo.md")).unwrap();
    // The code span is left intact (no conversion, no corruption).
    assert_eq!(
        before, after,
        "multi-token code span must be left untouched"
    );
    assert!(after.contains("`FR-008/FR-009`"));
    // And no orphan link fragment was produced.
    assert!(!after.contains(".md)F") && !after.contains(".md).md"));
}

// FR-015-AC-5: a `..` path on the bundle root is rejected by
// path-safety before any load.
//
// Oracle, stated (#56 — this binding was minted by a one-character comment
// edit in #54 without saying what it verifies): AC-5's path-safety clause,
// "a `..` or symlink-escape path on the root is rejected by path-safety
// (FR-005) before any load". The assertions pin exactly that: exit code 1
// (FR-007 user error), a `PathTraversal` diagnostic naming the offending
// `..`, and no `would-fix:`/`warning:` finding line — a finding would mean
// the bundle was loaded and walked, i.e. the rejection did NOT happen
// before any load.
#[trace("FR-015-AC-5")]
#[test]
fn path_traversal_rejected() {
    let out = quire().arg("fix").arg("../etc").output().expect("fix runs");
    assert_eq!(
        out.status.code(),
        Some(2),
        "a path-safety rejection is the FR-007 user-error exit code"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("PathTraversal") && err.contains(".."),
        "the diagnostic names the violation and the offending `..`: {err}"
    );
    assert!(
        !err.contains("would-fix:") && !err.contains("warning:"),
        "a finding line means the bundle was loaded — the rejection must \
         come before any load: {err}"
    );
}

// FR-015-AC-5: `fix` with no positional derives `<scope>/spec`, the
// same two-root rule `coverage` and `validate --okf` use. The default-root
// change shipped in PR #27 with no test that omits the positional at all, so
// nothing distinguished "reads <scope>/spec" from "reads <scope>"
// (agent-ix/quire-cli#31).
#[trace("FR-015-AC-5")]
#[test]
fn it080_fix_with_no_positional_uses_the_scope_spec_root() {
    let dir = bundle(&[
        // Under the document root: seen, and its bare reference is fixable.
        (
            "spec/functional/FR-001-foo.md",
            "---\nid: FR-001\ntype: FR\n---\nSee FR-008 here.\n",
        ),
        ("spec/functional/FR-008-byte.md", FR008),
        // Outside it: a repository-root file the old conflated root would
        // have walked. It must not be read as a document.
        (
            "README.md",
            "---\nid: FR-002\ntype: FR\n---\nSee FR-008 here.\n",
        ),
    ]);

    let out = quire()
        .arg("fix")
        .arg("--scope")
        .arg(dir.path())
        .output()
        .expect("run");

    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("FR-001"),
        "the document root's finding must be reported: {err}"
    );
    assert!(
        !err.contains("README.md"),
        "a repository-root file is outside the document root and must not be \
         walked: {err}"
    );
}

// FR-015-AC-5: and a scope with no `spec/` is the same named error
// the other two commands raise, not a silent walk of the scope.
#[trace("FR-015-AC-5")]
#[test]
fn it080_fix_without_a_spec_root_is_a_named_error() {
    let dir = bundle(&[("FR-001.md", "---\nid: FR-001\ntype: FR\n---\nbody\n")]);
    let expected = dir.path().join("spec").display().to_string();

    quire()
        .arg("fix")
        .arg("--scope")
        .arg(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(expected));
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_fix");
}
