//! `quire trace` ITs — structural forward/inverse lookup over the trace-search
//! index (PLAT-879, upstream quire-rs FR-077/PLAT-844,
//! `agent-ix/quire-rs#477`).
//!
//! Claims and citations must never merge into one list distinguished by a
//! flag — that split, and cross-language honesty derived per-record from the
//! engine rather than a hardcoded table, are the two properties these tests
//! weight most heavily.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::trace;
use serde_json::{json, Value};
use tempfile::TempDir;

use common::quire;

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Run {
    let out = quire().args(args).output().expect("run");
    Run {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// A module declaring a Rust `verifies` marker AND an `implements` marker
/// (trace_tags.implements is a separate declared list, FR-062) — trace needs
/// both channels to exercise the claims/citations split for real.
fn module(dir: &TempDir) -> String {
    let m = dir.path().join("m");
    fs::create_dir_all(&m).expect("mkdir");
    fs::write(
        m.join("manifest.yaml"),
        r#"name: m
manifest_version: 1.0.0
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets: []
  trace_tags:
    markers:
    - name: rust-trace-attribute
      language: rust
      pattern: '#\[trace\(((?:\s*"[^"]*"\s*,?)+)\)\]'
      template: '#[trace({ids})]'
    implements:
    - name: rust-implements-line
      language: rust
      pattern: '(?m)^\s*//\s*Implements:\s*(.+)$'
"#,
    )
    .expect("write manifest");
    m.to_string_lossy().into_owned()
}

/// A module declaring no `traceability:` model at all, for the
/// `ModelUndeclared`-shaped failure path.
fn module_without_traceability(dir: &TempDir) -> String {
    let m = dir.path().join("no-model");
    fs::create_dir_all(&m).expect("mkdir");
    fs::write(
        m.join("manifest.yaml"),
        "name: no-model\nmanifest_version: 1.0.0\nversion: 0.0.1\nartifact_types:\n- name: FR\n",
    )
    .expect("write manifest");
    m.to_string_lossy().into_owned()
}

/// One file carrying, of the same id `FR-900`: a `verifies` claim (a tagged
/// test), an `implements` claim (a marked production function), and a plain
/// citation (a comment on a third function matching neither declared form) —
/// the exact shape FR-077-AC-1 exists to keep structurally separate. Also
/// carries a small `FR-047`/`FR-047-AC-1`/`FR-0470` family for the
/// `--prefix` separator-boundary property, and a Python file with a plain
/// citation (no declared Python form at all) for cross-language honesty.
fn tree(dir: &TempDir) -> String {
    let src = dir.path().join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(
        src.join("lib.rs"),
        "#[trace(\"FR-900\")]\n#[test]\nfn tc001_verifies() {\n    assert!(true);\n}\n\n\
         // Implements: FR-900\n\
         fn implementing_fn() {}\n\n\
         fn citing_helper() {\n    // See FR-900 for background, not a tag.\n}\n\n\
         #[trace(\"FR-047\")]\n#[test]\nfn tc002_parent() {\n    assert!(true);\n}\n\n\
         #[trace(\"FR-047-AC-1\")]\n#[test]\nfn tc003_child() {\n    assert!(true);\n}\n\n\
         #[trace(\"FR-0470\")]\n#[test]\nfn tc004_decoy() {\n    assert!(true);\n}\n",
    )
    .expect("write lib.rs");

    let tests_dir = dir.path().join("tests");
    fs::create_dir_all(&tests_dir).expect("mkdir tests");
    fs::write(
        tests_dir.join("test_thing.py"),
        "class TestThing:\n    def test_thing(self):\n        \
         # See FR-901 for background, not a tag.\n        assert True\n",
    )
    .expect("write test_thing.py");

    dir.path().to_string_lossy().into_owned()
}

/// Two files, each tagging a nested, identically-bare-named `helper` symbol
/// with a DIFFERENT id — the ambiguity fixture FR-077-AC-4 exists for.
fn ambiguous_tree(dir: &TempDir) -> String {
    let src = dir.path().join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(
        src.join("a.rs"),
        "mod tests {\n    fn outer() {\n        #[trace(\"FR-910\")]\n        #[test]\n        \
         fn helper() {\n            assert!(true);\n        }\n    }\n}\n",
    )
    .expect("write a.rs");
    fs::write(
        src.join("b.rs"),
        "mod tests {\n    fn outer() {\n        #[trace(\"FR-911\")]\n        #[test]\n        \
         fn helper() {\n            assert!(true);\n        }\n    }\n}\n",
    )
    .expect("write b.rs");
    dir.path().to_string_lossy().into_owned()
}

/// Two symbols tagging the SAME requirement under two DIFFERENT raw
/// spellings — `FR-950` and `FR_950`, which the engine's own
/// `normalized_trace_id` fold treats as identical (strips all punctuation,
/// uppercases) — for the H1 (case/separator folding) and H2 (double-count)
/// regression fixtures.
fn prefix_fold_tree(dir: &TempDir) -> String {
    let src = dir.path().join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(
        src.join("fold.rs"),
        "#[trace(\"FR-950\")]\n#[test]\nfn tc_dash_spelling() {\n    assert!(true);\n}\n\n\
         #[trace(\"FR_950\")]\n#[test]\nfn tc_underscore_spelling() {\n    assert!(true);\n}\n",
    )
    .expect("write fold.rs");
    dir.path().to_string_lossy().into_owned()
}

#[trace("ix://agent-ix/quire-rs/FR-051-AC-116")]
#[test]
fn native_rust_verifies_marker_uses_scope_module_discovery() {
    let dir = TempDir::new().expect("tempdir");
    let local_module = dir.path().join(".ix/modules/native-rust-trace");
    fs::create_dir_all(&local_module).expect("mkdir module");
    fs::write(
        local_module.join("manifest.yaml"),
        r#"name: native-rust-trace
manifest_version: 1.0.0
version: 1.0.0
traceability:
  trace_tags:
    markers:
    - name: native-rust-doc-trace
      language: rust
      syntax: rust_attribute
      pattern: '#\[\s*doc\s*=\s*"Trace:\s*([A-Z0-9, -]+)"\s*\]'
"#,
    )
    .expect("write manifest");
    fs::write(
        dir.path().join("lib.rs"),
        r#"
#[test]
#[doc = "Trace: FR-901-AC-1"]
fn attached_test() {}

#[doc = "Trace: FR-901-AC-1"]
fn helper() {}
"#,
    )
    .expect("write source");
    let scope = dir.path().to_str().expect("UTF-8 scope");
    let out = run(&["trace", "--scope", scope, "--id", "FR-901-AC-1", "--json"]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: Value = serde_json::from_str(&out.stdout).expect("json");
    let verifies = payload["claims"]["verifies"].as_array().expect("verifies");
    assert_eq!(verifies.len(), 1, "{payload}");
    assert_eq!(verifies[0]["symbol"], "attached_test", "{payload}");
    assert_eq!(verifies[0]["form"], "native-rust-doc-trace", "{payload}");
}

#[test]
fn claims_and_citations_are_structurally_separate_json_subtrees() {
    // Upstream trace-search criterion 1, the whole reason this tool exists. `.claims` and
    // `.citations` must be separate keys, and the same trace id's claim and
    // citation records must never collapse into one homogeneous list.
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-900", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    assert_eq!(payload["resolved"], true, "{payload}");

    let verifies = payload["claims"]["verifies"].as_array().expect("verifies");
    assert_eq!(verifies.len(), 1, "{payload}");
    assert_eq!(verifies[0]["symbol"], "tc001_verifies", "{payload}");
    // Rust is structural (PLAT-843) — derived from the engine's own
    // `language_confidence`, never a literal here.
    assert_eq!(verifies[0]["language"], "rust", "{payload}");
    assert_eq!(verifies[0]["confidence"], "structural", "{payload}");

    let implements = payload["claims"]["implements"]
        .as_array()
        .expect("implements");
    assert_eq!(implements.len(), 1, "{payload}");
    assert_eq!(implements[0]["symbol"], "implementing_fn", "{payload}");

    let citations = payload["citations"].as_array().expect("citations");
    assert!(
        citations
            .iter()
            .any(|c| c["symbol"] == "citing_helper" && c["trace_id"] == "FR-900"),
        "{payload}"
    );
    // The structural guarantee itself: the citation's symbol must never also
    // appear as a claim, and vice versa.
    assert!(
        !verifies.iter().any(|v| v["symbol"] == "citing_helper"),
        "a citation must never appear among claims: {payload}"
    );
    assert!(
        !citations
            .iter()
            .any(|c| c["symbol"] == "tc001_verifies" || c["symbol"] == "implementing_fn"),
        "a bound claim must never appear among citations: {payload}"
    );
}

#[test]
fn human_output_headers_the_citations_section_as_not_evidence() {
    // The literal heading the ticket requires, word for word.
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&["trace", "--scope", &scope, "--module", &m, "--id", "FR-900"]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    // The ONE required line, whole and contiguous (review finding #9: two
    // independent `contains` checks would still pass if the count and the
    // trailer text ended up on two separate lines, which is not the
    // requirement — "Citations (N) — NOT verification evidence" must be one
    // line). FR-900 in this fixture has exactly one citation (citing_helper).
    assert!(
        out.stdout
            .contains("Citations (1) — NOT verification evidence"),
        "stdout: {}",
        out.stdout
    );
    assert!(out.stdout.contains("Claims ("), "stdout: {}", out.stdout);
}

#[test]
fn zero_match_query_is_a_full_shape_not_a_tool_error() {
    // A valid query that finds nothing is not a tool error: exit 0, and
    // `resolved: false` rather than an empty `{}`.
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--id",
        "FR-999-NOWHERE",
        "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    assert_eq!(payload["resolved"], false, "{payload}");
    assert!(payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .is_empty());
    assert!(payload["claims"]["implements"]
        .as_array()
        .expect("implements")
        .is_empty());
    assert!(payload["citations"]
        .as_array()
        .expect("citations")
        .is_empty());
}

#[test]
fn prefix_matches_on_a_separator_boundary_not_a_digit_run() {
    // FR-077-AC-6 one level up: --prefix must union FR-047 and FR-047-AC-1
    // but never FR-0470.
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-047", "--prefix", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    let ids: Vec<String> = payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .iter()
        .map(|v| v["trace_id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids.contains(&"FR-047".to_string()), "{payload}");
    assert!(ids.contains(&"FR-047-AC-1".to_string()), "{payload}");
    assert!(
        !ids.contains(&"FR-0470".to_string()),
        "FR-047 must not match FR-0470: {payload}"
    );

    // Without --prefix, an exact --id FR-047 must NOT pull in FR-047-AC-1.
    let exact = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-047", "--json",
    ]);
    let exact_payload: serde_json::Value = serde_json::from_str(&exact.stdout).expect("json");
    let exact_ids: Vec<String> = exact_payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .iter()
        .map(|v| v["trace_id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(exact_ids, vec!["FR-047".to_string()], "{exact_payload}");
}

// Review finding H1, end to end: `--prefix` must fold case and separator
// choice the same way the engine's own exact `--id` match does — reproduced
// broken (empty result) against the pre-fix `prefix_matches` before the
// `id_segments` rewrite.
#[test]
fn prefix_folds_case_and_separator_like_an_exact_id_query_does() {
    let dir = TempDir::new().expect("tempdir");
    let scope = prefix_fold_tree(&dir);
    let m = module(&dir);

    // Lowercase, hyphenated query must still find the hyphenated tag.
    let lower = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "fr-950", "--prefix", "--json",
    ]);
    assert_eq!(lower.code, Some(0), "stderr: {}", lower.stderr);
    let lower_payload: serde_json::Value = serde_json::from_str(&lower.stdout).expect("json");
    assert_eq!(lower_payload["resolved"], true, "{lower_payload}");
    let lower_symbols: Vec<String> = lower_payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .iter()
        .map(|v| v["symbol"].as_str().unwrap().to_string())
        .collect();
    assert!(
        lower_symbols.contains(&"tc_dash_spelling".to_string()),
        "{lower_payload}"
    );

    // Underscore query must still find the hyphenated tag (the engine folds
    // `-`/`_` as equivalent separators).
    let underscore = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR_950", "--prefix", "--json",
    ]);
    let underscore_payload: serde_json::Value =
        serde_json::from_str(&underscore.stdout).expect("json");
    let underscore_symbols: Vec<String> = underscore_payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .iter()
        .map(|v| v["symbol"].as_str().unwrap().to_string())
        .collect();
    assert!(
        underscore_symbols.contains(&"tc_dash_spelling".to_string()),
        "{underscore_payload}"
    );

    // A trailing separator on the query changes nothing.
    let trailing = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-950-", "--prefix", "--json",
    ]);
    let trailing_payload: serde_json::Value = serde_json::from_str(&trailing.stdout).expect("json");
    assert_eq!(
        trailing_payload["claims"]["verifies"]
            .as_array()
            .expect("verifies")
            .len(),
        2,
        "{trailing_payload}"
    );
}

// Review finding H2, end to end: two raw spellings of the same requirement
// (`FR-950`, `FR_950`) that fold to the same normalized id must be searched
// once between them, not once each — reproduced broken (4 rows instead of 2)
// before the normalized-dedup fix in `search_by_prefix`.
#[test]
fn prefix_does_not_double_count_ids_that_normalize_the_same() {
    let dir = TempDir::new().expect("tempdir");
    let scope = prefix_fold_tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-950", "--prefix", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    let verifies = payload["claims"]["verifies"].as_array().expect("verifies");
    // Exactly one row per symbol — never two, which is what searching once
    // per raw spelling (rather than once per normalized-equivalence class)
    // used to produce.
    assert_eq!(verifies.len(), 2, "{payload}");
    let mut symbols: Vec<&str> = verifies
        .iter()
        .map(|v| v["symbol"].as_str().unwrap())
        .collect();
    symbols.sort();
    assert_eq!(symbols, vec!["tc_dash_spelling", "tc_underscore_spelling"]);

    // `matched_ids` reports BOTH distinct raw spellings — transparency is
    // preserved even though the search itself deduplicated.
    let matched_ids = payload["query"]["matched_ids"]
        .as_array()
        .expect("matched_ids");
    let mut matched: Vec<&str> = matched_ids.iter().map(|v| v.as_str().unwrap()).collect();
    matched.sort();
    assert_eq!(matched, vec!["FR-950", "FR_950"]);

    // The human form surfaces `matched_ids` too (review finding #12).
    let human = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-950", "--prefix",
    ]);
    assert!(
        human.stdout.contains("matched ids (2)"),
        "stdout: {}",
        human.stdout
    );
}

// PLAT-898: `--prefix` no longer carries its own copy of the engine's trace-id
// fold; it calls quire-rs's exported `trace_id_segments`, the single
// implementation `normalized_trace_id` is built from. This test still pins the
// observable agreement: exact `--id` (the engine's concatenated fold) and
// `--prefix` (its segment fold) must resolve every separator/case spelling of
// `FR-047` to the same family, and the `FR-0470` decoy must stay out of both.
#[test]
fn prefix_fold_tracks_the_engines_own_normalization_across_spellings() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);

    let spellings = ["FR-047", "fr-047", "FR_047", "fr_047", "FR_047-"];

    for spelling in spellings {
        // The ENGINE's fold: an exact `--id` for every spelling must resolve
        // to FR-047 alone — never pulling in FR-047-AC-1 (a real sibling)
        // or FR-0470 (the decoy).
        let exact = run(&[
            "trace", "--scope", &scope, "--module", &m, "--id", spelling, "--json",
        ]);
        assert_eq!(
            exact.code,
            Some(0),
            "spelling {spelling:?} stderr: {}",
            exact.stderr
        );
        let exact_payload: serde_json::Value = serde_json::from_str(&exact.stdout).expect("json");
        let exact_ids: Vec<String> = exact_payload["claims"]["verifies"]
            .as_array()
            .expect("verifies")
            .iter()
            .map(|v| v["trace_id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            exact_ids,
            vec!["FR-047".to_string()],
            "engine's exact-match fold disagrees for spelling {spelling:?}: {exact_payload}"
        );

        // THIS CRATE's fold: `--prefix` for every spelling must resolve to
        // the whole FR-047 family (FR-047, FR-047-AC-1) and still exclude
        // the FR-0470 decoy.
        let prefixed = run(&[
            "trace", "--scope", &scope, "--module", &m, "--id", spelling, "--prefix", "--json",
        ]);
        assert_eq!(
            prefixed.code,
            Some(0),
            "spelling {spelling:?} stderr: {}",
            prefixed.stderr
        );
        let prefixed_payload: serde_json::Value =
            serde_json::from_str(&prefixed.stdout).expect("json");
        let mut prefixed_ids: Vec<String> = prefixed_payload["claims"]["verifies"]
            .as_array()
            .expect("verifies")
            .iter()
            .map(|v| v["trace_id"].as_str().unwrap().to_string())
            .collect();
        prefixed_ids.sort();
        assert_eq!(
            prefixed_ids,
            vec!["FR-047".to_string(), "FR-047-AC-1".to_string()],
            "this crate's --prefix fold disagrees for spelling {spelling:?}: {prefixed_payload}"
        );
    }
}

// PLAT-908: the one known place `--prefix` and exact `--id` disagree. The
// engine folds by concatenation, so `FR047` is `FR-047` to `--id`; `--prefix`
// compares alphanumeric-run segments (the only way to keep `FR-0470` out), so
// `FR047` is the single segment `FR047` and `FR047-AC-1` is not under the
// prefix `FR-047`. This pins that documented behaviour so a change to either
// fold shows up here, and checks `matched_ids` still covers every id the
// payload returns (it used to omit `FR047`, which the engine folded in).
#[test]
fn prefix_known_divergence_for_ids_without_a_separator() {
    let dir = TempDir::new().expect("tempdir");
    let src = dir.path().join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(
        src.join("lib.rs"),
        "#[trace(\"FR-047\")]\n#[test]\nfn tc_dash() {}\n\n\
         #[trace(\"FR047\")]\n#[test]\nfn tc_no_separator() {}\n\n\
         #[trace(\"FR047-AC-1\")]\n#[test]\nfn tc_no_separator_child() {}\n",
    )
    .expect("write lib.rs");
    let scope = dir.path().to_string_lossy().into_owned();
    let m = module(&dir);
    let ids_of = |payload: &serde_json::Value| -> Vec<String> {
        let mut v: Vec<String> = payload["claims"]["verifies"]
            .as_array()
            .expect("verifies")
            .iter()
            .map(|r| r["trace_id"].as_str().unwrap().to_string())
            .collect();
        v.sort();
        v
    };
    let run_json = |extra: &[&str]| -> serde_json::Value {
        let mut args = vec!["trace", "--scope", &scope, "--module", &m, "--json"];
        args.extend_from_slice(extra);
        let out = run(&args);
        assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
        serde_json::from_str(&out.stdout).expect("json")
    };

    // Engine fold: `FR047-AC-1` IS `FR-047-AC-1`, and FR047 IS FR-047.
    let child = run_json(&["--id", "FR-047-AC-1"]);
    assert_eq!(ids_of(&child), vec!["FR047-AC-1".to_string()], "{child}");
    let exact = run_json(&["--id", "FR-047"]);
    assert_eq!(
        ids_of(&exact),
        vec!["FR-047".to_string(), "FR047".to_string()],
        "{exact}"
    );

    // Prefix fold: the boundary-differing child is NOT in the family.
    let prefixed = run_json(&["--id", "FR-047", "--prefix"]);
    assert_eq!(
        ids_of(&prefixed),
        vec!["FR-047".to_string(), "FR047".to_string()],
        "known divergence changed: {prefixed}"
    );
    let matched: Vec<String> = prefixed["query"]["matched_ids"]
        .as_array()
        .expect("matched_ids")
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    for id in ids_of(&prefixed) {
        assert!(
            matched.contains(&id),
            "matched_ids {matched:?} omits {id} which the payload returned"
        );
    }
}

#[test]
fn ambiguous_bare_symbol_name_lists_every_candidate() {
    // Upstream trace-search criterion 4: never a silent pick.
    let dir = TempDir::new().expect("tempdir");
    let scope = ambiguous_tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace", "--scope", &scope, "--module", &m, "--symbol", "helper", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    assert_eq!(payload["resolved"], true, "{payload}");
    let mut matches: Vec<String> = payload["ambiguous_matches"]
        .as_array()
        .expect("ambiguous_matches")
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    matches.sort();
    assert_eq!(
        matches,
        vec![
            "src/a.rs#tests::outer::helper".to_string(),
            "src/b.rs#tests::outer::helper".to_string(),
        ],
        "{payload}"
    );
    assert!(payload["claims"]["verifies"]
        .as_array()
        .expect("verifies")
        .is_empty());

    // The exact ref form resolves unambiguously.
    let exact = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--symbol",
        "src/a.rs#tests::outer::helper",
        "--json",
    ]);
    let exact_payload: serde_json::Value = serde_json::from_str(&exact.stdout).expect("json");
    let verifies = exact_payload["claims"]["verifies"]
        .as_array()
        .expect("verifies");
    assert_eq!(verifies.len(), 1, "{exact_payload}");
    assert_eq!(verifies[0]["trace_id"], "FR-910", "{exact_payload}");
    assert!(exact_payload["ambiguous_matches"]
        .as_array()
        .expect("ambiguous_matches")
        .is_empty());
}

#[test]
fn file_query_returns_every_claim_and_citation_in_that_file() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--file",
        "src/lib.rs",
        "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    let verifies = payload["claims"]["verifies"].as_array().expect("verifies");
    // The four `#[trace]` tags the tree writes all live in src/lib.rs.
    assert_eq!(verifies.len(), 4, "{payload}");
}

// Review finding #7: this test's ORIGINAL name claimed to prove the absence
// of a hardcoded per-language table. It cannot — a hidden
// `match language { "rust" => "structural", _ => "line_heuristic" }` inside
// this crate would pass every assertion below identically, since Rust really
// is `structural` and Python really is `line_heuristic` either way. What
// actually establishes "derived, not hardcoded" is source inspection (no
// such match arm exists anywhere in `src/commands/trace.rs`; every
// `confidence` field is computed by calling the engine's own
// `language_confidence`/`symbol_language` — confirmed during review). This
// test's real job, honestly named, is a regression pin: if the engine's
// mapping for either language ever changes, or a hardcoded table gets
// introduced later with the WRONG values, this fails.
#[test]
fn cross_language_confidence_matches_the_engines_reported_values() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace", "--scope", &scope, "--module", &m, "--id", "FR-901", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    let citations = payload["citations"].as_array().expect("citations");
    assert_eq!(citations.len(), 1, "{payload}");
    assert_eq!(citations[0]["language"], "python", "{payload}");
    assert_eq!(citations[0]["confidence"], "line_heuristic", "{payload}");

    // And the human caveat is present because THIS result set actually
    // contains a line_heuristic record — not because "python" is
    // special-cased anywhere in this crate.
    let human = run(&["trace", "--scope", &scope, "--module", &m, "--id", "FR-901"]);
    assert!(
        human.stderr.contains("line_heuristic"),
        "stderr: {}",
        human.stderr
    );

    // The Rust-only FR-900 query, by contrast, carries no line_heuristic
    // record and must print no caveat.
    let rust_only = run(&["trace", "--scope", &scope, "--module", &m, "--id", "FR-900"]);
    assert!(
        !rust_only.stderr.contains("line_heuristic"),
        "stderr: {}",
        rust_only.stderr
    );
}

#[test]
fn exclude_path_drops_matching_citations_and_reports_the_count() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--id",
        "FR-900",
        "--exclude-path",
        "src/**",
        "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    assert!(payload["citations"]
        .as_array()
        .expect("citations")
        .is_empty());
    assert_eq!(payload["citations_excluded_by_path_filter"], 1, "{payload}");
    // Claims are NEVER touched by --exclude-path (it is scoped to citations
    // only, the exact false-positive class it exists to filter).
    assert_eq!(
        payload["claims"]["verifies"]
            .as_array()
            .expect("verifies")
            .len(),
        1,
        "{payload}"
    );
}

// Review finding #3: `resolved` must be recomputed AFTER `--exclude-path`
// filtering, not left as the engine's pre-filter verdict. FR-901 resolves to
// exactly one citation and zero claims (the Python fixture in `tree()`), so
// excluding its only path empties the result entirely — `resolved` must flip
// to `false`. Reproduced broken (stayed `true`) before the recompute fix.
#[test]
fn exclude_path_that_empties_the_result_flips_resolved_to_false() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);
    let out = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--id",
        "FR-901",
        "--exclude-path",
        "tests/**",
        "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    let payload: serde_json::Value = serde_json::from_str(&out.stdout).expect("json");
    assert_eq!(payload["citations_excluded_by_path_filter"], 1, "{payload}");
    assert!(payload["citations"]
        .as_array()
        .expect("citations")
        .is_empty());
    assert_eq!(
        payload["resolved"], false,
        "an exclude-path that empties the whole result must flip resolved: {payload}"
    );
}

#[test]
fn exactly_one_selector_is_required() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module(&dir);

    let none = run(&["trace", "--scope", &scope, "--module", &m]);
    assert_ne!(none.code, Some(0), "stdout: {}", none.stdout);
    assert!(
        none.stderr.contains("exactly one"),
        "stderr: {}",
        none.stderr
    );

    let both = run(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &m,
        "--id",
        "FR-900",
        "--file",
        "src/lib.rs",
    ]);
    assert_ne!(both.code, Some(0), "stdout: {}", both.stdout);
}

#[test]
fn missing_traceability_model_fails_with_the_coverage_shaped_error() {
    let dir = TempDir::new().expect("tempdir");
    let scope = tree(&dir);
    let m = module_without_traceability(&dir);
    let out = run(&["trace", "--scope", &scope, "--module", &m, "--id", "FR-900"]);
    assert_ne!(out.code, Some(0), "stdout: {}", out.stdout);
    assert!(out.stderr.contains("traceability"), "{}", out.stderr);
}

/// A module declaring the QSL `formalizes` marker form (quire-rs FR-094).
fn formalizes_module(dir: &TempDir) -> String {
    let m = dir.path().join("fm");
    fs::create_dir_all(&m).expect("mkdir");
    fs::write(
        m.join("manifest.yaml"),
        r#"name: fm
manifest_version: 1.0.0
version: 0.0.1
artifact_types:
- name: FR
  grammar_ref: iso-spec-core
traceability:
  trace_targets: []
  trace_tags:
    markers:
    - name: rust-trace-attribute
      language: rust
      pattern: '#\[trace\(((?:\s*"[^"]*"\s*,?)+)\)\]'
      template: '#[trace({ids})]'
    formalizes:
    - name: qsl-formalizes-comment
      language: qsl
      syntax: comment
      pattern: '^//\s*formalizes:\s*(.+)$'
      template: '// formalizes: {ids}'
"#,
    )
    .expect("write manifest");
    m.to_string_lossy().into_owned()
}

/// A trace module with the assertion shape declared by current
/// spec-artifacts-process main. `quire trace` does not evaluate table
/// assertions; loading this module exercises the engine's manifest schema.
fn module_with_table_assertions(dir: &TempDir) -> String {
    let m = dir.path().join("table-assertions");
    fs::create_dir_all(&m).expect("mkdir");
    fs::write(
        m.join("manifest.yaml"),
        r#"name: process-table-assertions-fixture
manifest_version: 1.0.0
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: role-metric
    archetype: RoleSpec
    section: Metrics
    id_column: ID
    evidence: reference-only
  table_assertions:
  - kind: unique_ids
    name: unique-role-metric-ids
    target: role-metric
"#,
    )
    .expect("write manifest");
    m.to_string_lossy().into_owned()
}

/// A spec defining FR-001, plus `rules.native` whose `P1` formalizes it and
/// whose `P2` names `FR-999`, which no document defines.
fn formalizes_tree(dir: &TempDir) -> String {
    let spec = dir.path().join("spec");
    fs::create_dir_all(&spec).expect("mkdir spec");
    fs::write(
        spec.join("FR-001.md"),
        "---\nid: FR-001\ntype: FR\n---\n\
         ## Description\n\nThe system shall process the input.\n\n\
         ## Acceptance Criteria\n\n\
         | ID | Criteria | Verification |\n|----|----------|--------------|\n\
         | FR-001-AC-1 | The system shall support pagination. | Test |\n",
    )
    .expect("write spec");
    let rules = dir.path().join("rules");
    fs::create_dir_all(&rules).expect("mkdir rules");
    fs::write(
        rules.join("rules.native"),
        "language qsl\n\n// formalizes: FR-001\npre P1 using v on M::S::op {\n}\n\n\
         // formalizes: FR-999\npre P2 using v on M::S::op {\n}\n",
    )
    .expect("write rules");
    dir.path().to_string_lossy().into_owned()
}

fn trace_json(args: &[&str]) -> serde_json::Value {
    let r = run(args);
    assert_eq!(r.code, Some(0), "stderr: {}", r.stderr);
    serde_json::from_str(&r.stdout).expect("json")
}

/// FR-045-AC-1: a forward query lists the QSL declaration under
/// `claims.formalizes` only, with `verifies` and `implements` empty.
#[trace("FR-045-AC-1", "FR-052-AC-1")]
#[test]
fn forward_query_lists_the_declaration_under_formalizes_only() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let v = trace_json(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-001", "--json",
    ]);
    let claims = &v["claims"];
    assert_eq!(
        claims["verifies"].as_array().expect("verifies").len(),
        0,
        "{v}"
    );
    assert_eq!(
        claims["implements"].as_array().expect("implements").len(),
        0,
        "{v}"
    );
    let f = claims["formalizes"].as_array().expect("formalizes");
    assert_eq!(f.len(), 1, "{v}");
    assert_eq!(f[0]["trace_id"], "FR-001");
    assert_eq!(f[0]["symbol"], "P1");
    assert_eq!(f[0]["path"], "rules/rules.native");
    assert_eq!(
        f[0]["sha256"],
        json!(sha256_of(&dir.path().join("rules/rules.native")))
    );
    assert_eq!(v["resolved"], true);
}

#[trace("FR-045-AC-11")]
#[test]
fn named_repository_resolves_formalizes_by_id_and_symbol() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let repo = format!("example/rules={scope}");
    let forward = trace_json(&[
        "trace", "--repo", &repo, "--module", &module, "--id", "FR-001", "--json",
    ]);
    let inverse = trace_json(&[
        "trace",
        "--repo",
        &repo,
        "--module",
        &module,
        "--symbol",
        "rules/rules.native#P1",
        "--json",
    ]);
    let claims = forward["claims"]["formalizes"]
        .as_array()
        .expect("formalizes claims");
    assert_eq!(claims.len(), 1, "{forward}");
    assert_eq!(claims[0]["trace_id"], "FR-001");
    assert_eq!(claims[0]["path"], "rules/rules.native");
    assert_eq!(claims[0]["symbol"], "P1");
    assert_eq!(
        inverse["claims"]["formalizes"],
        forward["claims"]["formalizes"]
    );
}

#[trace("FR-045-AC-12")]
#[test]
fn named_repository_refuses_invalid_or_conflicting_inputs() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = dir.path().to_string_lossy();
    let repo = format!("example/rules={scope}");
    let unsafe_repo = format!("example/rules={scope}/..");
    for (args, diagnostic) in [
        (vec!["--repo", &repo, "--scope", &scope], "--scope"),
        (vec!["--repo", &repo, "--repo", &repo], "--repo"),
        (vec!["--repo", "example"], "ORG/REPO"),
        (vec!["--repo", &unsafe_repo], ".."),
        (vec!["--repo", &repo, "--module", &module], "spec"),
    ] {
        let mut command = vec!["trace", "--id", "FR-001"];
        command.extend(args);
        let out = run(&command);
        assert_ne!(out.code, Some(0), "{command:?}");
        assert!(
            out.stderr.contains(diagnostic),
            "expected {diagnostic} in diagnostic for {command:?}: {}",
            out.stderr
        );
        assert!(out.stdout.is_empty(), "{}", out.stdout);
    }
}

#[trace("FR-005-AC-6")]
#[test]
fn named_repository_validates_module_paths_before_probing_spec() {
    let dir = TempDir::new().expect("tmp");
    let repo = format!("example/rules={}", dir.path().display());
    let out = run(&[
        "trace",
        "--repo",
        &repo,
        "--module",
        "../escape",
        "--id",
        "FR-001",
    ]);
    assert_eq!(out.code, Some(2), "{}", out.stderr);
    assert!(out.stderr.contains("--module"), "{}", out.stderr);
    assert!(out.stderr.contains("../escape"), "{}", out.stderr);
    assert!(out.stdout.is_empty(), "{}", out.stdout);
}

const LEAN_CRITERION_ID: &str = "ix://example/rules/FR-001-AC-1";

fn lean_formalizes_fixture(dir: &TempDir) -> (String, String, String) {
    let scope = formalizes_tree(dir);
    fs::write(
        dir.path().join("rules/Proof.lean"),
        format!(
            "namespace Demo\n@[formalizes \"{LEAN_CRITERION_ID}\"]\n\
             theorem proof : True := True.intro\n\
             -- formalizes: {LEAN_CRITERION_ID}\n\
             theorem unmarked : True := True.intro\nend Demo\n"
        ),
    )
    .expect("write Lean source");
    let module = formalizes_module(dir);
    let module_manifest = Path::new(&module).join("manifest.yaml");
    let manifest = fs::read_to_string(&module_manifest).expect("read formalizes model");
    fs::write(
        module_manifest,
        manifest.replace(
            "  trace_targets: []",
            "  trace_targets:\n  - name: acceptance-criterion\n    archetype: FR\n    section: Acceptance Criteria\n    id_column: ID\n\
             \x20 obligations:\n  - name: acceptance-criterion\n    target: acceptance-criterion\n    statement_column: Criteria\n    method_column: Verification",
        ),
    )
    .expect("write criterion declarations");
    git(dir.path(), &["init", "-q", "--object-format=sha1"]);
    git(dir.path(), &["add", "spec", "rules"]);
    git_commit(dir.path(), "Lean fixture");
    let revision = git(dir.path(), &["rev-parse", "HEAD"]);
    let artifact = dir.path().join("lean-bindings.json");
    write_lean_manifest(
        &artifact,
        &json!({
            "schema": "ix-trace-lean.bindings/v1",
            "revision": revision.trim(),
            "toolchain": {"version": "4.36.0", "commit": "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9"},
            "modules": [{
                "module": "Proof",
                "path": "rules/Proof.lean",
                "bindings": [{
                    "theorem": [{"kind": "string", "value": "Demo"}, {"kind": "string", "value": "proof"}],
                    "criterion_id": LEAN_CRITERION_ID,
                    "line": 3
                }]
            }]
        }),
    );
    (scope, module, artifact.to_string_lossy().into_owned())
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run git fixture setup");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git output")
}

fn git_commit(dir: &Path, message: &str) {
    git(
        dir,
        &[
            "-c",
            "user.name=Quire Fixture",
            "-c",
            "user.email=quire@example.test",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            message,
        ],
    );
}

fn write_lean_manifest(path: impl AsRef<Path>, value: &Value) {
    fs::write(path, serde_json::to_vec(value).expect("serialize manifest"))
        .expect("write manifest");
}

fn read_lean_manifest(path: &str) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read manifest")).expect("parse fixture manifest")
}

#[trace("FR-045-AC-13")]
#[test]
fn lean_qualified_and_bare_ids_and_inverse_theorem_return_the_same_claim() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    for (flag, selector) in [
        ("--id", LEAN_CRITERION_ID),
        ("--id", "FR-001-AC-1"),
        ("--symbol", "rules/Proof.lean#Demo.proof"),
    ] {
        let report = trace_json(&[
            "trace",
            "--repo",
            &repo,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            flag,
            selector,
            "--json",
        ]);
        let claims = report["claims"]["formalizes"]
            .as_array()
            .expect("formalizes array");
        assert_eq!(claims.len(), 1, "{report}");
        assert_eq!(claims[0]["trace_id"], LEAN_CRITERION_ID);
        assert_eq!(claims[0]["symbol"], "Demo.proof");
        assert_eq!(claims[0]["path"], "rules/Proof.lean");
        assert_eq!(claims[0]["language"], "lean");
        assert_eq!(claims[0]["confidence"], "structural");
        assert_eq!(report["claims"]["verifies"], serde_json::json!([]));
        assert_eq!(report["claims"]["implements"], serde_json::json!([]));
    }
}

#[trace("FR-045-AC-21")]
#[test]
fn lean_symbol_references_keep_hashes_in_paths_and_quoted_names() {
    let dir = TempDir::new().expect("tmp");
    let (scope, model, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    fs::create_dir(dir.path().join("src#lean")).expect("create Lean source directory");
    let mut manifest = read_lean_manifest(&artifact);
    let mut modules = Vec::new();
    let paths = ["src#lean/Proof.lean", "src#lean/Other.lean"];
    for (module, path) in ["Proof", "Other"].into_iter().zip(paths) {
        fs::write(
            dir.path().join(path),
            "namespace Demo\ntheorem «proof#hash» : True := True.intro\nend Demo\n",
        )
        .expect("write Lean module");
        let mut entry = manifest["modules"][0].clone();
        entry["module"] = json!(module);
        entry["path"] = json!(path);
        entry["bindings"][0]["theorem"][1]["value"] = json!("proof#hash");
        entry["bindings"][0]["line"] = json!(2);
        modules.push(entry);
    }
    git(dir.path(), &["add", "src#lean"]);
    git_commit(dir.path(), "Add Lean module paths containing a hash");
    manifest["revision"] = json!(git(dir.path(), &["rev-parse", "HEAD"]).trim());
    manifest["modules"] = json!(modules);
    write_lean_manifest(&artifact, &manifest);

    let base = [
        "trace",
        "--repo",
        &repo,
        "--module",
        &model,
        "--lean-traces",
        &artifact,
        "--symbol",
    ];
    let path = paths[0];
    let name = r"Demo.«proof\u{23}hash»";
    let reference = format!("{path}#{name}");
    let args: Vec<_> = base.into_iter().chain([&reference[..], "--json"]).collect();
    let report = trace_json(&args);
    assert_eq!(report["query"]["path"], path);
    assert_eq!(report["query"]["qualified_name"], name);
    let claims = report["claims"]["formalizes"].as_array().expect("claims");
    assert_eq!(claims.len(), 1, "{report}");
    assert_eq!(claims[0]["path"], path);
    assert_eq!(claims[0]["symbol"], name);

    let bare = r"«proof\u{23}hash»";
    let args: Vec<_> = base.into_iter().chain([bare, "--format", "tsv"]).collect();
    let result = run(&args);
    assert_eq!(result.code, Some(0), "{}", result.stderr);
    for path in paths {
        assert!(
            result
                .stdout
                .contains(&format!("ambiguous\t\t{path}\t\t{name}\t")),
            "{}",
            result.stdout
        );
    }
    assert_eq!(result.stdout.lines().count(), 3, "{}", result.stdout);
}

#[trace("FR-045-AC-14")]
#[test]
fn lean_qualified_claim_requires_the_right_authority_and_an_exported_binding() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    let other_repo = format!("example/other={scope}");
    for (root_flag, root, flag, selector) in [
        (
            "--repo",
            repo.as_str(),
            "--id",
            "ix://example/other/FR-001-AC-1",
        ),
        ("--repo", &other_repo, "--id", LEAN_CRITERION_ID),
        ("--scope", &scope, "--id", LEAN_CRITERION_ID),
        (
            "--repo",
            &repo,
            "--symbol",
            "rules/Proof.lean#Demo.unmarked",
        ),
    ] {
        let report = trace_json(&[
            "trace",
            root_flag,
            root,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            flag,
            selector,
            "--json",
        ]);
        assert!(report["claims"].get("formalizes").is_none(), "{report}");
    }
}

#[trace("FR-045-AC-15")]
#[test]
fn lean_prefix_matches_resolved_criteria_without_folding_authority_punctuation() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    for selector in [
        "FR-001",
        "ix://EXAMPLE/RuLeS/FR-001",
        "ix://example/rules/FR-001-AC-1",
    ] {
        let report = trace_json(&[
            "trace",
            "--repo",
            &repo,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            "--id",
            selector,
            "--prefix",
            "--json",
        ]);
        let lean: Vec<_> = report["claims"]["formalizes"]
            .as_array()
            .expect("formalizes claims")
            .iter()
            .filter(|claim| claim["language"] == "lean")
            .collect();
        assert_eq!(lean.len(), 1, "{report}");
        assert_eq!(lean[0]["trace_id"], LEAN_CRITERION_ID);
        assert!(report["query"]["matched_ids"]
            .as_array()
            .expect("matched ids")
            .contains(&serde_json::json!(LEAN_CRITERION_ID)));
    }
    for selector in [
        "ix://example/rules_/FR-001-AC-1",
        "ix://example/other/FR-001",
        "ix://example/rules/FR-0010",
        "FR-001-AC-10",
    ] {
        let report = trace_json(&[
            "trace",
            "--repo",
            &repo,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            "--id",
            selector,
            "--prefix",
            "--json",
        ]);
        assert!(report["claims"].get("formalizes").is_none(), "{report}");
        assert_eq!(report["query"]["matched_ids"], serde_json::json!([]));
    }
}

#[trace("FR-045-AC-16")]
#[test]
fn named_repository_resolves_a_qualified_criterion_for_qsl_and_lean() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    fs::write(
        dir.path().join("rules/qualified.native"),
        format!(
            "language qsl\n\n// formalizes: {LEAN_CRITERION_ID}\npre Qualified using v on M::S::op {{\n}}\n",
        ),
    )
    .expect("write QSL source");
    let repo = format!("example/rules={scope}");
    let report = trace_json(&[
        "trace",
        "--repo",
        &repo,
        "--module",
        &module,
        "--lean-traces",
        &artifact,
        "--id",
        LEAN_CRITERION_ID,
        "--json",
    ]);
    let claims = report["claims"]["formalizes"].as_array().expect("claims");
    assert_eq!(claims.len(), 2, "{report}");
    assert!(
        claims
            .iter()
            .all(|claim| claim["trace_id"] == LEAN_CRITERION_ID),
        "{report}"
    );
    assert!(
        claims
            .iter()
            .any(|claim| claim["language"] == "lean" && claim["symbol"] == "Demo.proof"),
        "{report}"
    );
    assert!(
        claims
            .iter()
            .any(|claim| claim["language"] == "qsl" && claim["symbol"] == "Qualified"),
        "{report}"
    );
}

#[trace("FR-045-AC-17")]
#[test]
fn lean_manifest_preflights_path_kind_and_size_before_the_module() {
    let dir = TempDir::new().expect("tmp");
    let scope = dir.path().to_str().expect("scope");
    let oversized = dir.path().join("large.json");
    fs::File::create(&oversized)
        .expect("create sparse oversized fixture")
        .set_len(16 * 1024 * 1024 + 1)
        .expect("set oversized length");
    for (path, status, reason) in [
        ("../escapes.json", 2, "../escapes.json"),
        (scope, 3, "not a regular file"),
        (oversized.to_str().expect("path"), 3, "larger than 16 MiB"),
    ] {
        let output = run(&[
            "trace",
            "--scope",
            scope,
            "--module",
            "../module",
            "--lean-traces",
            path,
            "--id",
            "FR-001",
        ]);
        assert_eq!(output.code, Some(status), "{}", output.stderr);
        assert!(output.stderr.contains("--lean-traces"), "{}", output.stderr);
        assert!(output.stderr.contains(reason), "{}", output.stderr);
        assert!(!output.stderr.contains("--module"), "{}", output.stderr);
        assert!(output.stdout.is_empty(), "{}", output.stdout);
    }
}

#[trace("FR-045-AC-18")]
#[test]
fn lean_manifest_rejects_unavailable_head_stale_malformed_and_out_of_scope() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let child = dir.path().join("rules");
    let output = run(&[
        "trace",
        "--scope",
        child.to_str().expect("scope"),
        "--module",
        &module,
        "--lean-traces",
        &artifact,
        "--id",
        "FR-001",
    ]);
    assert_eq!(output.code, Some(3), "{}", output.stderr);
    assert!(
        output.stderr.contains("Git worktree root"),
        "{}",
        output.stderr
    );
    assert!(output.stdout.is_empty());

    let original = read_lean_manifest(&artifact);
    let mut stale = original.clone();
    stale["revision"] = json!("0000000000000000000000000000000000000000");
    let mut malformed = original.clone();
    malformed["schema"] = json!("wrong/v1");
    fs::write(
        dir.path().join("spec/Hidden.lean"),
        "theorem hidden : True := True.intro\n",
    )
    .expect("write Lean source under excluded document root");
    let mut out_of_scope = original;
    out_of_scope["modules"][0]["path"] = json!("spec/Hidden.lean");
    for (document, reason) in [
        (stale, "differs from checkout revision"),
        (malformed, "unsupported Lean bindings schema"),
        (out_of_scope, "outside the selected scope"),
    ] {
        write_lean_manifest(&artifact, &document);
        let output = run(&[
            "trace",
            "--scope",
            &scope,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            "--id",
            "FR-001",
            "--json",
        ]);
        assert_eq!(output.code, Some(3), "{}", output.stderr);
        assert!(output.stderr.contains("--lean-traces"), "{}", output.stderr);
        assert!(output.stderr.contains(reason), "{}", output.stderr);
        assert!(output.stdout.is_empty(), "{}", output.stdout);
    }
}

#[trace("FR-045-AC-18")]
#[test]
fn lean_manifest_uses_linked_worktree_head_and_refuses_sha256_checkout() {
    let dir = TempDir::new().expect("tmp");
    let (_, module, artifact) = lean_formalizes_fixture(&dir);
    let checkouts = TempDir::new().expect("checkout parent");
    let linked = checkouts.path().join("linked");
    git(
        dir.path(),
        &[
            "worktree",
            "add",
            "--detach",
            linked.to_str().expect("linked path"),
        ],
    );
    git_commit(dir.path(), "Move the primary worktree HEAD");
    let repo = format!("example/rules={}", linked.display());
    let report = trace_json(&[
        "trace",
        "--repo",
        &repo,
        "--module",
        &module,
        "--lean-traces",
        &artifact,
        "--id",
        LEAN_CRITERION_ID,
        "--json",
    ]);
    assert_eq!(
        report["claims"]["formalizes"][0]["symbol"], "Demo.proof",
        "{report}"
    );

    let sha256 = checkouts.path().join("sha256");
    fs::create_dir(&sha256).expect("create SHA-256 fixture");
    git(&sha256, &["init", "-q", "--object-format=sha256"]);
    git_commit(&sha256, "Create SHA-256 HEAD");
    let mut manifest = read_lean_manifest(&artifact);
    manifest["revision"] = json!(git(&sha256, &["rev-parse", "HEAD"]).trim());
    write_lean_manifest(&artifact, &manifest);
    let output = run(&[
        "trace",
        "--scope",
        sha256.to_str().expect("checkout path"),
        "--module",
        &module,
        "--lean-traces",
        &artifact,
        "--id",
        LEAN_CRITERION_ID,
        "--json",
    ]);
    assert_eq!(output.code, Some(3), "{}", output.stderr);
    assert!(
        output.stderr.contains("SHA-1 HEAD commit"),
        "{}",
        output.stderr
    );
    assert!(output.stdout.is_empty());
}

#[trace("FR-045-AC-19")]
#[test]
fn absent_empty_and_missing_lean_manifests_leave_qsl_claims_available() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    let mut empty = read_lean_manifest(&artifact);
    empty["modules"][0]["bindings"] = json!([]);
    write_lean_manifest(&artifact, &empty);
    let missing = dir.path().join("missing.json");
    let base = [
        "trace", "--repo", &repo, "--module", &module, "--id", "FR-001", "--prefix", "--json",
    ];
    let omitted = run(&base);
    assert_eq!(omitted.code, Some(0), "{}", omitted.stderr);
    assert!(!omitted.stderr.contains("LeanTraceManifestMissing"));
    let report: Value = serde_json::from_str(&omitted.stdout).expect("report");
    let claims = report["claims"]["formalizes"].as_array().expect("claims");
    assert_eq!(claims.len(), 1, "{report}");
    assert_eq!(claims[0]["language"], "qsl");
    for (path, should_warn) in [
        (&artifact[..], false),
        (missing.to_str().expect("path"), true),
    ] {
        let args: Vec<_> = base.into_iter().chain(["--lean-traces", path]).collect();
        let output = run(&args);
        assert_eq!(output.code, Some(0), "{}", output.stderr);
        assert_eq!(output.stdout, omitted.stdout);
        assert_eq!(
            output.stderr.contains("continuing without Lean claims"),
            should_warn,
            "{}",
            output.stderr
        );
    }
}

#[trace("FR-045-AC-20")]
#[test]
fn lean_manifest_provenance_and_optional_source_line_render_in_every_format() {
    let dir = TempDir::new().expect("tmp");
    let (scope, module, artifact) = lean_formalizes_fixture(&dir);
    let repo = format!("example/rules={scope}");
    let mut generated = read_lean_manifest(&artifact);
    for (line, site) in [(Some(3), "rules/Proof.lean:3"), (None, "rules/Proof.lean")] {
        if line.is_none() {
            generated["modules"][0]["bindings"][0]
                .as_object_mut()
                .expect("binding")
                .remove("line");
            write_lean_manifest(&artifact, &generated);
        }
        let base = [
            "trace",
            "--repo",
            &repo,
            "--module",
            &module,
            "--lean-traces",
            &artifact,
            "--symbol",
            "rules/Proof.lean#Demo.proof",
        ];
        let args = |format| {
            base.into_iter()
                .chain(["--format", format])
                .collect::<Vec<_>>()
        };
        let report = trace_json(&args("json"));
        let claim = &report["claims"]["formalizes"][0];
        assert_eq!(claim["line"], json!(line), "{report}");
        assert_eq!(claim["language"], "lean", "{report}");
        assert_eq!(claim["form"], "ix-trace-lean", "{report}");
        let human = run(&args("human"));
        assert_eq!(human.code, Some(0), "{}", human.stderr);
        assert!(
            human
                .stdout
                .contains(&format!("{site}::Demo.proof [ix-trace-lean] [lean]")),
            "{}",
            human.stdout
        );
        let tsv = run(&args("tsv"));
        assert_eq!(tsv.code, Some(0), "{}", tsv.stderr);
        let expected_line = line.map(|line| line.to_string()).unwrap_or_default();
        assert!(
            tsv.stdout.contains(&format!(
                "\trules/Proof.lean\t{expected_line}\tDemo.proof\tix-trace-lean\t\tlean\t"
            )),
            "{}",
            tsv.stdout
        );
    }
}

/// FR-045-AC-3: an id the corpus does not define never appears as a relation,
/// FR-045-AC-10: a module without the QSL marker form keeps the existing trace
/// JSON bytes even when the scope contains a `.native` file.
#[trace("FR-045-AC-10")]
// Links the library, so it stays out of the self-test runner.
#[cfg(not(selftest_runner))]
#[test]
fn an_undeclared_formalizes_form_preserves_existing_trace_json_bytes() {
    let dir = TempDir::new().expect("tmp");
    let module = module_with_table_assertions(&dir);
    let scope = formalizes_tree(&dir);
    fs::write(dir.path().join("rules/rules.native"), "language qsl\n").expect("write rules");

    let out = run(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-001", "--json",
    ]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);

    let engine = serde_json::to_string(&quire_cli::engine::Provenance::current()).expect("engine");
    let expected = format!(
        "{{\"query\":{{\"kind\":\"id\",\"id\":\"FR-001\",\"prefix\":false,\"matched_ids\":[]}},\"resolved\":false,\"claims\":{{\"verifies\":[],\"implements\":[]}},\"citations\":[],\"ambiguous_matches\":[],\"citations_excluded_by_path_filter\":0,\"engine\":{engine}}}\n"
    );
    assert_eq!(
        out.stdout, expected,
        "output must retain the existing byte shape"
    );
}

/// in `trace` or in `symbols`.
#[trace("FR-045-AC-3")]
#[test]
fn an_id_absent_from_the_corpus_is_listed_by_neither_trace_nor_symbols() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let v = trace_json(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-999", "--json",
    ]);
    assert!(v["claims"].get("formalizes").is_none(), "{v}");
    assert_eq!(v["resolved"], false);

    let r = run(&[
        "symbols", "--scope", &scope, "--module", &module, "--format", "json",
    ]);
    assert_eq!(r.code, Some(0), "stderr: {}", r.stderr);
    assert!(!r.stdout.contains("FR-999"), "{}", r.stdout);
}

/// FR-045-AC-4: the TSV form carries one `formalizes` record per relation.
#[trace("FR-045-AC-4")]
#[test]
fn tsv_output_carries_one_formalizes_record_per_relation() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let r = run(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-001", "--format", "tsv",
    ]);
    assert_eq!(r.code, Some(0), "stderr: {}", r.stderr);
    let rows: Vec<&str> = r
        .stdout
        .lines()
        .filter(|l| l.starts_with("formalizes\t"))
        .collect();
    assert_eq!(rows.len(), 1, "{}", r.stdout);
    assert!(
        rows[0].contains("FR-001") && rows[0].contains("rules/rules.native"),
        "{}",
        rows[0]
    );
}

/// FR-045-AC-7: a `--prefix` query includes the relations whose id matches.
#[trace("FR-045-AC-7")]
#[test]
fn prefix_query_includes_the_matching_formalizes_relations() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let v = trace_json(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR", "--prefix", "--json",
    ]);
    let f = v["claims"]["formalizes"].as_array().expect("formalizes");
    assert_eq!(f.len(), 1, "{v}");
    assert_eq!(f[0]["trace_id"], "FR-001");
    assert_eq!(f[0]["symbol"], "P1");
}

/// The `formalizes` ids the symbol table binds to the symbol named `name`.
fn symbol_formalizes(scope: &str, module: &str, name: &str) -> Vec<String> {
    let r = run(&[
        "symbols", "--scope", scope, "--module", module, "--format", "json",
    ]);
    assert_eq!(r.code, Some(0), "stderr: {}", r.stderr);
    let v: serde_json::Value = serde_json::from_str(&r.stdout).expect("json");
    v["symbols"]
        .as_array()
        .expect("symbols")
        .iter()
        .filter(|s| s["symbol"] == name)
        .flat_map(|s| s["formalizes"].as_array().cloned().unwrap_or_default())
        .map(|id| id.as_str().expect("id").to_string())
        .collect()
}

/// FR-045-AC-8: `symbols` lists a corpus-defined formalized id on the
/// declaring symbol.
#[trace("FR-045-AC-8")]
#[test]
fn symbols_lists_the_resolved_formalized_id_on_the_declaring_symbol() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    assert_eq!(symbol_formalizes(&scope, &module, "P1"), ["FR-001"]);
    assert!(symbol_formalizes(&scope, &module, "P2").is_empty());
}

/// FR-045-AC-9: with no `spec/`, `symbols` succeeds and lists no formalized id.
#[trace("FR-045-AC-9")]
#[test]
fn symbols_without_a_spec_directory_lists_no_formalized_id_and_does_not_fail() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    fs::remove_dir_all(dir.path().join("spec")).expect("rm spec");
    assert!(symbol_formalizes(&scope, &module, "P1").is_empty());
}

/// FR-045-AC-5: with no `spec/` there is no corpus, so an unrelated query
/// still succeeds and lists no relation.
#[trace("FR-045-AC-5")]
#[test]
fn a_scope_without_a_spec_directory_lists_no_formalizes_and_does_not_fail() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    fs::remove_dir_all(dir.path().join("spec")).expect("rm spec");
    let v = trace_json(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &module,
        "--file",
        "rules/rules.native",
        "--json",
    ]);
    assert!(v["claims"].get("formalizes").is_none(), "{v}");
}

/// FR-045-AC-2: the inverse file query lists each declaration with its
/// resolved ids.
#[trace("FR-045-AC-2")]
#[test]
fn inverse_file_query_lists_each_declaration_with_its_resolved_ids() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let v = trace_json(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &module,
        "--file",
        "rules/rules.native",
        "--json",
    ]);
    let f = v["claims"]["formalizes"].as_array().expect("formalizes");
    let pairs: Vec<(&str, &str)> = f
        .iter()
        .map(|r| {
            (
                r["symbol"].as_str().unwrap(),
                r["trace_id"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(pairs, [("P1", "FR-001")], "FR-999 must not reappear: {v}");
}

/// FR-045-AC-6: human output reads `formalized by <path>::<label>`.
#[trace("FR-045-AC-6")]
#[test]
fn human_output_prints_formalized_by_path_and_label() {
    let dir = TempDir::new().expect("tmp");
    let module = formalizes_module(&dir);
    let scope = formalizes_tree(&dir);
    let r = run(&[
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-001",
    ]);
    assert!(
        r.stdout.contains("formalized by rules/rules.native::P1"),
        "{}",
        r.stdout
    );
}

fn sha256_of(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(fs::read(path).expect("read source")))
}

#[trace("FR-052-AC-1", "FR-052-AC-2")]
#[test]
fn a_changed_test_body_changes_the_trace_output() {
    let dir = TempDir::new().expect("tmpdir");
    let module = module(&dir);
    let scope = tree(&dir);
    let source = dir.path().join("src/lib.rs");
    let argv = [
        "trace", "--scope", &scope, "--module", &module, "--id", "FR-900", "--json",
    ];

    let before = run(&argv);
    assert_eq!(before.code, Some(0), "{}", before.stderr);
    let first: Value = serde_json::from_str(&before.stdout).expect("json");
    let digest = sha256_of(&source);
    assert_eq!(first["claims"]["verifies"][0]["sha256"], json!(digest));
    assert_eq!(first["claims"]["implements"][0]["sha256"], json!(digest));

    let text = fs::read_to_string(&source).expect("read source");
    let changed = text.replacen("assert!(true);", "assert_eq!(1, 2);", 1);
    assert_ne!(text, changed);
    fs::write(&source, changed).expect("rewrite source");

    let after = run(&argv);
    assert_eq!(after.code, Some(0), "{}", after.stderr);
    let second: Value = serde_json::from_str(&after.stdout).expect("json");
    assert_eq!(
        first["claims"]["verifies"][0]["line"],
        second["claims"]["verifies"][0]["line"]
    );
    assert_eq!(
        second["claims"]["verifies"][0]["sha256"],
        json!(sha256_of(&source))
    );
    assert_ne!(before.stdout, after.stdout);
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn a_claim_on_the_wrong_declaration_fails_the_trace_check() {
    common::fault_check::require_failure(
        "forward_query_lists_the_declaration_under_formalizes_only",
        r#"left: String("P9")"#,
        &common::fault_check::altered_output("trace", "\"P1\"", "\"P9\""),
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_trace");
}
