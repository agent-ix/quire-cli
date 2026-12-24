//! Java mark annotations through the built binary (FR-017, upstream quire-rs
//! FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: java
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
    - name: java-trace
      language: java
      syntax: java_annotation
      pattern: '@Trace\("(FR-[0-9]+-AC-[0-9]+)"\)'
    implements:
    - name: java-implements
      language: java
      syntax: java_annotation
      pattern: '@Implements\("(FR-[0-9]+-AC-[0-9]+)"\)'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n";

#[trace("FR-017-AC-34")]
#[test]
fn java_marks_are_counted_and_an_unread_java_file_is_named() {
    let dir = TempDir::new().expect("tempdir");
    for (path, content) in [
        ("module/manifest.yaml", MANIFEST),
        ("scope/spec/FR-001.md", REQUIREMENT),
        (
            "scope/src/Lamp.java",
            "package lamps;\n\npublic class Lamp {\n    \
             @Implements(\"FR-001-AC-1\")\n    public static void switchOn() { }\n}\n",
        ),
        (
            "scope/tests/LampTest.java",
            "package lamps;\n\nclass LampTest {\n    \
             @Test\n    @Trace(\"FR-001-AC-1\")\n    void switchesOn() { }\n\n    \
             // @Trace(\"FR-001-AC-2\")\n    @Test\n    void idles() { }\n}\n",
        ),
        // The missing braces make the file one that is not read whole.
        (
            "scope/tests/BrokenTest.java",
            "class BrokenTest {\n    @Test\n    @Trace(\"FR-001-AC-2\")\n    \
             void switchesOff() {\n",
        ),
    ] {
        let target = dir.path().join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
        fs::write(target, content).expect("write");
    }
    let scope = dir.path().join("scope").to_string_lossy().into_owned();
    let module = dir.path().join("module").to_string_lossy().into_owned();
    let run = |args: &[&str]| {
        let mut command = quire();
        command.args(args);
        command.args(["--scope", &scope, "--module", &module]);
        // `matrix` has no `--json`; its default form is the table.
        if args[0] != "matrix" {
            command.arg("--json");
        }
        command.output().expect("run")
    };
    let named = "tests/BrokenTest.java";

    let out = run(&["coverage"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(err.contains(&format!("not read: {named}: ")), "{err}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    let java = report["binding_census"]
        .as_array()
        .expect("binding_census")
        .iter()
        .find(|record| record["language"] == "java")
        .unwrap_or_else(|| panic!("no java census record: {report}"));
    assert_eq!(java["bound"], 1, "{report}");

    let claims = |id: &str| -> Value {
        let out = run(&["trace", "--id", id]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{id}: {err}");
        serde_json::from_slice::<Value>(&out.stdout).expect("json")["claims"].clone()
    };
    let on = claims("FR-001-AC-1");
    for (relation, symbol) in [
        ("verifies", "lamps.LampTest.switchesOn"),
        ("implements", "lamps.Lamp.switchOn"),
    ] {
        let found = on[relation].as_array().expect(relation);
        assert_eq!(found.len(), 1, "{on}");
        assert_eq!(found[0]["symbol"], symbol, "{on}");
        assert_eq!(found[0]["language"], "java", "{on}");
    }
    let off = claims("FR-001-AC-2");
    let verifies = off["verifies"].as_array().expect("verifies");
    assert!(verifies.is_empty(), "{off}");

    for command in ["matrix", "symbols"] {
        let out = run(&[command]);
        let text = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{command}: {err}");
        let row = text
            .lines()
            .find(|line| line.contains("FR-001-AC-1") || line.contains("switchesOn"))
            .unwrap_or_else(|| panic!("{command}: {text}"));
        assert!(row.contains("LampTest"), "{command}: {text}");
        assert!(err.contains(named), "{command}: {err}");
    }

    let out = run(&["coverage", "--strict"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("source files that were not read"), "{err}");
}
