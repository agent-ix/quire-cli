//! Data-schema members marked `x-quire-property-field-reference`, through
//! `quire validate` (FR-004, upstream quire-rs FR-069).

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use ix_trace_rs::trace;
use serde_json::json;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: field-reference
version: 0.1.0
semantic:
  contract_version: 1.0.0
  package: example/field-reference
  exports: [entity]
  targets: [json-schema, markdown]
object_types:
- name: entity
  data_schema:
    schema: schemas/Entity.json
  body_extraction:
    yield_pattern:
      match:
        id: {from: frontmatter_field, path: [id], required: true}
        properties: {from: section_body, after_heading: Properties, required: true}
        sink: {from: frontmatter_field, path: [sink], required: false}
"#;

/// A module whose `sink.row` is marked `true` and `sink.rows` is marked with
/// `rows_marker`.
fn module(dir: &TempDir, rows_marker: &str) -> PathBuf {
    let root = dir.path().join("module");
    fs::create_dir_all(root.join("schemas")).expect("mkdir");
    fs::write(root.join("manifest.yaml"), MANIFEST).expect("manifest");
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://schemas.agent-ix.org/example/field-reference/0.1.0/Entity.json",
        "type": "object",
        "properties": {
            "fields": {
                "type": "array",
                "items": {"$ref": "https://schemas.agent-ix.org/semantic-core/0.4.0/FieldDecl.json"}
            },
            "sink": {
                "type": "object",
                "properties": {
                    "row": {"type": "string", "x-quire-property-field-reference": true},
                    "rows": {"type": "string", "x-quire-property-field-reference": rows_marker}
                }
            }
        },
        "required": ["fields"]
    });
    fs::write(
        root.join("schemas/Entity.json"),
        serde_json::to_vec(&schema).expect("schema"),
    )
    .expect("write schema");
    root
}

/// Validate a record whose `sink` names `row` and `rows`, over one scalar row
/// (`occurred_at`) and one list row (`categories`).
fn validate(dir: &TempDir, rows_marker: &str, row: &str, rows: &str) -> Output {
    let document = dir.path().join("AUDIT-001.md");
    fs::write(
        &document,
        format!(
            "---\nid: AUDIT-001\ntitle: Sink\ntype: entity\nobject: entity\n\
             sink:\n  row: {row}\n  rows: {rows}\n---\n# Sink\n\n## Properties\n\n\
             | Field | Type | Multiplicity | Constraints |\n|---|---|---|---|\n\
             | occurred_at | Timestamp | 1..1 | |\n| categories | String | 0..* | |\n"
        ),
    )
    .expect("write document");
    quire()
        .arg("validate")
        .arg(&document)
        .arg("--module")
        .arg(module(dir, rows_marker))
        .args(["--diagnostics-format", "json"])
        .output()
        .expect("run")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[trace("FR-004-AC-27")]
#[test]
fn marked_members_must_name_a_suitable_properties_row() {
    let dir = TempDir::new().expect("tempdir");

    let good = validate(&dir, "list", "occurred_at", "categories");
    assert_eq!(good.status.code(), Some(0), "{}", stderr(&good));

    for (row, rows, member, value) in [
        ("missing_row", "categories", "sink.row", "missing_row"),
        ("occurred_at", "occurred_at", "sink.rows", "occurred_at"),
    ] {
        let out = validate(&dir, "list", row, rows);
        let err = stderr(&out);
        assert_eq!(out.status.code(), Some(3), "{err}");
        assert!(err.contains("semantic.record-invalid"), "{err}");
        assert!(err.contains(member), "{err}");
        assert!(err.contains(value), "{err}");
    }
}

#[trace("FR-004-AC-27")]
#[test]
fn a_mark_that_cannot_be_checked_refuses_the_module() {
    let dir = TempDir::new().expect("tempdir");
    let out = validate(&dir, "lst", "occurred_at", "categories");
    let err = stderr(&out);
    assert!(!out.status.success(), "{err}");
    assert!(err.contains("semantic.invalid-value"), "{err}");
}
