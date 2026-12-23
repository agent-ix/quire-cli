//! The tag gate of `quire impact` over a changed file it cannot analyse.
//! Trace ids sit on the tests, not in this header.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use ix_trace_rs::trace;
use tempfile::TempDir;

const MANIFEST: &str = "name: impact-gate-fixture\nartifact_types:\n- name: FR\ntraceability:\n  trace_targets:\n  - name: acceptance-criterion\n    archetype: FR\n    section: Acceptance Criteria\n    id_column: ID\n  trace_tags:\n    implements:\n    - name: rust-implements\n      language: rust\n      pattern: '#\\[implements\\(([^)]*)\\)\\]'\n";
const SPEC: &str = "---\nid: FR-900\ntitle: x\n---\n\n## Acceptance Criteria\n\n| ID | Criterion |\n| --- | --- |\n| FR-900-AC-1 | x |\n";
const LINKED: &str = "#[implements(\"FR-900-AC-1\")]\npub fn target() { let _v = 1; }\n";
const UNLINKED: &str = "pub fn nolink() { let _v = 2; }\n";

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn append(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let mut contents = fs::read(&path).unwrap_or_default();
    contents.extend_from_slice(bytes);
    fs::write(path, contents).expect("write fixture");
}

fn commit(root: &Path) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "c"]);
}

/// A Git repository holding one linked Rust function under `prefix`, not yet
/// committed.
fn repository(prefix: &str) -> TempDir {
    let dir = TempDir::new().expect("temporary repository");
    let root = dir.path();
    git(root, &["init", "-q"]);
    append(root, &format!("{prefix}manifest.yaml"), MANIFEST.as_bytes());
    append(root, &format!("{prefix}spec/FR-900.md"), SPEC.as_bytes());
    append(root, &format!("{prefix}src/lib.rs"), LINKED.as_bytes());
    dir
}

fn gate(repo: &Path) -> Output {
    common::quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD"])
        .args(["--check-tags", "--fail-on-tag-findings"])
        .arg("--repo")
        .arg(repo)
        .output()
        .expect("run quire impact")
}

/// The gate fails, names `file` and does not call the selection complete.
fn assert_gate_names(output: &Output, file: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let all = format!("{stdout}{}", String::from_utf8_lossy(&output.stderr));
    assert!(
        !matches!(output.status.code(), Some(0) | None),
        "the gate passed: {all}"
    );
    assert!(all.contains(file), "{file} is not named: {all}");
    assert!(
        !stdout.contains("Selection complete: true"),
        "the selection is reported complete: {all}"
    );
}

// Control: the same unlinked function in a file that is analysed fails the gate.
#[trace("FR-049-AC-5")]
#[test]
fn the_gate_fails_on_an_analysed_unlinked_function() {
    let dir = repository("");
    commit(dir.path());
    append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());

    let output = gate(dir.path());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(4), "{stdout}");
    assert!(stdout.contains("nolink"), "{stdout}");
}

#[trace("FR-049-AC-3")]
#[test]
#[ignore = "PLAT-2603: a changed file that is not UTF-8 is not named"]
fn the_gate_names_a_changed_file_that_is_not_utf8() {
    let dir = repository("");
    append(dir.path(), "src/lib.rs", b"// \xe9\n");
    commit(dir.path());
    append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    assert_gate_names(&gate(dir.path()), "src/lib.rs");
}

#[trace("FR-049-AC-3")]
#[test]
#[ignore = "PLAT-2603: a changed export-ignore file is not analysed and not named"]
fn the_gate_sees_a_changed_file_marked_export_ignore() {
    let dir = repository("");
    append(dir.path(), ".gitattributes", b"src export-ignore\n");
    commit(dir.path());
    append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    // Analysing the file or naming it as not analysed both name it.
    let output = gate(dir.path());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !matches!(output.status.code(), Some(0) | None),
        "the gate passed: {stdout}"
    );
    assert!(stdout.contains("src/lib.rs"), "{stdout}");
}

#[trace("FR-049-AC-3")]
#[test]
#[ignore = "PLAT-2603: with --repo naming a subdirectory no changed file is analysed"]
fn the_gate_sees_changes_when_repo_names_a_subdirectory() {
    let dir = repository("svc/");
    commit(dir.path());
    append(dir.path(), "svc/src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    // The same answer as at the top, or a refusal.
    let output = gate(&dir.path().join("svc"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !matches!(output.status.code(), Some(0) | None),
        "the gate passed: {stdout}"
    );
}

#[trace("FR-049-AC-3")]
#[test]
#[ignore = "PLAT-2603: a changed .cxx file is not named"]
fn the_gate_names_a_new_file_with_an_unlisted_source_extension() {
    let dir = repository("");
    commit(dir.path());
    append(dir.path(), "src/n.cxx", b"int f(void);\n");
    commit(dir.path());
    assert_gate_names(&gate(dir.path()), "src/n.cxx");
}
