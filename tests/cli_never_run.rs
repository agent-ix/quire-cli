//! FR-017-AC-36/37/38: `coverage` and `matrix` agree that a test which never runs
//! proves nothing, and neither passes over criteria it did not read.
mod common;

use std::fs;
use std::process::Output;

use ix_trace_rs::trace;
use tempfile::TempDir;

const MANIFEST: &str = r#"name: m
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  document_references:
  - name: verification
    archetype: FR
    section: Acceptance Criteria
    column: Verification
    row_id_column: ID
    pattern: '\((TC-\d+)\)'
    targets: [acceptance-criterion]
  obligations:
  - name: acceptance-criterion
    target: acceptance-criterion
    statement_column: Criteria
    method_column: Verification
  trace_tags:
    markers:
    - name: rust-marker
      language: rust
      pattern: '#\[trace\("([^"]+)"\)\]'
      template: '#[trace({ids})]'
"#;

fn repository(heading: &str, attributes: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    for sub in ["m", "spec", "src"] {
        fs::create_dir_all(dir.path().join(sub)).unwrap();
    }
    fs::write(dir.path().join("m/manifest.yaml"), MANIFEST).unwrap();
    fs::write(
        dir.path().join("spec/FR-001.md"),
        format!(
            "---\nid: FR-001\ntype: FR\ntitle: A requirement\n---\n\n## {heading}\n\n\
             | ID | Criteria | Verification |\n|----|----------|--------------|\n\
             | FR-001-AC-1 | The system shall do it. | Test |\n"
        ),
    )
    .unwrap();
    fs::write(
        dir.path().join("src/lib.rs"),
        format!("#[trace(\"FR-001-AC-1\")]\n#[test]\n{attributes}fn evidence() {{}}\n"),
    )
    .unwrap();
    dir
}

fn strict(dir: &TempDir, command: &str) -> Output {
    common::quire()
        .arg(command)
        .arg("--scope")
        .arg(dir.path())
        .arg("--module")
        .arg(dir.path().join("m"))
        .arg("--strict")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[trace("FR-017-AC-36")]
#[test]
fn a_test_that_never_runs_fails_both_strict_views() {
    for attributes in ["#[ignore]\n", "#[cfg(any())]\n"] {
        let dir = repository("Acceptance Criteria", attributes);
        let coverage = strict(&dir, "coverage");
        assert_eq!(coverage.status.code(), Some(1), "{attributes}");
        assert!(text(&coverage.stdout).contains("Coverage: 0/1 rows backed"));
        let matrix = strict(&dir, "matrix");
        assert_eq!(matrix.status.code(), Some(1), "{attributes}");
        assert!(text(&matrix.stdout).contains("tagged-by-ignored-test"));
    }
}

#[trace("FR-017-AC-36", "FR-026-AC-5", "FR-026-AC-8")]
#[test]
fn a_gated_test_passes_and_is_said_to_be_gated() {
    let dir = repository("Acceptance Criteria", "#[cfg(feature = \"x\")]\n");
    let coverage = strict(&dir, "coverage");
    assert_eq!(
        coverage.status.code(),
        Some(0),
        "{}",
        text(&coverage.stderr)
    );
    assert!(text(&coverage.stdout).contains("criteria backed only by gated tests: 1"));
    let matrix = strict(&dir, "matrix");
    assert_eq!(matrix.status.code(), Some(0), "{}", text(&matrix.stderr));
    // The binder carries the marker, not only the status cell the word.
    let markdown = text(&matrix.stdout);
    assert!(
        markdown.contains("| src/lib.rs:1:1 (gated) | gated |"),
        "{markdown}"
    );
    let tsv = common::quire()
        .args(["matrix", "--format", "tsv", "--scope"])
        .arg(dir.path())
        .arg("--module")
        .arg(dir.path().join("m"))
        .output()
        .unwrap();
    let tsv = text(&tsv.stdout);
    assert!(tsv.contains("\tgated\tsrc/lib.rs:1:1 (gated)\t"), "{tsv}");
}

#[trace("FR-017-AC-37")]
#[test]
fn a_misspelled_criteria_heading_fails_both_strict_views_and_names_the_document() {
    let dir = repository("Acceptance Criterias", "");
    for command in ["coverage", "matrix"] {
        let output = strict(&dir, command);
        assert_eq!(output.status.code(), Some(1), "{command}");
        let stderr = text(&output.stderr);
        assert!(stderr.contains("spec/FR-001.md"), "{command}: {stderr}");
        assert!(
            stderr.contains("its criteria were not read"),
            "{command}: {stderr}"
        );
    }
}

#[trace("FR-017-AC-38", "FR-017-AC-27")]
#[test]
fn a_repeated_criterion_row_fails_both_strict_views_beside_a_running_test() {
    let dir = repository("Acceptance Criteria", "");
    let path = dir.path().join("spec/FR-001.md");
    let once = fs::read_to_string(&path).unwrap();
    for command in ["coverage", "matrix"] {
        let output = strict(&dir, command);
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    }
    fs::write(
        &path,
        format!("{once}| FR-001-AC-1 | The system shall do more. | Test |\n"),
    )
    .unwrap();
    for command in ["coverage", "matrix"] {
        let output = strict(&dir, command);
        assert_eq!(output.status.code(), Some(1), "{command}");
        let stderr = text(&output.stderr);
        assert!(
            stderr.contains("criterion ids given on two rows"),
            "{command}: {stderr}"
        );
    }
}
