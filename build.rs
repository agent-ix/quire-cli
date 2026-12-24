//! Report the `quire-rs` version this binary links.
//!
//! Read from the `quire-rs` stanza of `Cargo.lock`: the version of the tool
//! that produced an output is the provenance, and the lockfile records what
//! Cargo actually linked.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod build_documents;
mod build_selftest;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    println!("cargo:rerun-if-changed=build_documents.rs");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    build_documents::embed_documents(
        &manifest_dir,
        "spec/anomalies",
        Some("AN-"),
        "CLI_ANOMALY_DOCUMENTS",
        &out_dir.join("anomaly_documents.rs"),
    )
    .expect("embedding anomaly documents");
    build_documents::embed_documents(
        &manifest_dir,
        "spec/validation",
        None,
        "CLI_VALIDATION_DOCUMENTS",
        &out_dir.join("validation_documents.rs"),
    )
    .expect("embedding validation documents");
    configure_selftest(&manifest_dir);
    let version = find_lockfile(&manifest_dir)
        .and_then(|lock| {
            println!("cargo:rerun-if-changed={}", lock.display());
            std::fs::read_to_string(lock).ok()
        })
        .and_then(|text| engine_version(&text))
        // `unknown` rather than a fallback to the crate version: an
        // unresolvable engine must be visible, never replaced by a plausible
        // number.
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=QUIRE_ENGINE_VERSION={version}");
}

/// Embed the configured self-test table, name the target the runners must
/// match, and mark a runner build.
fn configure_selftest(manifest_dir: &Path) {
    println!("cargo:rerun-if-changed=build_selftest.rs");
    println!("cargo:rerun-if-env-changed=QUIRE_SELFTEST_RUNNER_BUILD");
    println!("cargo:rustc-check-cfg=cfg(selftest_runner)");
    if std::env::var_os("QUIRE_SELFTEST_RUNNER_BUILD").is_some() {
        println!("cargo:rustc-cfg=selftest_runner");
    }
    println!(
        "cargo:rustc-env=QUIRE_TARGET={}",
        std::env::var("TARGET").expect("TARGET")
    );

    let list = manifest_dir.join("selftest-tests.txt");
    println!("cargo:rerun-if-changed={}", list.display());
    let text = std::fs::read_to_string(&list)
        .unwrap_or_else(|error| panic!("reading {}: {error}", list.display()));
    let tests = build_selftest::listed_tests(&text, |target| {
        let source = manifest_dir.join("tests").join(format!("{target}.rs"));
        println!("cargo:rerun-if-changed={}", source.display());
        std::fs::read_to_string(&source)
            .map_err(|error| format!("reading {}: {error}", source.display()))
    })
    .unwrap_or_else(|error| panic!("{}: {error}", list.display()));

    let criteria = tests
        .iter()
        .flat_map(|test| test.criteria.iter().cloned())
        .collect();
    let mut generated = String::from("const SELF_TEST_CASES: &[SelfTestCase] = &[\n");
    for test in tests {
        generated.push_str(&format!(
            "    SelfTestCase {{ target: {:?}, id: {:?}, criteria: &{:?} }},\n",
            test.target, test.id, test.criteria
        ));
    }
    generated.push_str("];\n");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out_dir.join("selftest_cases.rs"), generated).expect("writing self-test table");
    embed_statements(manifest_dir, &out_dir, criteria);
}

/// Embed the statement of each traced criterion, which the tool evidence kit
/// prints (FR-053).
fn embed_statements(manifest_dir: &Path, out_dir: &Path, criteria: BTreeSet<String>) {
    let spec = manifest_dir.join("spec");
    for directory in ["functional", "non-functional"] {
        println!("cargo:rerun-if-changed={}", spec.join(directory).display());
    }
    let statements = ix_cli_kit::evidence_kit::criterion_statements(&spec, &criteria)
        .unwrap_or_else(|error| panic!("criterion statements: {error}"));
    let mut generated = String::from("const CRITERION_STATEMENTS: &[(&str, &str)] = &[\n");
    for (id, statement) in &statements {
        generated.push_str(&format!("    ({id:?}, {statement:?}),\n"));
    }
    generated.push_str("];\n");
    std::fs::write(out_dir.join("criterion_statements.rs"), generated)
        .expect("writing criterion statements");
}

/// The `version` of the last `[[package]]` named `quire-rs`.
fn engine_version(lock: &str) -> Option<String> {
    let mut in_engine = false;
    let mut found = None;
    for line in lock.lines().map(str::trim) {
        if line.starts_with('[') {
            in_engine = false;
        } else if let Some(name) = line.strip_prefix("name = ") {
            in_engine = name.trim_matches('"') == "quire-rs";
        } else if let (true, Some(version)) = (in_engine, line.strip_prefix("version = ")) {
            found = Some(version.trim_matches('"').to_string());
        }
    }
    found
}

/// The nearest `Cargo.lock` at or above the manifest directory.
fn find_lockfile(from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .map(|dir| dir.join("Cargo.lock"))
        .find(|candidate| candidate.is_file())
}
