//! Happy-path extract ITs.
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol (agent-ix/quire-cli#43).

mod common;

use assert_cmd::prelude::*;
use ix_trace_rs::trace;
use predicates::prelude::*;

use common::{extract_module, extract_sample_doc, quire};

// FR-003-AC-1, US-004-AC-1: `extract` emits the {extraction, edges}
// envelope.
#[trace("FR-003-AC-1")]
#[test]
fn it_004_extract_emits_envelope() {
    let out = quire()
        .arg("extract")
        .arg(extract_sample_doc())
        .arg("--module")
        .arg(extract_module())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let body = String::from_utf8(out.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).expect("valid JSON");
    assert!(v.get("extraction").is_some(), "missing extraction key");
    assert!(v.get("edges").is_some(), "missing edges key");
    assert!(v["edges"].is_array());

    // The fixture declares a real `implements` relationship, so asserting
    // only "edges is an array" passes on an empty harvest — and the
    // determinism test compares two empty arrays quite happily
    // (agent-ix/quire-cli#31). Assert what was harvested.
    let edges = v["edges"].as_array().unwrap();
    assert!(
        edges
            .iter()
            .any(|e| e["target"] == "StR-001" && e["type"] == "implements"),
        "the declared frontmatter relationship must be harvested: {edges:?}"
    );
}

// FR-008-AC-2, FR-008-AC-5: the `extract` payload deserializes into the
// declared envelope — `extraction` an object, `edges` an array whose every
// element carries string `target` and `type` — and carries no BARE version
// string. `.get("edges").is_some()` passes on an array of nulls, and
// nothing else asserts the no-version rule at all.
//
// CR-104 (#68) narrowed AC-5. What it was protecting is unchanged: a payload
// must not carry a loose `version` naming which shape it conforms to, because
// that lets a payload assert its own conformance and puts the contract in two
// places. Provenance under a named `engine` object is a different claim — which
// BUILD produced these numbers — and its absence was the measured defect. The
// assertion below is correspondingly narrowed rather than deleted: the ban on
// the bare form is exactly what still holds.
#[trace("FR-008-AC-2", "FR-008-AC-5")]
#[test]
fn it_100_extract_payload_matches_the_declared_envelope_and_omits_version() {
    let out = quire()
        .arg("extract")
        .arg(extract_sample_doc())
        .arg("--module")
        .arg(extract_module())
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8(out.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(body.trim()).expect("valid JSON");

    assert!(
        v["extraction"].is_object(),
        "extraction is not an object: {v}"
    );
    let edges = v["edges"].as_array().expect("edges is an array");
    assert!(!edges.is_empty(), "the fixture declares an edge to harvest");
    for e in edges {
        assert!(e["target"].is_string(), "edge target is not a string: {e}");
        assert!(e["type"].is_string(), "edge type is not a string: {e}");
    }

    // FR-008-AC-5 as narrowed by CR-104: no BARE version key at any level.
    // A `"version"` sitting loose in the payload is the shape that lets a
    // payload claim its own contract revision; that stays banned.
    assert!(
        !body.contains("\"version\"") && !body.contains("\"schema_version\""),
        "the payload carries a bare version key: {body}"
    );

    // FR-008-AC-6 (#68): provenance IS carried, under its own name, naming both
    // versions distinctly. Asserted here rather than only in a unit test
    // because the defect was always about what a *saved payload* carries — a
    // reader picking this file up months later must be able to see which build
    // wrote it.
    let engine = &v["engine"];
    assert_eq!(
        engine["cli"].as_str(),
        Some(env!("CARGO_PKG_VERSION")),
        "the CLI version must be reported under `engine.cli`: {v}",
    );
    let engine_version = engine["engine"].as_str().expect("engine version");
    assert!(
        !engine_version.is_empty() && engine_version != "unknown",
        "the engine version must resolve: {v}",
    );
    assert!(
        engine["capabilities"]
            .as_array()
            .expect("capabilities array")
            .iter()
            .any(|t| t == "binding_census"),
        "the capability token the ticket is about must be present: {v}",
    );
    assert!(
        engine["capabilities"]
            .as_array()
            .expect("capabilities array")
            .iter()
            .any(|t| t == "binding_census.tagged"),
        "the tagged-versus-read census capability must be present: {v}",
    );
    assert!(
        engine["capabilities"]
            .as_array()
            .expect("capabilities array")
            .iter()
            .any(|t| t == "minted_targets"),
        "the minted-target row capability must be present: {v}",
    );
    assert!(
        engine["capabilities"]
            .as_array()
            .expect("capabilities array")
            .iter()
            .any(|t| t == "reference_only_targets"),
        "the reference-only target capability must be present: {v}",
    );
    assert!(
        engine["capabilities"]
            .as_array()
            .expect("capabilities array")
            .iter()
            .any(|t| t == "unmatched_tags"),
        "the unmatched authored-tag capability must be present: {v}",
    );
}

// FR-003-AC-4: an `extract` rerun produces byte-identical stdout.
#[trace("FR-003-AC-4")]
#[test]
fn it_020_extract_is_deterministic() {
    let one = quire()
        .arg("extract")
        .arg(extract_sample_doc())
        .arg("--module")
        .arg(extract_module())
        .output()
        .unwrap();
    let two = quire()
        .arg("extract")
        .arg(extract_sample_doc())
        .arg("--module")
        .arg(extract_module())
        .output()
        .unwrap();
    assert!(one.status.success());
    assert!(two.status.success());
    assert_eq!(one.stdout, two.stdout, "extract output not deterministic");
}

// US-004-AC-2: edges are deduped by (source, type, target). The same
// relationship declared twice in frontmatter, and the same `ix://` target
// linked twice in the body, each collapse to ONE edge — asserted by counting
// occurrences, not by "an edge exists", which a duplicating harvest also
// satisfies.
#[trace("FR-003-AC-6")]
#[test]
fn it_015_edges_are_deduped_by_source_type_target() {
    let doc = std::env::temp_dir().join(format!("quire-cli-it-015-{}.md", std::process::id()));
    std::fs::write(
        &doc,
        "---\nid: EX-015\ntype: ExtractSample\nrelationships:\n  \
         - target: \"ix://agent-ix/quire-cli/spec/stakeholder/StR-001\"\n    type: implements\n  \
         - target: \"ix://agent-ix/quire-cli/spec/stakeholder/StR-001\"\n    type: implements\n  \
         - target: \"ix://agent-ix/quire-cli/spec/stakeholder/StR-001\"\n    type: traces_to\n\
         ---\n# EX-015\n\n## Purpose\n\n\
         see ix://agent-ix/quire-cli/spec/usecase/US-004 and again \
         ix://agent-ix/quire-cli/spec/usecase/US-004\n",
    )
    .unwrap();
    let out = quire()
        .arg("extract")
        .arg(&doc)
        .arg("--module")
        .arg(extract_module())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stdout).unwrap().trim()).expect("valid JSON");
    let edges = v["edges"].as_array().expect("edges array");

    let implements = edges
        .iter()
        .filter(|e| e["target"] == "StR-001" && e["type"] == "implements")
        .count();
    assert_eq!(
        implements, 1,
        "the twice-declared frontmatter relationship must be harvested once: {edges:?}"
    );
    let traces_to = edges
        .iter()
        .filter(|e| e["target"] == "StR-001" && e["type"] == "traces_to")
        .count();
    assert_eq!(
        traces_to, 1,
        "a second edge type to the same target is its own edge: {edges:?}"
    );
    let references = edges
        .iter()
        .filter(|e| e["target"] == "US-004" && e["type"] == "references")
        .count();
    assert_eq!(
        references, 1,
        "the twice-linked body target must be harvested once: {edges:?}"
    );
}

// FR-003-AC-2, US-004-AC-3: a document whose `type` resolves to no archetype
// carrying a DSL exits 1 with a diagnostic naming it — never a crash, never a
// partial extraction on stdout.
#[trace("FR-003-AC-2")]
#[test]
fn extract_no_dsl_archetype_errors_cleanly() {
    // A module whose FR type carries no `body_extraction` and which has no
    // object_types: extract MUST exit with a stderr message — not crash.
    let module_dir = tempfile::tempdir().unwrap();
    let src = common::validate_module();
    let manifest = std::fs::read_to_string(src.join("manifest.yaml")).unwrap();
    let start = manifest.find("  body_extraction:").unwrap();
    let end = manifest.find("object_types:").unwrap();
    std::fs::create_dir_all(module_dir.path().join("schemas")).unwrap();
    std::fs::write(
        module_dir.path().join("manifest.yaml"),
        format!("{}{}", &manifest[..start], &manifest[end..]),
    )
    .unwrap();
    std::fs::copy(
        src.join("schemas/fr-frontmatter.schema.json"),
        module_dir.path().join("schemas/fr-frontmatter.schema.json"),
    )
    .unwrap();
    let doc = std::env::temp_dir().join(format!("quire-cli-extract-err-{}.md", std::process::id()));
    std::fs::write(&doc, "---\nid: FR-001\ntype: FR\n---\n# [FR-001] Hello\n").unwrap();
    quire()
        .arg("extract")
        .arg(&doc)
        .arg("--module")
        .arg(module_dir.path())
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("FR"));
}

#[trace("FR-003-AC-12")]
#[test]
fn declared_reference_field_lists_the_same_edge_as_a_body_link() {
    let target = "ix://agent-ix/fixture/spec/functional/FR-001";
    let serves = format!("serves:\n- {target}\n");
    let link = format!("See [FR-001]({target}).\n");
    let dir = tempfile::tempdir().unwrap();
    let edges = |module: std::path::PathBuf, type_name: &str, field: &str, body: &str| {
        let doc = dir.path().join("record.md");
        let text = format!("---\nid: SR-001\ntype: {type_name}\n{field}---\n# SR-001\n\n{body}");
        std::fs::write(&doc, text).unwrap();
        let out = quire()
            .arg("extract")
            .arg(&doc)
            .arg("--module")
            .arg(module)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let value: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
        value["edges"].clone()
    };
    let declaring = || common::fixture_root().join("serves-mod");
    let expected = serde_json::json!([{"target": "FR-001", "type": "references"}]);

    assert_eq!(edges(declaring(), "ServesRecord", &serves, ""), expected);
    assert_eq!(edges(declaring(), "ServesRecord", "", &link), expected);
    assert_eq!(edges(declaring(), "ServesRecord", &serves, &link), expected);
    // `ExtractSample` declares no reference field.
    assert_eq!(
        edges(
            extract_module(),
            "ExtractSample",
            &serves,
            "## Purpose\n\nControl.\n"
        ),
        serde_json::json!([])
    );
}
