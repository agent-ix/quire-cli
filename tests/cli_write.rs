//! FR-051: a command that writes a file the caller owns leaves it holding its
//! earlier content or the complete new content.
#![cfg(unix)]

mod common;

use ix_trace_rs::trace;
use std::fs;
use std::os::unix::fs::{symlink, FileTypeExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

use common::{quire, quire_binary};

/// Far larger than the file size limit of [`limited`].
const PADDING_LINES: usize = 8_000;

fn document(body: &str) -> String {
    let padding = "one line of text that fills the document past the limit\n".repeat(PADDING_LINES);
    format!("---\nid: FR-001\ntype: FR\n---\n## A\n\n{body}\n\n## B\n\n{padding}")
}

/// `quire` under a file size limit, so a write of a larger file fails part way,
/// as it does on a full disk.
fn limited(args: &[&str], cwd: &Path) -> Output {
    Command::new("sh")
        .args(["-c", "ulimit -f 64; trap '' XFSZ; exec \"$0\" \"$@\""])
        .arg(quire_binary())
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run sh")
}

fn run(args: &[&str], cwd: &Path) -> Output {
    quire()
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run quire")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
}

/// A directory holding `doc.md` and the replacement content `new.txt`.
fn edit_dir() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("doc.md"), document("old")).expect("write document");
    fs::write(dir.path().join("new.txt"), "\nNEW\n\n").expect("write content");
    dir
}

fn edit_args(out: &str) -> [&str; 8] {
    [
        "edit",
        "doc.md",
        "--heading",
        "A",
        "--content",
        "new.txt",
        "--out",
        out,
    ]
}

/// A bundle whose documents each hold one reference `fix` can link.
fn bundle(referring: &[&str]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    fs::write(
        dir.path().join("FR-008-byte.md"),
        "---\nid: FR-008\ntype: FR\n---\n# FR-008\n",
    )
    .expect("write target");
    for (number, relative) in referring.iter().enumerate() {
        let path = dir.path().join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create directory");
        fs::write(path, referring_document(number)).expect("write document");
    }
    dir
}

fn referring_document(number: usize) -> String {
    document("See FR-008 here.").replace("id: FR-001", &format!("id: FR-{:03}", number + 1))
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[trace("FR-051-AC-1")]
#[test]
fn edit_whose_write_fails_leaves_the_document_and_no_temporary_file() {
    let dir = edit_dir();
    let output = limited(&edit_args("doc.md"), dir.path());

    assert!(!output.status.success(), "{}", stderr(&output));
    let after = fs::read(dir.path().join("doc.md")).expect("read document");
    assert_eq!(after.len(), document("old").len(), "document was cut short");
    assert!(after == document("old").into_bytes(), "document changed");
    assert_eq!(names(dir.path()), ["doc.md", "new.txt"]);
}

#[trace("FR-051-AC-2")]
#[test]
fn fix_whose_write_fails_leaves_the_document_and_no_temporary_file() {
    let dir = bundle(&["FR-001-foo.md"]);
    let output = limited(&["fix", ".", "--write"], dir.path());

    assert!(!output.status.success(), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("written before the failure: none; not written: "),
        "{}",
        stderr(&output)
    );
    let after = fs::read(dir.path().join("FR-001-foo.md")).expect("read document");
    let before = referring_document(0).into_bytes();
    assert_eq!(after.len(), before.len(), "document was cut short");
    assert!(after == before, "document changed");
    assert_eq!(names(dir.path()), ["FR-001-foo.md", "FR-008-byte.md"]);
}

#[trace("FR-051-AC-3")]
#[test]
fn replaced_file_keeps_its_mode_and_a_new_file_gets_the_usual_mode() {
    let dir = edit_dir();
    let doc = dir.path().join("doc.md");
    set_mode(&doc, 0o751);

    assert!(run(&edit_args("doc.md"), dir.path()).status.success());
    assert_eq!(mode(&doc), 0o751);

    assert!(run(&edit_args("new.md"), dir.path()).status.success());
    let usual = dir.path().join("usual");
    fs::write(&usual, "").expect("write");
    assert_eq!(mode(&dir.path().join("new.md")), mode(&usual));
}

#[trace("FR-051-AC-4")]
#[test]
fn symbolic_link_stays_a_link_and_its_target_gets_the_content() {
    let dir = edit_dir();
    fs::create_dir(dir.path().join("real")).expect("create directory");
    fs::rename(dir.path().join("doc.md"), dir.path().join("real/doc.md")).expect("move");
    symlink("real/doc.md", dir.path().join("doc.md")).expect("link");

    assert!(run(&edit_args("doc.md"), dir.path()).status.success());
    symlink("real/made.md", dir.path().join("to-new.md")).expect("link");
    assert!(run(&edit_args("to-new.md"), dir.path()).status.success());

    for (link, target) in [("doc.md", "real/doc.md"), ("to-new.md", "real/made.md")] {
        let link = dir.path().join(link);
        assert!(fs::symlink_metadata(&link)
            .expect("link")
            .file_type()
            .is_symlink());
        let content = fs::read_to_string(dir.path().join(target)).expect("read target");
        assert!(content.contains("## A\n\nNEW\n\n## B"), "{link:?}");
    }
    assert_eq!(names(&dir.path().join("real")), ["doc.md", "made.md"]);
}

#[trace("FR-051-AC-5")]
#[test]
fn target_without_write_permission_is_refused() {
    let dir = edit_dir();
    let doc = dir.path().join("doc.md");
    set_mode(&doc, 0o444);

    let output = run(&edit_args("doc.md"), dir.path());
    assert!(!output.status.success());
    assert!(fs::read_to_string(&doc).expect("read") == document("old"));
    assert_eq!(mode(&doc), 0o444);
    assert_eq!(names(dir.path()), ["doc.md", "new.txt"]);
}

#[trace("FR-051-AC-6")]
#[test]
fn directory_that_allows_no_new_file_is_named_and_the_document_is_kept() {
    let dir = edit_dir();
    let held = dir.path().join("held");
    fs::create_dir(&held).expect("create directory");
    fs::write(held.join("kept.md"), document("old")).expect("write");
    set_mode(&held, 0o555);

    let output = run(&edit_args("held/kept.md"), dir.path());
    set_mode(&held, 0o755);
    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(
        message.contains("cannot create a temporary file in") && message.contains("held"),
        "{message}"
    );
    assert!(fs::read_to_string(held.join("kept.md")).expect("read") == document("old"));
}

#[trace("FR-051-AC-7")]
#[test]
fn fix_over_several_files_names_the_written_and_the_unwritten() {
    let dir = bundle(&["a/FR-001-a.md", "b/FR-002-b.md", "c/FR-003-c.md"]);
    set_mode(&dir.path().join("b/FR-002-b.md"), 0o444);

    let output = run(&["fix", ".", "--write"], dir.path());

    assert!(!output.status.success());
    let message = stderr(&output);
    let report = message
        .split_once("written before the failure: ")
        .unwrap_or_else(|| panic!("no report: {message}"))
        .1;
    let (written, unwritten) = report.split_once("; not written: ").expect("both lists");
    assert!(written.contains("FR-001-a.md"), "{message}");
    assert!(
        !written.contains("FR-002-b.md") && !written.contains("FR-003-c.md"),
        "{message}"
    );
    assert!(
        unwritten.contains("FR-002-b.md") && unwritten.contains("FR-003-c.md"),
        "{message}"
    );
    let read = |path: &str| fs::read_to_string(dir.path().join(path)).expect("read");
    assert!(read("a/FR-001-a.md").contains("[FR-008]("));
    assert!(read("b/FR-002-b.md") == referring_document(1));
    assert!(read("c/FR-003-c.md") == referring_document(2));
}

#[trace("FR-051-AC-8")]
#[test]
fn device_receives_the_content_and_stays_a_device() {
    let dir = edit_dir();
    let output = run(&edit_args("/dev/null"), dir.path());

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(fs::metadata("/dev/null")
        .expect("metadata")
        .file_type()
        .is_char_device());
}
