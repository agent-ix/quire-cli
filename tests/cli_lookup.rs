//! Lookup subcommand ITs.
//! Covers FR-011 / US-005.

mod common;

use assert_cmd::prelude::*;
use ix_trace_rs::trace;
use predicates::prelude::*;

use common::quire;

const LOOKUP_DOC: &str = "\
---
id: FR-011
type: FR
---
# Lookup Title

intro
## 1. Behavior {#blk-behavior}

behavior body
### Detail

detail body
## Acceptance

- AC-1
";

fn write_tmp(contents: &str, suffix: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir();
    let p = dir.join(format!("quire-cli-lookup-{}-{suffix}", std::process::id()));
    std::fs::write(&p, contents).unwrap();
    p
}

// FR-011-AC-1, US-005-AC-2: `lookup --heading --level 1` returns the
// H1 section JSON.
#[trace("FR-011-AC-1")]
#[test]
fn lookup_by_heading_and_level_returns_h1() {
    let doc = write_tmp(LOOKUP_DOC, "heading-level.md");
    let out = quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--heading")
        .arg("Lookup Title")
        .arg("--level")
        .arg("1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["heading"], "Lookup Title");
    assert_eq!(v["level"], 1);
}

// US-005-AC-1: `lookup --heading Behavior` uses upstream-style
// heading normalization, so the leading section number is not part of the
// selector.
#[trace("FR-011-AC-7")]
#[test]
fn lookup_by_heading_uses_number_normalization() {
    let doc = write_tmp(LOOKUP_DOC, "heading.md");
    let out = quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--heading")
        .arg("Behavior")
        .arg("--level")
        .arg("2")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["heading"], "1. Behavior");
    assert_eq!(v["block_id"], "blk-behavior");

    // The same rule holds without `--level` (the engine's section lookup) and
    // is case-insensitive on both paths.
    for extra in [&[][..], &["--level", "2"][..]] {
        let out = quire()
            .arg("lookup")
            .arg(&doc)
            .arg("--heading")
            .arg("bEhAvIoR")
            .args(extra)
            .output()
            .unwrap();
        assert!(out.status.success(), "args {extra:?}");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["heading"], "1. Behavior", "args {extra:?}");
    }
}

// FR-011-AC-2, US-005-AC-3: `lookup --block-id blk-behavior` returns
// the stable block section JSON.
#[trace("FR-011-AC-2")]
#[test]
fn lookup_by_block_id_returns_stable_block() {
    let doc = write_tmp(LOOKUP_DOC, "block-id.md");
    let out = quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--block-id")
        .arg("blk-behavior")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["heading"], "1. Behavior");
    assert_eq!(v["block_id"], "blk-behavior");
}

// FR-011-AC-3, US-005-AC-4: `lookup --id detail-L6` returns the
// parser-derived id section JSON.
#[trace("FR-011-AC-3")]
#[test]
fn lookup_by_generated_id_returns_section() {
    let doc = write_tmp(LOOKUP_DOC, "id.md");
    let out = quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--id")
        .arg("detail-L6")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["heading"], "Detail");
}

// FR-011-AC-4: `lookup --content` emits raw section content only.
#[trace("FR-011-AC-4")]
#[test]
fn lookup_content_outputs_raw_section_content() {
    let doc = write_tmp(LOOKUP_DOC, "content.md");
    quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--heading")
        .arg("Acceptance")
        .arg("--content")
        .assert()
        .success()
        .stdout("\n- AC-1\n");
}

// FR-011-AC-5, US-005-AC-5: a lookup selector that matches nothing
// exits 1 with empty stdout.
#[trace("FR-011-AC-5")]
#[test]
fn lookup_missing_selector_exits_1_without_stdout() {
    let doc = write_tmp(LOOKUP_DOC, "missing.md");
    let out = quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--block-id")
        .arg("does-not-exist")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--block-id 'does-not-exist'"));
}

// FR-011-AC-5, FR-011-AC-6: multiple lookup selectors are rejected by
// clap as an argv error.
#[trace("FR-011-AC-5", "FR-011-AC-6")]
#[test]
fn lookup_rejects_multiple_selectors_as_argv_error() {
    let doc = write_tmp(LOOKUP_DOC, "argv.md");
    quire()
        .arg("lookup")
        .arg(&doc)
        .arg("--heading")
        .arg("Behavior")
        .arg("--block-id")
        .arg("blk-behavior")
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn a_wrong_section_fails_the_lookup_check() {
    common::fault_check::require_failure(
        "lookup_by_block_id_returns_stable_block",
        r#"left: String("9. Behavior")"#,
        &common::fault_check::altered_output("lookup", "1. Behavior", "9. Behavior"),
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_lookup");
}
