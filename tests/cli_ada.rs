//! Ada and SPARK source tags through the built binary (FR-017, upstream quire-rs
//! FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: ada
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  trace_tags:
    markers:
    - name: ada-comment
      language: ada
      syntax: comment
      pattern: '--\s*trace:\s*(FR-[0-9]+-AC-[0-9]+)$'
    implements:
    - name: ada-implements
      language: ada
      syntax: comment
      pattern: '--\s*implements:\s*(FR-[0-9]+-AC-[0-9]+)$'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n";

#[trace("FR-017-AC-28")]
#[test]
fn coverage_and_trace_count_ada_tags_and_name_an_unread_ada_file() {
    let dir = TempDir::new().expect("tempdir");
    for (path, content) in [
        ("module/manifest.yaml", MANIFEST),
        ("scope/spec/FR-001.md", REQUIREMENT),
        (
            "scope/src/lamps.ads",
            "package Lamps is\n\n   -- implements: FR-001-AC-1\n   procedure Switch_On;\n\nend Lamps;\n",
        ),
        (
            "scope/tests/lamp_tests.adb",
            "package body Lamp_Tests is\n\n   -- trace: FR-001-AC-1\n   \
             procedure Test_Switch_On is\n   begin\n      null;\n   end Test_Switch_On;\n\n\
             end Lamp_Tests;\n",
        ),
        // The missing `end` makes the file one that is not read whole.
        (
            "scope/tests/broken_tests.adb",
            "package body Broken_Tests is\n\n   -- trace: FR-001-AC-2\n   \
             procedure Test_Switch_Off is\n   begin\n      null;\n",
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
        command.args(["--scope", &scope, "--module", &module, "--json"]);
        command.output().expect("run")
    };

    let out = run(&["coverage"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(err.contains("not read: tests/broken_tests.adb: "), "{err}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    let ada = report["binding_census"]
        .as_array()
        .expect("binding_census")
        .iter()
        .find(|record| record["language"] == "ada")
        .unwrap_or_else(|| panic!("no ada census record: {report}"));
    assert_eq!(ada["bound"], 1, "{report}");
    assert_eq!(
        report["unread_sources"][0]["path"], "tests/broken_tests.adb",
        "{report}"
    );

    let claims = |id: &str| -> Value {
        let out = run(&["trace", "--id", id]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{id}: {err}");
        serde_json::from_slice::<Value>(&out.stdout).expect("json")["claims"].clone()
    };
    let on = claims("FR-001-AC-1");
    for (relation, symbol) in [
        ("verifies", "Lamp_Tests.Test_Switch_On"),
        ("implements", "Lamps.Switch_On"),
    ] {
        let found = on[relation].as_array().expect(relation);
        assert_eq!(found.len(), 1, "{on}");
        assert_eq!(found[0]["symbol"], symbol, "{on}");
        assert_eq!(found[0]["language"], "ada", "{on}");
    }
    let off = claims("FR-001-AC-2");
    let verifies = off["verifies"].as_array().expect("verifies");
    assert!(verifies.is_empty(), "{off}");

    let out = run(&["coverage", "--strict"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("source files that were not read"), "{err}");
}
