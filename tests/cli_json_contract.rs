//! Readers of `relations`, `matrix`, `trace`, `coverage` and `properties` JSON:
//! today's payload holds every field that released versions printed, with the
//! same JSON type.
//!
//! `fixtures/json-contract/payloads/<version>/` was printed by the released
//! program of that version over a corpus: a module, `repo/spec` and `lib.rs.txt` (as
//! `repo/src/lib.rs`), with the arguments below. `cases/` is the corpus of
//! `coverage` and `properties`: it fills their record lists. A `*-dropped.json`
//! payload was printed with `broken-relation.yaml` appended to the module's
//! manifest. Do not regenerate a saved payload from a newer program.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

const RELEASED: [&str; 2] = ["0.54.3", "0.58.0"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/json-contract")
}

fn corpus(source: &Path) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for folder in ["module", "repo/spec"] {
        fs::create_dir_all(dir.path().join(folder)).expect("mkdir");
        for entry in fs::read_dir(source.join(folder)).expect("fixture folder") {
            let entry = entry.expect("fixture entry");
            fs::copy(
                entry.path(),
                dir.path().join(folder).join(entry.file_name()),
            )
            .expect("copy fixture");
        }
    }
    fs::create_dir_all(dir.path().join("repo/src")).expect("mkdir");
    fs::copy(
        source.join("lib.rs.txt"),
        dir.path().join("repo/src/lib.rs"),
    )
    .expect("copy source");
    dir
}

/// Every `(path, type)` in `value`; the elements of an array share one path.
fn shape(value: &Value, path: &str, into: &mut BTreeSet<(String, &'static str)>) {
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(items) => {
            for item in items {
                shape(item, &format!("{path}[]"), into);
            }
            "array"
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                shape(field, &format!("{path}.{name}"), into);
            }
            "object"
        }
    };
    into.insert((path.to_owned(), kind));
}

fn shape_of(value: &Value) -> BTreeSet<(String, &'static str)> {
    let mut set = BTreeSet::new();
    shape(value, "$", &mut set);
    set
}

fn assert_keeps_every_released_field(payload: &str, args: &[&str]) {
    assert_keeps_every_field_over(&fixtures(), payload, args);
}

fn assert_keeps_every_field_over(source: &Path, payload: &str, args: &[&str]) {
    assert_payload(&corpus(source), 0, payload, args);
}

/// Over a module with a relation that is dropped at load: the report names it
/// in `errors` and the run exits 1.
fn assert_keeps_every_field_with_a_dropped_relation(payload: &str, args: &[&str]) {
    let dir = corpus(&fixtures());
    let manifest = dir.path().join("module/manifest.yaml");
    let mut text = fs::read_to_string(&manifest).expect("manifest");
    text.push_str(&fs::read_to_string(fixtures().join("broken-relation.yaml")).expect("fixture"));
    fs::write(&manifest, text).expect("write manifest");
    assert_payload(&dir, 1, payload, args);
}

fn assert_payload(dir: &TempDir, code: i32, payload: &str, args: &[&str]) {
    let output = common::quire()
        .current_dir(dir.path())
        .args(args)
        .output()
        .expect("run quire");
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let now: Value = serde_json::from_slice(&output.stdout).expect("JSON on stdout");
    let now = shape_of(&now);
    for version in RELEASED {
        let path = fixtures().join("payloads").join(version).join(payload);
        let old: Value = serde_json::from_slice(&fs::read(&path).expect("saved payload"))
            .expect("saved payload is JSON");
        let missing: Vec<_> = shape_of(&old).difference(&now).cloned().collect();
        assert!(
            missing.is_empty(),
            "{payload} of {version}: fields gone or of another type: {missing:#?}"
        );
    }
}

#[trace("NFR-006-AC-3")]
#[test]
fn relations_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "relations.json",
        &[
            "relations",
            "--scope",
            "repo",
            "--module",
            "module",
            "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn matrix_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "matrix.json",
        &[
            "matrix", "--scope", "repo", "--module", "module", "--format", "json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn trace_by_id_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "trace-id.json",
        &[
            "trace",
            "--scope",
            "repo",
            "--module",
            "module",
            "--id",
            "R-001-AC-1",
            "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn trace_by_file_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "trace-file.json",
        &[
            "trace",
            "--scope",
            "repo",
            "--module",
            "module",
            "--file",
            "src/lib.rs",
            "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn trace_by_ambiguous_symbol_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "trace-symbol.json",
        &[
            "trace", "--scope", "repo", "--module", "module", "--symbol", "holds", "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn trace_by_prefix_json_keeps_every_released_field() {
    assert_keeps_every_released_field(
        "trace-prefix.json",
        &[
            "trace", "--scope", "repo", "--module", "module", "--id", "R-001", "--prefix", "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn relations_json_keeps_every_released_field_of_a_dropped_relation() {
    assert_keeps_every_field_with_a_dropped_relation(
        "relations-dropped.json",
        &[
            "relations",
            "--scope",
            "repo",
            "--module",
            "module",
            "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn matrix_json_keeps_every_released_field_of_a_dropped_relation() {
    assert_keeps_every_field_with_a_dropped_relation(
        "matrix-dropped.json",
        &[
            "matrix", "--scope", "repo", "--module", "module", "--format", "json",
        ],
    );
}

/// A shape says nothing about the members of a list that is empty in the saved
/// payloads, so each of these is filled by both releases.
#[trace("NFR-006-AC-3")]
#[test]
fn the_saved_payloads_fill_their_record_lists() {
    for (payload, list) in [
        ("relations.json", "$.relations[].rows[].dangling[]"),
        ("relations.json", "$.relations[].rows[].kind_mismatch[]"),
        ("relations-dropped.json", "$.errors[]"),
        ("matrix-dropped.json", "$.coverage_matrix.errors[]"),
        ("trace-file.json", "$.citations[]"),
        ("trace-symbol.json", "$.ambiguous_matches[]"),
        ("trace-prefix.json", "$.query.matched_ids[]"),
    ] {
        for version in RELEASED {
            let path = fixtures().join("payloads").join(version).join(payload);
            let old: Value = serde_json::from_slice(&fs::read(&path).expect("saved payload"))
                .expect("saved payload is JSON");
            assert!(
                shape_of(&old).iter().any(|(found, _)| found == list),
                "{payload} of {version} has no member of {list}"
            );
        }
    }
}

#[trace("NFR-006-AC-3")]
#[test]
fn coverage_json_keeps_every_released_field() {
    assert_keeps_every_field_over(
        &fixtures().join("cases"),
        "coverage.json",
        &[
            "coverage", "--scope", "repo", "--module", "module", "--json",
        ],
    );
}

#[trace("NFR-006-AC-3")]
#[test]
fn properties_json_keeps_every_released_field() {
    assert_keeps_every_field_over(
        &fixtures().join("cases"),
        "properties.json",
        &[
            "properties",
            "--scope",
            "repo",
            "spec/*.md",
            "--module",
            "module",
            "--json",
        ],
    );
}
