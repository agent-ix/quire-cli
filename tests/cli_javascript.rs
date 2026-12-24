//! JavaScript source tags through the built binary (FR-017, upstream quire-rs
//! FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: javascript
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  obligations:
  - name: acceptance-criterion
    target: acceptance-criterion
    statement_column: Criteria
    method_column: Verification
  trace_tags:
    markers:
    - name: ts-trace-helper
      language: typescript
      pattern: '\btrace\(([^)]*)\)'
      template: 'trace({ids})'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n";

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = quire().args(args).output().expect("run");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn json(args: &[&str]) -> Value {
    let (code, stdout, stderr) = run(args);
    assert_eq!(code, Some(0), "{args:?}: {stderr}");
    serde_json::from_str(&stdout).expect("json")
}

#[trace("FR-017-AC-32")]
#[test]
fn trace_and_matrix_report_a_tag_in_an_mjs_file() {
    let dir = TempDir::new().expect("tempdir");
    let minified = format!(
        "it('off', () => {{ trace('FR-001-AC-2'); }}); // {}\n",
        "x".repeat(50_001)
    );
    for (path, content) in [
        ("module/manifest.yaml", MANIFEST),
        ("scope/spec/FR-001.md", REQUIREMENT),
        (
            "scope/tests/lamp.test.mjs",
            "it('turns on', () => {\n  trace('FR-001-AC-1');\n});\n",
        ),
        ("scope/tests/bundle.js", minified.as_str()),
    ] {
        let target = dir.path().join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
        fs::write(target, content).expect("write");
    }
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let (scope, module) = (path("scope"), path("module"));
    let base = ["--scope", &scope, "--module", &module];

    let found = json(&[&["trace"], &base[..], &["--id", "FR-001-AC-1", "--json"]].concat());
    let verifies = found["claims"]["verifies"].as_array().expect("verifies");
    assert_eq!(verifies.len(), 1, "{found}");
    assert_eq!(verifies[0]["language"], "typescript", "{found}");
    assert_eq!(verifies[0]["path"], "tests/lamp.test.mjs", "{found}");

    let (code, matrix, stderr) = run(&[&["matrix"], &base[..]].concat());
    assert_eq!(code, Some(0), "{stderr}");
    let row = |id: &str| {
        matrix
            .lines()
            .find(|line| line.contains(id))
            .unwrap_or_else(|| panic!("no {id} row: {matrix}"))
    };
    assert!(row("FR-001-AC-1").contains("lamp.test.mjs"), "{matrix}");
    assert!(!row("FR-001-AC-2").contains("bundle.js"), "{matrix}");

    let (code, _, stderr) = run(&[&["coverage"], &base[..], &["--strict"]].concat());
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("tests/bundle.js") && stderr.contains("generated"),
        "{stderr}"
    );
    let (_, _, stderr) =
        run(&[&["coverage"], &base[..], &["--diagnostics-format", "json"]].concat());
    assert!(stderr.contains("source-kind-not-read"), "{stderr}");
}
