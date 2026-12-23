//! A run that lost input, a document or its output does not report success.
//! Trace ids sit on the tests, not in this header.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use ix_trace_rs::trace;
use tempfile::TempDir;

use common::{validate_doc, validate_module};

fn quire(dir: &Path, args: &[&str]) -> Output {
    common::quire()
        .current_dir(dir)
        .args(args)
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("run quire")
}

fn assert_exit(output: &Output, code: i32, names: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{stderr}");
    assert!(stderr.contains(names), "does not name {names:?}: {stderr}");
}

/// A folder holding the valid document and one whose `type` names no archetype.
fn with_an_unknown_type() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let valid = fs::read_to_string(validate_doc("valid-fr.md")).expect("fixture");
    let unknown = valid.replacen("type: FR", "type: Nowhere", 1);
    assert_ne!(valid, unknown, "the fixture has no `type: FR`");
    fs::write(dir.path().join("unknown.md"), unknown).expect("write");
    fs::write(dir.path().join("valid.md"), valid).expect("write");
    dir
}

#[trace("FR-004-AC-6")]
#[test]
fn validate_fails_a_document_of_an_unknown_type_beside_a_valid_one() {
    let dir = with_an_unknown_type();
    assert_exit(&quire(dir.path(), &["validate", "valid.md"]), 0, "");
    let output = quire(dir.path(), &["validate", "unknown.md", "valid.md"]);
    assert_exit(&output, 3, "unknown.md");
}

#[trace("FR-007-AC-13")]
#[test]
fn properties_fails_a_document_of_an_unknown_type_after_its_payload() {
    let dir = with_an_unknown_type();
    let output = quire(dir.path(), &["properties", "unknown.md", "--json"]);
    assert_exit(&output, 1, "unknown.md");
    assert!(output.stdout.starts_with(b"{"), "no payload");
}

// A glob that matches nothing has validated nothing, also beside one that does.
#[trace("FR-007-AC-3")]
#[test]
fn validate_fails_a_glob_that_matches_no_file() {
    let dir = with_an_unknown_type();
    let output = quire(dir.path(), &["validate", "valid*.md", "absent/*.md"]);
    assert_exit(&output, 3, "absent/*.md");
}

#[trace("FR-014-AC-1")]
#[test]
fn an_okf_error_in_the_first_of_two_bundles_fails_the_run() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (bundle, text) in [
        ("untyped", "---\nid: X-001\n---\n\n# X\n"),
        ("typed", "---\nid: X-002\ntype: Note\n---\n\n# X\n"),
    ] {
        fs::create_dir(dir.path().join(bundle)).expect("mkdir");
        fs::write(dir.path().join(bundle).join("x.md"), text).expect("write");
    }
    let clean = quire(dir.path(), &["validate", "--okf", "typed"]);
    assert_exit(&clean, 0, "");
    let output = quire(dir.path(), &["validate", "--okf", "untyped", "typed"]);
    assert_exit(&output, 3, "x.md");
}

#[cfg(unix)]
#[trace("FR-007-AC-8")]
#[test]
fn an_edit_whose_output_cannot_be_written_exits_4() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("doc.md"), "# T\n\n## A\n\nold\n").expect("write");
    fs::write(dir.path().join("new.md"), "new\n").expect("write");
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).expect("mkdir");
    let permissions = |mode| {
        fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).expect("chmod");
    };
    permissions(0o555);
    let output = common::quire()
        .current_dir(dir.path())
        .args(["edit", "doc.md", "--heading", "A", "--content", "new.md"])
        .args(["--out", "locked/doc.md"])
        .output()
        .expect("run quire");
    permissions(0o755);
    assert_exit(&output, 4, "writing edit output");
}

/// A scope with a source file the extractor cannot read, beside one it can.
fn with_an_unreadable_source() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::create_dir(dir.path().join("src")).expect("mkdir");
    fs::write(dir.path().join("src/good.rs"), "fn good() {}\n").expect("write");
    fs::write(dir.path().join("src/lost.rs"), b"fn lost() {} // \xe9\n").expect("write");
    dir
}

#[trace("FR-019-AC-5")]
#[test]
fn symbols_names_a_source_file_it_cannot_read() {
    let dir = with_an_unreadable_source();
    let output = quire(dir.path(), &["symbols", "--scope", ".", "--json"]);
    assert_exit(&output, 0, "lost.rs");
}

#[trace("FR-045-AC-22")]
#[test]
fn trace_names_a_source_file_it_cannot_read() {
    let dir = with_an_unreadable_source();
    for format in ["human", "json", "tsv"] {
        let output = common::quire()
            .current_dir(dir.path())
            .args(["trace", "--scope", ".", "--id", "FR-001-AC-1"])
            .args(["--format", format, "--module"])
            .arg(common::fixture_root().join("json-contract/module"))
            .output()
            .expect("run quire");
        assert_exit(&output, 0, "lost.rs");
    }
}
