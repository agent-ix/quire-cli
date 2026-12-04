//! `schema` ITs — the FR-009 archetype input contract (frontmatter schema
//! plus `body_extraction` asserts) over `quire_rs::input_contract_for`
//! (upstream FR-029, recast by ADR 0004). No template-variable list.
//!
//! Covers path-safety and the schema subcommand.

mod common;

use assert_cmd::prelude::*;
use ix_trace_rs::trace;
use predicates::prelude::*;

use common::{quire, validate_module};

// FR-009-AC-1: `schema FR` exits 0; JSON contains the FR
// frontmatter schema and the `body_extraction` asserts (required headings
// / columns). The validate-mod FR carries asserts (Specification section,
// Acceptance Criteria table columns).
#[trace("FR-009-AC-1")]
#[test]
fn it_060_schema_fr_emits_frontmatter_schema_and_asserts() {
    quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(
            predicate::str::contains("\"frontmatter_schema\"")
                .and(predicate::str::contains("\"sections\""))
                .and(predicate::str::contains("Specification"))
                .and(predicate::str::contains("Acceptance Criteria")),
        );
}

// FR-009-AC-2: the JSON describes per-section asserts (headings /
// columns / id-patterns) — the asserts-based contract — and carries NO
// template-variable list.
#[trace("FR-009-AC-2")]
#[test]
fn it_061_schema_describes_asserts_not_template_vars() {
    quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(
            // Asserts surface: column headers + the section kind.
            predicate::str::contains("\"columns\"")
                .and(predicate::str::contains("\"heading\""))
                .and(predicate::str::contains("table_row"))
                // No template-variable vocabulary.
                .and(predicate::str::contains("template").not())
                .and(predicate::str::contains("variable").not()),
        );
}

// FR-009-AC-3: unknown archetype → exit 1 with `UnknownArchetype`
// on stderr, empty stdout.
#[trace("FR-009-AC-3")]
#[test]
fn it_062_schema_unknown_archetype_errors() {
    quire()
        .arg("schema")
        .arg("NONEXISTENT")
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("UnknownArchetype"));
}

// FR-009-AC-4: repeated `schema FR` calls produce byte-identical
// stdout.
#[trace("FR-009-AC-4")]
#[test]
fn it_063_schema_output_is_byte_stable() {
    let a = quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("schema run a");
    let b = quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("schema run b");
    assert!(a.status.success() && b.status.success());
    assert_eq!(a.stdout, b.stdout, "schema stdout must be byte-stable");
}

// FR-009-AC-5: `schema` performs module path-safety equivalent to
// `validate` — a `..` module path is rejected.
#[trace("FR-009-AC-5")]
#[test]
fn it_058_schema_module_path_safety() {
    quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg("../nope")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("--module"));
}

// FR-009-AC-6: a module whose manifest is rejected at load (here a
// `semantic:` block with the `semantic_core` key, which the engine does not
// accept) makes `schema` name the manifest path and the cause, not a bare
// `UnknownArchetype`.
#[trace("FR-009-AC-6")]
#[test]
fn it_064_schema_reports_rejected_manifest_cause() {
    let temp = tempfile::tempdir().expect("temp dir");
    let module = temp.path().join("module");
    let schemas = module.join("schemas");
    std::fs::create_dir_all(&schemas).expect("schema dir");
    let manifest =
        std::fs::read_to_string(validate_module().join("manifest.yaml")).expect("fixture manifest");
    std::fs::write(
        module.join("manifest.yaml"),
        format!("{manifest}  semantic_core: 0.3.3\n"),
    )
    .expect("manifest with rejected semantic key");
    std::fs::copy(
        validate_module().join("schemas/fr-frontmatter.schema.json"),
        schemas.join("fr-frontmatter.schema.json"),
    )
    .expect("frontmatter schema");

    quire()
        .arg("schema")
        .arg("FR")
        .arg("--module")
        .arg(&module)
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("module load failed")
                .and(predicate::str::contains("semantic_core"))
                .and(predicate::str::contains("manifest.yaml"))
                .and(predicate::str::contains("UnknownArchetype").not()),
        );
}

// FR-009-AC-6: one archetype rejected at load (its frontmatter schema file is
// missing) while another loads: asking for the rejected one names the cause
// and the path, the loadable one still succeeds, and a name no one declared
// still reports `UnknownArchetype`.
#[trace("FR-009-AC-6")]
#[test]
fn it_065_schema_reports_one_rejected_archetype_among_loaded() {
    let temp = tempfile::tempdir().expect("temp dir");
    let module = temp.path().join("module");
    let schemas = module.join("schemas");
    std::fs::create_dir_all(&schemas).expect("schema dir");
    let manifest =
        std::fs::read_to_string(validate_module().join("manifest.yaml")).expect("fixture manifest");
    let bad = "- name: BAD\n  frontmatter_schema_ref: schemas/missing.schema.json\n";
    let manifest = manifest.replacen("artifact_types:\n", &format!("artifact_types:\n{bad}"), 1);
    assert!(manifest.contains("name: BAD"), "fixture edit applied");
    std::fs::write(module.join("manifest.yaml"), manifest).expect("manifest with BAD");
    std::fs::copy(
        validate_module().join("schemas/fr-frontmatter.schema.json"),
        schemas.join("fr-frontmatter.schema.json"),
    )
    .expect("frontmatter schema");

    quire()
        .args(["schema", "BAD", "--module"])
        .arg(&module)
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("module load failed")
                .and(predicate::str::contains("missing.schema.json"))
                .and(predicate::str::contains("UnknownArchetype").not()),
        );
    quire()
        .args(["schema", "FR", "--module"])
        .arg(&module)
        .assert()
        .success();
    quire()
        .args(["schema", "NOPE", "--module"])
        .arg(&module)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("UnknownArchetype"));
}
