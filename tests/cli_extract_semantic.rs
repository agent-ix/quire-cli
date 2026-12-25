//! Opt-in semantic extraction through the CLI process boundary.

mod common;

use std::path::PathBuf;
use std::process::Output;

use ix_trace_rs::trace;
use serde_json::Value;

struct Fixture {
    _temp: tempfile::TempDir,
    source: PathBuf,
    roles: PathBuf,
    modules: Vec<PathBuf>,
    document: PathBuf,
}

impl Fixture {
    fn new(receiver: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let roles = temp.path().join("roles");
        let module = temp.path().join("workflow-module");
        let provider = temp.path().join("role-module");
        let document = source.join("spec/HANDOFF.md");
        common::semantic::write(&source, &roles, &module, &provider, &document, receiver);
        Self {
            _temp: temp,
            source,
            roles,
            modules: vec![module, provider],
            document,
        }
    }

    fn command(&self, semantic: bool) -> std::process::Command {
        let mut command = common::quire();
        command.arg("extract").arg(&self.document);
        for module in &self.modules {
            command.arg("--module").arg(module);
        }
        if semantic {
            command
                .arg("--semantic")
                .arg("--repo")
                .arg(format!("example/workflows={}", self.source.display()))
                .arg("--repo")
                .arg(format!("example/roles={}", self.roles.display()));
        }
        command
    }

    fn output(&self) -> Output {
        self.command(true).output().unwrap()
    }
}

#[test]
#[trace("FR-003-AC-7")]
fn semantic_receiver_is_structured_and_keeps_the_source_member_identity() {
    let fixture = Fixture::new("ix://example/roles/ROLE");
    let output = fixture.output();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        body["semantic"]["record"]["steps"][0]["receiver"],
        "ix://example/roles/ROLE"
    );
    let relation = &body["semantic"]["recordRelations"][0];
    assert_eq!(relation["verb"], "receiver");
    assert_eq!(relation["target"], "ix://example/roles/ROLE");
    assert_eq!(relation["validationPath"], "/record/steps/0/receiver");
    assert_eq!(
        relation["sourceSpan"]["sourceIdentity"],
        "ix://example/workflows/spec"
    );
    assert_eq!(relation["sourceSpan"]["path"], "spec/HANDOFF.md");
}

#[test]
#[trace("FR-003-AC-8")]
fn semantic_receiver_wrong_kind_and_missing_target_are_engine_refusals() {
    for (target, code) in [
        ("PRINCIPAL", "semantic.reference-kind-mismatch"),
        ("MISSING", "semantic.invalid-model-cell"),
    ] {
        let fixture = Fixture::new(&format!("ix://example/roles/{target}"));
        let output = fixture.output();
        assert_eq!(
            output.status.code(),
            Some(3),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[trace("FR-003-AC-11")]
fn corpus_member_reference_needs_no_import_in_validate_or_extract() {
    for (target, accepted) in [("ROLE", true), ("MISSING", false)] {
        let uri = format!("ix://example/roles/{target}");
        let fixture = Fixture::new(&uri);
        let manifest = fixture.modules[0].join("manifest.yaml");
        let imported = std::fs::read_to_string(&manifest).unwrap();
        let unimported: String = imported
            .lines()
            .filter(|line| !line.trim_start().starts_with("import"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert_ne!(unimported, imported);
        std::fs::write(&manifest, unimported).unwrap();

        let mut validate = common::quire();
        validate.args(["validate", "--okf", "--strict"]);
        for module in &fixture.modules {
            validate.arg("--module").arg(module);
        }
        let validated = validate
            .arg("--repo")
            .arg(format!("example/workflows={}", fixture.source.display()))
            .arg("--repo")
            .arg(format!("example/roles={}", fixture.roles.display()))
            .output()
            .unwrap();
        let extracted = fixture.output();

        for output in [&validated, &extracted] {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.success(), accepted, "{target}: {stderr}");
        }
        if accepted {
            let body: Value = serde_json::from_slice(&extracted.stdout).unwrap();
            assert_eq!(body["semantic"]["recordRelations"][0]["target"], uri);
        } else {
            assert!(extracted.stdout.is_empty());
            for output in [&validated, &extracted] {
                let reported = [&output.stdout[..], &output.stderr[..]].concat();
                let reported = String::from_utf8_lossy(&reported);
                assert!(
                    reported.contains("semantic.invalid-model-cell"),
                    "{reported}"
                );
            }
        }
    }
}

#[test]
#[trace("FR-003-AC-8")]
fn semantic_empty_optional_receiver_is_absent_without_a_relation() {
    let fixture = Fixture::new("");
    let output = fixture.output();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(body["semantic"]["record"]["steps"][0]
        .get("receiver")
        .is_none());
    assert!(body["semantic"].get("recordRelations").is_none());
}

#[test]
#[trace("FR-003-AC-10")]
fn default_extract_wire_has_no_semantic_member_and_keeps_raw_steps() {
    let fixture = Fixture::new("ix://example/roles/ROLE");
    let output = fixture.command(false).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(body.get("semantic").is_none());
    assert!(body["extraction"]["records"][0]["steps"].is_string());
    assert_eq!(body.as_object().unwrap().len(), 3);
    assert!(body.get("edges").is_some() && body.get("engine").is_some());
}

#[test]
#[trace("FR-003-AC-9")]
fn semantic_document_must_belong_to_one_declared_member() {
    let fixture = Fixture::new("ix://example/roles/ROLE");
    let outside = fixture._temp.path().join("outside.md");
    std::fs::copy(&fixture.document, &outside).unwrap();
    let mut command = common::quire();
    command
        .arg("extract")
        .arg(outside)
        .arg("--semantic")
        .arg("--module")
        .arg(&fixture.modules[0])
        .arg("--repo")
        .arg(format!("example/workflows={}", fixture.source.display()));
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("exactly one"));
}

#[test]
#[trace("FR-003-AC-9")]
fn semantic_stdin_ambiguous_members_and_repo_without_mode_are_refused() {
    let fixture = Fixture::new("ix://example/roles/ROLE");
    let mut stdin = common::quire();
    stdin
        .arg("extract")
        .arg("-")
        .arg("--semantic")
        .arg("--module")
        .arg(&fixture.modules[0])
        .arg("--repo")
        .arg(format!("example/workflows={}", fixture.source.display()));
    let output = stdin.output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a file"));

    let output = fixture
        .command(true)
        .arg("--repo")
        .arg(format!("example/alias={}", fixture.source.display()))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("exactly one"));

    let output = fixture
        .command(false)
        .arg("--repo")
        .arg(format!("example/workflows={}", fixture.source.display()))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--semantic"));
}
