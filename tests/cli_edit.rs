//! Edit subcommand ITs.
//! Covers FR-012 (section/block byte-exact writeback via the CLI).

mod common;

use ix_trace_rs::trace;
use std::io::Write;

use assert_cmd::prelude::*;
use predicates::prelude::*;

use common::quire;

const EDIT_DOC: &str = "\
---
id: FR-012
type: FR
---
# [FR-012] Title

## Description

old description

## Behavior {#blk-behavior}

old behavior

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-012-AC-1 | TODO | Integration Test |
";

fn write_tmp(contents: &str, suffix: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-edit-{}-{suffix}", std::process::id()));
    std::fs::write(&p, contents).unwrap();
    p
}

// FR-012-AC-1: `edit --heading` replaces the section body and leaves
// the rest byte-identical.
#[trace("FR-012-AC-1")]
#[test]
fn edit_by_heading_replaces_body_and_leaves_rest_byte_identical() {
    let doc = write_tmp(EDIT_DOC, "heading.md");
    let content = write_tmp("\nnew description text\n", "heading-body.txt");
    let assert = quire()
        .arg("edit")
        .arg(&doc)
        .arg("--heading")
        .arg("Description")
        .arg("--content")
        .arg(&content)
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();

    // The whole document, with only the section body replaced.
    assert_eq!(
        out,
        EDIT_DOC.replace("\nold description\n\n", "\nnew description text\n")
    );
}

// FR-012-AC-3: `edit --out <input>` edits the document in place.
#[trace("FR-012-AC-3")]
#[test]
fn edit_writes_in_place_with_out_pointing_at_input() {
    let doc = write_tmp(EDIT_DOC, "inplace.md");
    let content = write_tmp(
        "\n| ID | Criteria | Verification |\n|----|----------|--------------|\n\
         | FR-012-AC-1 | Given X, when Y, then Z | Integration Test |\n",
        "inplace-body.txt",
    );
    quire()
        .arg("edit")
        .arg(&doc)
        .arg("--heading")
        .arg("Acceptance Criteria")
        .arg("--content")
        .arg(&content)
        .arg("--out")
        .arg(&doc)
        .assert()
        .success();
    let updated = std::fs::read_to_string(&doc).unwrap();
    assert!(updated.contains("Given X, when Y, then Z"));
    assert!(!updated.contains("| FR-012-AC-1 | TODO |"));
    // Untouched sections survive the in-place rewrite.
    assert!(updated.contains("## Description\n\nold description\n"));
}

// FR-012-AC-2: `edit --block-id` replaces the full stable block.
#[trace("FR-012-AC-2")]
#[test]
fn edit_by_block_id_replaces_full_block() {
    let doc = write_tmp(EDIT_DOC, "block.md");
    // update_block takes the FULL block rendering: heading line + body.
    let content = write_tmp(
        "## Behavior {#blk-behavior}\n\nnew behavior body\n",
        "block-body.txt",
    );
    let assert = quire()
        .arg("edit")
        .arg(&doc)
        .arg("--block-id")
        .arg("blk-behavior")
        .arg("--content")
        .arg(&content)
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.contains("new behavior body"));
    assert!(!out.contains("old behavior"));
    assert!(out.contains("## Description\n\nold description\n"));
}

// FR-012-AC-1: `--content` names a FILE to read the replacement from,
// never the replacement text itself. Both halves are asserted, because the
// happy path alone passes on an implementation that inserts the argument
// verbatim whenever it happens to be readable: the file's bytes land in the
// document, and a `--content` path that does not exist is a named error rather
// than a literal insertion.
#[trace("FR-012-AC-1")]
#[test]
fn it_043_content_names_a_file_to_read_not_the_text_to_insert() {
    let doc = write_tmp(EDIT_DOC, "content-file.md");
    let content = write_tmp("\nreplacement read from a file\n", "content-file-body.txt");
    let assert = quire()
        .arg("edit")
        .arg(&doc)
        .arg("--heading")
        .arg("Description")
        .arg("--content")
        .arg(&content)
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.contains("replacement read from a file"));
    // The path itself is never what lands in the document.
    assert!(
        !out.contains(content.to_str().unwrap()),
        "the --content path leaked into the document: {out}"
    );

    let missing = std::env::temp_dir().join(format!(
        "quire-cli-it-043-absent-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&missing);
    let untouched = write_tmp(EDIT_DOC, "content-file-absent.md");
    let out = quire()
        .arg("edit")
        .arg(&untouched)
        .arg("--heading")
        .arg("Description")
        .arg("--content")
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty(), "no partial document on stdout");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--content"),
        "the diagnostic must name --content; got: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// FR-012-AC-4: `edit` on a missing section exits 1 without writing
// the input.
#[trace("FR-012-AC-4")]
#[test]
fn edit_missing_heading_exits_1_without_writing() {
    let doc = write_tmp(EDIT_DOC, "missing.md");
    let content = write_tmp("x", "missing-body.txt");
    let out = quire()
        .arg("edit")
        .arg(&doc)
        .arg("--heading")
        .arg("Nonexistent")
        .arg("--content")
        .arg(&content)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    // The input file is left untouched.
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), EDIT_DOC);
}

// FR-012-AC-5: `edit` with BOTH selectors is rejected.
#[trace("FR-012-AC-5")]
#[test]
fn edit_rejects_both_selectors_as_argv_error() {
    let doc = write_tmp(EDIT_DOC, "argv.md");
    let content = write_tmp("x", "argv-body.txt");
    quire()
        .arg("edit")
        .arg(&doc)
        .arg("--heading")
        .arg("Description")
        .arg("--block-id")
        .arg("blk-behavior")
        .arg("--content")
        .arg(&content)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("cannot be used with"));
}

// FR-012-AC-5: and `edit` with NEITHER selector is rejected — the row
// covers both halves of "both/neither".
#[trace("FR-012-AC-5")]
#[test]
fn edit_requires_a_selector() {
    let doc = write_tmp(EDIT_DOC, "noselector.md");
    let content = write_tmp("x", "noselector-body.txt");
    let out = quire()
        .arg("edit")
        .arg(&doc)
        .arg("--content")
        .arg(&content)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("exactly one of --heading or --block-id"));
}

// FR-012-AC-6: `edit` with `-` for both doc and content is a user
// error.
#[trace("FR-012-AC-6")]
#[test]
fn edit_rejects_doc_and_content_both_stdin() {
    let mut child = quire()
        .arg("edit")
        .arg("-")
        .arg("--heading")
        .arg("Description")
        .arg("--content")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // The child rejects the both-stdin-args combination before it reads stdin,
    // so this write races the child's exit: if the child has already closed its
    // stdin we get a (harmless, expected) BrokenPipe. The real assertions are
    // the exit code and the stderr message, so don't let the race panic.
    let _ = child.stdin.take().unwrap().write_all(b"x");
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("both <doc> and --content from stdin"));
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn a_change_outside_the_edited_section_fails_the_edit_check() {
    common::fault_check::require_failure(
        "edit_by_heading_replaces_body_and_leaves_rest_byte_identical",
        "lost behavior",
        &common::fault_check::altered_output("edit", "old behavior", "lost behavior"),
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_edit");
}
