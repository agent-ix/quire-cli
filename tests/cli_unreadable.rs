//! A specification document that cannot be read is named and never lets a
//! strict run succeed. Trace ids sit on the tests, not in this header.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;

use ix_trace_rs::trace;
use tempfile::TempDir;

/// How a document that would fail the run is damaged.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Damage {
    NotUtf8,
    Mode000,
    BrokenFrontmatter,
    Symlink,
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, text).expect("write fixture");
}

fn damage(root: &Path, relative: &str, how: Damage) {
    let path = root.join(relative);
    match how {
        Damage::NotUtf8 => {
            let mut bytes = fs::read(&path).expect("read");
            bytes.push(0xE9);
            fs::write(&path, bytes).expect("write");
        }
        Damage::Mode000 => {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).expect("chmod");
            assert!(
                fs::read(&path).is_err(),
                "cannot check a mode 000 document: {} is still readable (running as root, \
                 or a file system without permissions)",
                path.display()
            );
        }
        Damage::BrokenFrontmatter => {
            let text = fs::read_to_string(&path).expect("read");
            let broken = text.replacen("id: ", "id: [", 1);
            assert_ne!(text, broken, "the fixture has no id to break");
            fs::write(&path, broken).expect("write");
        }
        Damage::Symlink => {
            let target: PathBuf = root
                .join("outside-spec")
                .join(path.file_name().expect("file name"));
            fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
            fs::rename(&path, &target).expect("move");
            std::os::unix::fs::symlink(&target, &path).expect("symlink");
        }
    }
}

fn run(root: &Path, args: &[&str]) -> Output {
    common::quire()
        .current_dir(root)
        .args(args)
        .output()
        .expect("run quire")
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_passes(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", text(output));
}

// The exit codes of FR-007-AC-12: a report command writes its report and
// finds it failing; `validate` has no report.
const REPORT: i32 = 1;
const REFUSED: i32 = 2;
const INVALID: i32 = 3;

/// Exits `code` and names one of `names`.
fn assert_fails_naming(output: &Output, code: i32, names: &[&str]) {
    let all = text(output);
    assert_eq!(output.status.code(), Some(code), "{all}");
    assert!(
        names.iter().any(|name| all.contains(name)),
        "none of {names:?} is named: {all}"
    );
}

// One test-matrix corpus: `spec/tests.md` is backed; `spec/extra.md` holds a
// row marked done that no test backs.
const MATRIX_MODULE: &str = "name: m\nartifact_types:\n- name: TestMatrix\ntraceability:\n  trace_targets:\n  - name: case\n    archetype: TestMatrix\n    section: Cases\n    id_column: ID\n  document_references:\n  - name: traces-to\n    archetype: TestMatrix\n    section: Cases\n    column: Traces To\n    row_id_column: ID\n    pattern: '(TC-\\d+)'\n    targets: [case]\n  status:\n    column: Status\n    complete: [done]\n  trace_tags:\n    markers:\n    - name: rust-marker\n      language: rust\n      pattern: '#\\[trace\\(\"([^\"]+)\"\\)\\]'\n      template: '#[trace({{ids}})]'\n";

fn test_matrix(id: &str, row: &str) -> String {
    format!(
        "---\nid: {id}\ntype: TestMatrix\n---\n\n## Cases\n\n| ID | Traces To | Status |\n\
         |----|-----------|--------|\n| {row} | {row} | done |\n"
    )
}

fn case_corpus() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    write(dir.path(), "m/manifest.yaml", MATRIX_MODULE);
    write(
        dir.path(),
        "spec/tests.md",
        &test_matrix("TM-001", "TC-001"),
    );
    write(
        dir.path(),
        "src/lib.rs",
        "#[trace(\"TC-001\")]\n#[test]\nfn t() {}\n",
    );
    dir
}

fn case_corpus_with_open_row() -> TempDir {
    let dir = case_corpus();
    write(
        dir.path(),
        "spec/extra.md",
        &test_matrix("TM-002", "TC-002"),
    );
    dir
}

const COVERAGE: &[&str] = &["coverage", "--scope", ".", "--module", "m", "--strict"];
const OKF: &[&str] = &[
    "validate", "--okf", "--scope", ".", "--module", "m", "--strict",
];
const VALIDATE: &[&str] = &[
    "validate",
    "--scope",
    ".",
    "spec/*.md",
    "--module",
    "m",
    "--strict",
];

// One rule corpus for `matrix` and `relations`, from the JSON contract module:
// R-001 is tagged; R-002 and the concern it addresses are not.
fn rule_document(id: &str, concern: &str) -> String {
    format!(
        "---\nid: {id}\ntype: Rule\ntitle: {id}\nrelationships:\n  - target: \"{concern}\"\n    \
         type: \"addresses\"\n---\n\n# {id}\n\n## Acceptance Criteria\n\n\
         | ID | Criteria | Verification |\n|----|----------|--------------|\n\
         | {id}-AC-1 | The system shall hold. | Test |\n"
    )
}

fn concern_document(id: &str) -> String {
    format!("---\nid: {id}\ntype: Concern\ntitle: {id}\n---\n\n# {id}\n")
}

fn rule_corpus() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    write(
        dir.path(),
        "module/manifest.yaml",
        include_str!("fixtures/json-contract/module/manifest.yaml"),
    );
    write(
        dir.path(),
        "spec/R-001.md",
        &rule_document("R-001", "C-001"),
    );
    write(dir.path(), "spec/C-001.md", &concern_document("C-001"));
    write(
        dir.path(),
        "src/lib.rs",
        "#[trace(\"R-001-AC-1\")]\n#[test]\nfn t() {}\n",
    );
    dir
}

fn rule_corpus_with_open_rows() -> TempDir {
    let dir = rule_corpus();
    write(
        dir.path(),
        "spec/R-002.md",
        &rule_document("R-002", "C-002"),
    );
    write(dir.path(), "spec/C-002.md", &concern_document("C-002"));
    dir
}

const MATRIX: &[&str] = &["matrix", "--scope", ".", "--module", "module", "--strict"];
const RELATIONS: &[&str] = &[
    "relations",
    "--scope",
    ".",
    "--module",
    "module",
    "--strict",
];

// Controls: the strict verdicts below depend on the damaged document.

#[trace("FR-007-AC-7")]
#[test]
fn coverage_strict_passes_clean_and_names_an_open_row() {
    assert_passes(&run(case_corpus().path(), COVERAGE));
    let open = case_corpus_with_open_row();
    assert_fails_naming(&run(open.path(), COVERAGE), REPORT, &["extra.md"]);
}

#[trace("FR-007-AC-7")]
#[test]
fn matrix_strict_passes_clean_and_names_an_untagged_criterion() {
    assert_passes(&run(rule_corpus().path(), MATRIX));
    let open = rule_corpus_with_open_rows();
    assert_fails_naming(&run(open.path(), MATRIX), REPORT, &["R-002-AC-1"]);
}

#[trace("FR-030-AC-10")]
#[test]
fn relations_strict_passes_clean_and_names_an_unverified_row() {
    assert_passes(&run(rule_corpus().path(), RELATIONS));
    let open = rule_corpus_with_open_rows();
    assert_fails_naming(&run(open.path(), RELATIONS), REPORT, &["C-002"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn validate_strict_names_a_document_that_is_not_utf8() {
    let dir = case_corpus_with_open_row();
    assert_passes(&run(dir.path(), VALIDATE));
    damage(dir.path(), "spec/extra.md", Damage::NotUtf8);
    assert_fails_naming(&run(dir.path(), VALIDATE), INVALID, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn validate_strict_names_a_document_without_read_permission() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::Mode000);
    assert_fails_naming(&run(dir.path(), VALIDATE), REFUSED, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn validate_strict_names_a_document_with_broken_frontmatter() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::BrokenFrontmatter);
    assert_fails_naming(&run(dir.path(), VALIDATE), INVALID, &["extra.md"]);
}

// The link is followed or refused: either way the run fails on the document and
// names it.
#[trace("FR-007-AC-12")]
#[test]
fn validate_strict_reads_or_names_a_symlinked_document() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::BrokenFrontmatter);
    damage(dir.path(), "spec/extra.md", Damage::Symlink);
    assert_fails_naming(&run(dir.path(), VALIDATE), INVALID, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn validate_okf_strict_names_a_document_with_broken_frontmatter() {
    let dir = case_corpus_with_open_row();
    assert_passes(&run(dir.path(), OKF));
    damage(dir.path(), "spec/extra.md", Damage::BrokenFrontmatter);
    assert_fails_naming(&run(dir.path(), OKF), INVALID, &["extra.md"]);
}

// Coverage.

fn coverage_names_the_damaged_document(how: Damage) {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", how);
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: coverage --strict drops a document that is not UTF-8"]
fn coverage_strict_names_a_document_that_is_not_utf8() {
    coverage_names_the_damaged_document(Damage::NotUtf8);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: coverage --strict drops an unreadable document"]
fn coverage_strict_names_a_document_without_read_permission() {
    coverage_names_the_damaged_document(Damage::Mode000);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: coverage --strict drops a document with broken frontmatter"]
fn coverage_strict_names_a_document_with_broken_frontmatter() {
    coverage_names_the_damaged_document(Damage::BrokenFrontmatter);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: coverage --strict drops a symlinked document"]
fn coverage_strict_reads_or_names_a_symlinked_document() {
    coverage_names_the_damaged_document(Damage::Symlink);
}

// Matrix.

fn matrix_names_the_damaged_document(how: Damage, names: &[&str]) {
    let dir = rule_corpus_with_open_rows();
    damage(dir.path(), "spec/R-002.md", how);
    assert_fails_naming(&run(dir.path(), MATRIX), REPORT, names);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: matrix --strict drops a document that is not UTF-8"]
fn matrix_strict_names_a_document_that_is_not_utf8() {
    matrix_names_the_damaged_document(Damage::NotUtf8, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: matrix --strict drops an unreadable document"]
fn matrix_strict_names_a_document_without_read_permission() {
    matrix_names_the_damaged_document(Damage::Mode000, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: matrix --strict drops a document with broken frontmatter"]
fn matrix_strict_names_a_document_with_broken_frontmatter() {
    matrix_names_the_damaged_document(Damage::BrokenFrontmatter, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: matrix --strict drops a symlinked document"]
fn matrix_strict_reads_or_names_a_symlinked_document() {
    matrix_names_the_damaged_document(Damage::Symlink, &["R-002.md", "R-002-AC-1"]);
}

// Relations. The rule and its concern are both damaged: with only one of them
// gone the other still reports an open row.

fn relations_names_the_damaged_documents(how: Damage, names: &[&str]) {
    let dir = rule_corpus_with_open_rows();
    damage(dir.path(), "spec/R-002.md", how);
    damage(dir.path(), "spec/C-002.md", how);
    assert_fails_naming(&run(dir.path(), RELATIONS), REPORT, names);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: relations --strict drops documents that are not UTF-8"]
fn relations_strict_names_a_document_that_is_not_utf8() {
    relations_names_the_damaged_documents(Damage::NotUtf8, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: relations --strict drops unreadable documents"]
fn relations_strict_names_a_document_without_read_permission() {
    relations_names_the_damaged_documents(Damage::Mode000, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: relations --strict drops documents with broken frontmatter"]
fn relations_strict_names_a_document_with_broken_frontmatter() {
    relations_names_the_damaged_documents(Damage::BrokenFrontmatter, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: relations --strict drops symlinked documents"]
fn relations_strict_reads_or_names_a_symlinked_document() {
    relations_names_the_damaged_documents(Damage::Symlink, &["R-002", "C-002"]);
}

// `validate --okf`.

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: validate --okf --strict is silent on a document that is not UTF-8"]
fn validate_okf_strict_names_a_document_that_is_not_utf8() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::NotUtf8);
    assert_fails_naming(&run(dir.path(), OKF), INVALID, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: validate --okf --strict is silent on an unreadable document"]
fn validate_okf_strict_names_a_document_without_read_permission() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::Mode000);
    assert_fails_naming(&run(dir.path(), OKF), REFUSED, &["extra.md"]);
}

/// A document without `type` fails an OKF bundle (FR-014-AC-8); behind a
/// symlink it has to fail it too.
fn untyped_corpus() -> TempDir {
    let dir = case_corpus();
    write(dir.path(), "spec/extra.md", "---\nid: X-001\n---\n\n# X\n");
    dir
}

#[trace("FR-014-AC-8")]
#[test]
fn validate_okf_strict_names_an_untyped_document() {
    assert_fails_naming(&run(untyped_corpus().path(), OKF), INVALID, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
#[ignore = "PLAT-2550: validate --okf --strict drops a symlinked document"]
fn validate_okf_strict_reads_or_names_a_symlinked_document() {
    let dir = untyped_corpus();
    damage(dir.path(), "spec/extra.md", Damage::Symlink);
    assert_fails_naming(&run(dir.path(), OKF), INVALID, &["extra.md"]);
}
