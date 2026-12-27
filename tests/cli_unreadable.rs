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
fn coverage_strict_names_a_document_that_is_not_utf8() {
    coverage_names_the_damaged_document(Damage::NotUtf8);
}

#[trace("FR-007-AC-12")]
#[test]
fn coverage_strict_names_a_document_without_read_permission() {
    coverage_names_the_damaged_document(Damage::Mode000);
}

#[trace("FR-007-AC-12")]
#[test]
fn coverage_strict_names_a_document_with_broken_frontmatter() {
    coverage_names_the_damaged_document(Damage::BrokenFrontmatter);
}

#[trace("FR-007-AC-12")]
#[test]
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
fn matrix_strict_names_a_document_that_is_not_utf8() {
    matrix_names_the_damaged_document(Damage::NotUtf8, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn matrix_strict_names_a_document_without_read_permission() {
    matrix_names_the_damaged_document(Damage::Mode000, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn matrix_strict_names_a_document_with_broken_frontmatter() {
    matrix_names_the_damaged_document(Damage::BrokenFrontmatter, &["R-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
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
fn relations_strict_names_a_document_that_is_not_utf8() {
    relations_names_the_damaged_documents(Damage::NotUtf8, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn relations_strict_names_a_document_without_read_permission() {
    relations_names_the_damaged_documents(Damage::Mode000, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn relations_strict_names_a_document_with_broken_frontmatter() {
    relations_names_the_damaged_documents(Damage::BrokenFrontmatter, &["R-002.md", "C-002.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
fn relations_strict_reads_or_names_a_symlinked_document() {
    relations_names_the_damaged_documents(Damage::Symlink, &["R-002", "C-002"]);
}

// `validate --okf`.

#[trace("FR-007-AC-12")]
#[test]
fn validate_okf_strict_names_a_document_that_is_not_utf8() {
    let dir = case_corpus_with_open_row();
    damage(dir.path(), "spec/extra.md", Damage::NotUtf8);
    assert_fails_naming(&run(dir.path(), OKF), INVALID, &["extra.md"]);
}

#[trace("FR-007-AC-12")]
#[test]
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
fn validate_okf_strict_reads_or_names_a_symlinked_document() {
    let dir = untyped_corpus();
    damage(dir.path(), "spec/extra.md", Damage::Symlink);
    assert_fails_naming(&run(dir.path(), OKF), INVALID, &["extra.md"]);
}

// Without `--strict` the report is written and the input is still named
// (FR-017-AC-27, FR-026-AC-18, FR-030-AC-31).

const MATRIX_REPORT: &[&str] = &["matrix", "--scope", ".", "--module", "module"];
const RELATIONS_REPORT: &[&str] = &["relations", "--scope", ".", "--module", "module"];
const COVERAGE_REPORT: &[&str] = &["coverage", "--scope", ".", "--module", "m"];

fn assert_passes_naming(output: &Output, name: &str) {
    assert_passes(output);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(name), "{name} is not named: {stderr}");
}

#[trace("FR-017-AC-27")]
#[test]
fn coverage_names_an_unread_document_in_every_format() {
    let dir = case_corpus();
    write(dir.path(), "spec/extra.md", "---\nid: [\n---\n");
    for format in ["human", "json", "tsv"] {
        let args = [COVERAGE_REPORT, &["--format", format]].concat();
        assert_passes_naming(&run(dir.path(), &args), "not read: spec/extra.md");
    }
}

#[trace("FR-017-AC-27")]
#[test]
fn coverage_strict_fails_on_a_source_file_that_was_not_read() {
    let dir = case_corpus();
    assert_passes(&run(dir.path(), COVERAGE));
    fs::write(dir.path().join("src/latin.rs"), b"// caf\xe9\n").expect("write");
    assert_passes_naming(&run(dir.path(), COVERAGE_REPORT), "latin.rs");
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &["latin.rs"]);
}

#[trace("FR-026-AC-18")]
#[test]
fn matrix_names_an_unread_document_and_strict_fails_on_it() {
    let dir = rule_corpus();
    write(dir.path(), "spec/broken.md", "---\nid: [\n---\n");
    for format in ["markdown", "json", "tsv", "human"] {
        let args = [MATRIX_REPORT, &["--format", format]].concat();
        assert_passes_naming(&run(dir.path(), &args), "not read: spec/broken.md");
    }
    assert_fails_naming(&run(dir.path(), MATRIX), REPORT, &["broken.md"]);
}

#[trace("FR-026-AC-7", "FR-026-AC-18")]
#[test]
fn matrix_json_names_an_unread_source_and_keeps_the_read_entries() {
    let dir = rule_corpus();
    let args = [MATRIX_REPORT, &["--format", "json"]].concat();
    let read_matrix = |output: &Output| {
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("matrix JSON");
        report["coverage_matrix"].clone()
    };
    let clean = run(dir.path(), &args);
    assert_passes(&clean);
    let clean = read_matrix(&clean);
    assert!(clean.get("unread_sources").is_none(), "{clean}");
    assert_eq!(
        clean["entries"].as_array().map(Vec::len),
        Some(1),
        "{clean}"
    );

    fs::write(dir.path().join("src/latin.rs"), b"// caf\xe9\n").expect("write");
    let output = run(dir.path(), &args);
    assert_passes_naming(&output, "not read: src/latin.rs");
    let matrix = read_matrix(&output);
    let unread = matrix["unread_sources"].as_array().expect("unread sources");
    assert_eq!(unread.len(), 1, "{matrix}");
    assert_eq!(unread[0]["path"], "src/latin.rs", "{matrix}");
    assert_eq!(unread[0]["reason"], "unreadable", "{matrix}");
    assert_eq!(matrix["entries"], clean["entries"]);

    let strict_args = [args.as_slice(), &["--strict"]].concat();
    let strict = run(dir.path(), &strict_args);
    assert_eq!(strict.status.code(), Some(REPORT), "{}", text(&strict));
    assert_eq!(read_matrix(&strict), matrix);
}

#[trace("FR-030-AC-31")]
#[test]
fn relations_names_an_unread_document_and_strict_fails_on_it() {
    let dir = rule_corpus();
    write(dir.path(), "spec/broken.md", "---\nid: [\n---\n");
    assert_passes_naming(
        &run(dir.path(), RELATIONS_REPORT),
        "not read: spec/broken.md",
    );
    assert_fails_naming(&run(dir.path(), RELATIONS), REPORT, &["broken.md"]);
}

// A table whose id column has another header states a criterion that no count
// holds.
#[trace("FR-017-AC-27", "FR-026-AC-18", "FR-030-AC-31")]
#[test]
fn strict_fails_on_a_criteria_row_that_is_in_no_count() {
    const COVERAGE_OF_RULES: &[&str] =
        &["coverage", "--scope", ".", "--module", "module", "--strict"];
    let dir = rule_corpus();
    assert_passes(&run(dir.path(), COVERAGE_OF_RULES));
    assert_passes(&run(dir.path(), MATRIX));
    assert_passes(&run(dir.path(), RELATIONS));
    let rule = fs::read_to_string(dir.path().join("spec/R-001.md")).expect("read");
    write(
        dir.path(),
        "spec/R-001.md",
        &format!("{rule}\n| Id no. | Criteria |\n|----|----|\n| R-001-AC-2 | Another. |\n"),
    );
    assert_fails_naming(&run(dir.path(), MATRIX), REPORT, &["in no count"]);
    assert_fails_naming(&run(dir.path(), RELATIONS), REPORT, &["in no count"]);
    assert_fails_naming(
        &run(dir.path(), COVERAGE_OF_RULES),
        REPORT,
        &["in no count"],
    );
}

// A key that one mapping gives twice is named by each command that reads the
// document, with the exit code of frontmatter that cannot be parsed
// (PLAT-2901).

fn repeat_key(root: &Path, relative: &str) {
    let path = root.join(relative);
    let text = fs::read_to_string(&path).expect("read");
    let repeated = text.replacen("---\n", "---\nnote: first\nnote: second\n", 1);
    fs::write(&path, repeated).expect("write");
}

const NAMED_KEY: &str =
    "the key 'note' is given twice in one mapping, on line 2 and again on line 3";

#[trace("FR-017-AC-27")]
#[test]
fn coverage_shows_a_repeated_key_and_strict_fails_on_it() {
    let dir = case_corpus();
    repeat_key(dir.path(), "spec/tests.md");
    let output = run(dir.path(), COVERAGE_REPORT);
    assert_passes(&output);
    assert!(text(&output).contains(NAMED_KEY), "{}", text(&output));
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &[NAMED_KEY]);
}

#[trace("FR-026-AC-18")]
#[test]
fn matrix_shows_a_repeated_key_and_strict_fails_on_it() {
    let dir = rule_corpus();
    repeat_key(dir.path(), "spec/R-001.md");
    assert_passes_naming(&run(dir.path(), MATRIX_REPORT), NAMED_KEY);
    assert_fails_naming(&run(dir.path(), MATRIX), REPORT, &[NAMED_KEY]);
}

#[trace("FR-030-AC-31")]
#[test]
fn relations_shows_a_repeated_key_and_strict_fails_on_it() {
    let dir = rule_corpus();
    repeat_key(dir.path(), "spec/C-001.md");
    assert_passes_naming(&run(dir.path(), RELATIONS_REPORT), NAMED_KEY);
    assert_fails_naming(
        &run(dir.path(), RELATIONS),
        REPORT,
        &["repeated frontmatter keys"],
    );
}

#[trace("FR-004-AC-28")]
#[test]
fn validate_fails_on_a_repeated_key() {
    let dir = case_corpus();
    repeat_key(dir.path(), "spec/tests.md");
    for args in [
        &["validate", "--scope", ".", "spec/tests.md", "--module", "m"][..],
        &["validate", "--okf", "--scope", ".", "--module", "m"],
    ] {
        assert_fails_naming(&run(dir.path(), args), INVALID, &["note"]);
    }
}

// A document with a glossary that the scan for project terms cannot read is
// named, although it is not one of the validated documents.
#[trace("FR-004-AC-28")]
#[test]
fn validate_strict_names_what_the_glossary_scan_cannot_read() {
    let dir = case_corpus();
    let args = [
        "validate",
        "--scope",
        ".",
        "spec/tests.md",
        "--module",
        "m",
        "--strict",
    ];
    assert_passes(&run(dir.path(), &args));
    write(
        dir.path(),
        "notes/terms.md",
        "---\nid: [\n---\n\n## Terms\n",
    );
    assert_fails_naming(&run(dir.path(), &args), INVALID, &["terms.md"]);
    let lenient = &args[..args.len() - 1];
    assert_passes_naming(&run(dir.path(), lenient), "terms.md");
    fs::set_permissions(
        dir.path().join("notes/terms.md"),
        fs::Permissions::from_mode(0o000),
    )
    .expect("chmod");
    assert_fails_naming(&run(dir.path(), &args), REFUSED, &["terms.md"]);
}

// `assurance` has no record for an unread source file, so it refuses.
#[trace("FR-020-AC-10")]
#[test]
fn assurance_refuses_a_source_file_that_was_not_read() {
    let dir = case_corpus();
    fs::write(dir.path().join("src/latin.rs"), b"// caf\xe9\n").expect("write");
    write(
        dir.path(),
        "m/manifest.yaml",
        &format!("{MATRIX_MODULE}version: 1.0.0\n"),
    );
    let output = run(
        dir.path(),
        &[
            "assurance",
            "--scope",
            ".",
            "--module",
            "m",
            "--expect-module",
            "m@1.0.0",
        ],
    );
    assert_fails_naming(&output, INVALID, &["latin.rs"]);
    assert!(output.stdout.is_empty(), "{}", text(&output));
}

// The same for a mapping below the top level.
#[trace("FR-004-AC-28", "FR-026-AC-18")]
#[test]
fn a_repeated_nested_key_is_shown_by_validate_and_matrix() {
    let dir = rule_corpus();
    let path = dir.path().join("spec/R-001.md");
    let text_of_rule = fs::read_to_string(&path).expect("read");
    let repeated = text_of_rule.replacen("---\n", "---\nmeta:\n  note: a\n  note: b\n", 1);
    fs::write(&path, repeated).expect("write");
    let named = "the key 'meta.note' is given twice in one mapping, on line 3 and again on line 4";
    assert_passes_naming(&run(dir.path(), MATRIX_REPORT), named);
    assert_fails_naming(&run(dir.path(), MATRIX), REPORT, &[named]);
    assert_fails_naming(
        &run(
            dir.path(),
            &[
                "validate",
                "--scope",
                ".",
                "spec/R-001.md",
                "--module",
                "module",
            ],
        ),
        INVALID,
        &["meta.note"],
    );
}

#[trace("FR-004-AC-31")]
#[test]
fn number_keys_of_one_value_are_a_repeated_key() {
    let dir = case_corpus();
    let path = dir.path().join("spec/tests.md");
    let text_of_matrix = fs::read_to_string(&path).expect("read");
    let edited = text_of_matrix.replacen("---\n", "---\n1: a\n1.0: b\n", 1);
    fs::write(&path, edited).expect("write");
    assert_fails_naming(
        &run(
            dir.path(),
            &["validate", "--scope", ".", "spec/tests.md", "--module", "m"],
        ),
        INVALID,
        &["is given twice"],
    );
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &["is given twice"]);
}

#[trace("FR-004-AC-31")]
#[test]
fn a_key_that_does_not_fit_its_tag_leaves_the_document_unread() {
    let dir = case_corpus();
    let path = dir.path().join("spec/tests.md");
    let text_of_matrix = fs::read_to_string(&path).expect("read");
    let edited = text_of_matrix.replacen("---\n", "---\n!!int x: 1\n", 1);
    fs::write(&path, edited).expect("write");
    assert_fails_naming(
        &run(
            dir.path(),
            &["validate", "--scope", ".", "spec/tests.md", "--module", "m"],
        ),
        INVALID,
        &["tests.md"],
    );
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &["tests.md"]);
    let lenient = &COVERAGE[..COVERAGE.len() - 1];
    assert_passes_naming(&run(dir.path(), lenient), "tests.md");
}

// With no `id_pattern` in any module, the loaded documents say which id kinds
// count, so a page named after a standard is not a lost document.
#[trace("FR-017-AC-27")]
#[test]
fn coverage_strict_passes_a_page_named_after_a_standard() {
    let dir = case_corpus();
    write(dir.path(), "spec/ISO-9001.md", "# ISO-9001\n");
    let output = run(dir.path(), COVERAGE);
    assert_passes(&output);
    assert!(!text(&output).contains("ISO-9001"), "{}", text(&output));
    write(dir.path(), "spec/TM-002.md", "# TM-002\n");
    assert_fails_naming(&run(dir.path(), COVERAGE), REPORT, &["TM-002.md"]);
}

// Loaded documents with no numbered id, and no `id_pattern`: the corpus uses no
// id kind, and a page named after a standard is still not a lost document.
#[trace("FR-017-AC-27")]
#[test]
fn coverage_strict_passes_a_standard_page_where_no_document_is_numbered() {
    let dir = case_corpus();
    write(dir.path(), "spec/tests.md", &test_matrix("cases", "TC-001"));
    write(dir.path(), "spec/ISO-9001.md", "# ISO-9001\n");
    let output = run(dir.path(), COVERAGE);
    assert_passes(&output);
    assert!(!text(&output).contains("ISO-9001"), "{}", text(&output));
}
