//! C# mark attributes through the built binary (FR-017, upstream quire-rs
//! FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: csharp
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
    - name: csharp-trace
      language: csharp
      syntax: csharp_attribute
      pattern: 'Trace\("(FR-[0-9]+-AC-[0-9]+)"\)'
    implements:
    - name: csharp-implements
      language: csharp
      syntax: csharp_attribute
      pattern: 'Implements\("(FR-[0-9]+-AC-[0-9]+)"\)'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n";

#[trace("FR-017-AC-33")]
#[test]
fn coverage_and_trace_count_csharp_marks_and_name_an_unread_csharp_file() {
    let dir = TempDir::new().expect("tempdir");
    for (path, content) in [
        ("module/manifest.yaml", MANIFEST),
        ("scope/spec/FR-001.md", REQUIREMENT),
        (
            "scope/src/Lamp.cs",
            "namespace Lamps;\n\npublic static class Lamp\n{\n    \
             [Implements(\"FR-001-AC-1\")]\n    public static void SwitchOn() { }\n}\n",
        ),
        (
            "scope/tests/LampTests.cs",
            "namespace Lamps;\n\npublic class LampTests\n{\n    \
             [Fact, Trace(\"FR-001-AC-1\")]\n    public void SwitchesOn() { }\n\n    \
             // [Trace(\"FR-001-AC-2\")]\n    [Fact]\n    public void Idles() { }\n}\n",
        ),
        // The missing braces make the file one that is not read whole.
        (
            "scope/tests/BrokenTests.cs",
            "public class BrokenTests\n{\n    [Fact, Trace(\"FR-001-AC-2\")]\n    \
             public void SwitchesOff() {\n",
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
    assert!(err.contains("not read: tests/BrokenTests.cs: "), "{err}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    let csharp = report["binding_census"]
        .as_array()
        .expect("binding_census")
        .iter()
        .find(|record| record["language"] == "csharp")
        .unwrap_or_else(|| panic!("no csharp census record: {report}"));
    assert_eq!(csharp["bound"], 1, "{report}");

    let claims = |id: &str| -> Value {
        let out = run(&["trace", "--id", id]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{id}: {err}");
        serde_json::from_slice::<Value>(&out.stdout).expect("json")["claims"].clone()
    };
    let on = claims("FR-001-AC-1");
    for (relation, symbol) in [
        ("verifies", "Lamps.LampTests.SwitchesOn"),
        ("implements", "Lamps.Lamp.SwitchOn"),
    ] {
        let found = on[relation].as_array().expect(relation);
        assert_eq!(found.len(), 1, "{on}");
        assert_eq!(found[0]["symbol"], symbol, "{on}");
        assert_eq!(found[0]["language"], "csharp", "{on}");
    }
    let off = claims("FR-001-AC-2");
    let verifies = off["verifies"].as_array().expect("verifies");
    assert!(verifies.is_empty(), "{off}");

    let out = run(&["coverage", "--strict"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("source files that were not read"), "{err}");
}
