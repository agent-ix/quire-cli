//! What every JSON diagnostic record names, and the exit status when a record
//! or a result cannot be written.

mod common;

use ix_trace_rs::trace;
use serde_json::Value;

use common::{fixture_root, quire, validate_doc, validate_module};

/// The JSON records a run writes to stderr. Every line must be one.
fn records(args: &[&str]) -> Vec<Value> {
    let output = quire()
        .args(["--diagnostics-format", "json"])
        .args(args)
        .output()
        .expect("run quire");
    String::from_utf8(output.stderr)
        .expect("utf-8 stderr")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}")))
        .collect()
}

fn of_kind<'a>(records: &'a [Value], kind: &str) -> &'a Value {
    records
        .iter()
        .find(|record| record["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} in {records:?}"))
}

fn text(path: &std::path::Path) -> &str {
    path.to_str().expect("utf-8 path")
}

#[trace("FR-006-AC-7")]
#[test]
fn every_json_record_has_a_code() {
    let module = validate_module();
    let module = text(&module);
    let broken = validate_doc("broken-fr.md");
    let broken = text(&broken);
    let docs = fixture_root().join("validate-mod/docs");
    let lint_module = fixture_root().join("lint-mod");
    let lint_doc = lint_module.join("docs/warn.md");
    let no_root = tempfile::tempdir().expect("tempdir");
    let untyped = no_root.path().join("untyped.md");
    std::fs::write(&untyped, "---\nid: X-1\n---\n# X\n").expect("write");

    let runs: Vec<(Vec<&str>, &str, &str)> = vec![
        (
            vec!["validate", broken, "--module", module],
            "ValidationError",
            "assert",
        ),
        (
            vec!["validate", text(&untyped), "--module", module],
            "ValidationError",
            "frontmatter",
        ),
        (
            vec![
                "validate",
                "--okf",
                "--strict",
                text(&docs),
                "--module",
                module,
            ],
            "ValidationError",
            "assert",
        ),
        (
            vec!["lint", text(&lint_doc), "--module", text(&lint_module)],
            "LintWarning",
            "ac-verification-method",
        ),
        (
            vec![
                "coverage",
                "--scope",
                text(no_root.path()),
                "--module",
                module,
            ],
            "MissingDocumentRoot",
            "MissingDocumentRoot",
        ),
        (
            vec!["schema", "FR", "--module", "foo/../bar"],
            "QuireError",
            "refused",
        ),
    ];
    for (args, kind, code) in runs {
        let records = records(&args);
        for record in &records {
            assert!(
                record["code"].as_str().is_some_and(|code| !code.is_empty()),
                "{args:?}: no code in {record}"
            );
        }
        assert!(
            records
                .iter()
                .any(|record| record["kind"] == kind && record["code"] == code),
            "{args:?}: no {kind} with code {code} in {records:?}"
        );
    }
}

#[trace("FR-006-AC-8")]
#[test]
fn an_advisory_is_a_warning() {
    let module = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        module.path().join("manifest.yaml"),
        "name: advisory\nversion: 0.1.0\nartifact_types:\n- name: FR\nsemantic:\n  \
         contract_version: 1.0.0\n  package: agent-ix/advisory\n  exports: []\n  \
         imports: { 'agent-ix/prov': '0.1.0' }\n  targets: []\n",
    )
    .expect("write manifest");
    let doc = module.path().join("doc.md");
    std::fs::write(&doc, "---\nid: FR-001\ntype: FR\n---\n# One\n").expect("write doc");

    let records = records(&["validate", text(&doc), "--module", text(module.path())]);
    let advisory = records
        .iter()
        .find(|record| record["code"] == "semantic.unused-import")
        .unwrap_or_else(|| panic!("no unused-import advisory in {records:?}"));
    assert_eq!(advisory["severity"], "warning");
}

#[trace("FR-006-AC-8", "FR-013-AC-2")]
#[test]
fn a_lint_warning_is_a_warning_and_is_marked_once() {
    let module = fixture_root().join("lint-mod");
    let doc = module.join("docs/warn.md");
    let args = ["lint", text(&doc), "--module", text(&module)];
    let records = records(&args);
    let warning = of_kind(&records, "LintWarning");
    assert_eq!(warning["severity"], "warning");
    assert!(warning["message"]
        .as_str()
        .is_some_and(|message| message.starts_with("warning: ac-verification-method: ")));

    let human = quire().args(args).output().expect("run quire");
    let stderr = String::from_utf8(human.stderr).expect("utf-8 stderr");
    assert!(
        stderr.starts_with("warning: ac-verification-method: "),
        "{stderr}"
    );
}

#[trace("FR-006-AC-10")]
#[test]
fn a_finding_has_the_same_source_in_a_document_and_in_a_bundle() {
    let module = validate_module();
    let module = text(&module);
    let doc = validate_doc("missing-section-fr.md");
    let bundle = tempfile::tempdir().expect("tempdir");
    std::fs::copy(&doc, bundle.path().join("missing-section-fr.md")).expect("copy");

    for args in [
        vec!["validate", text(&doc), "--module", module],
        vec![
            "validate",
            "--okf",
            "--strict",
            text(bundle.path()),
            "--module",
            module,
        ],
    ] {
        let records = records(&args);
        let missing = records
            .iter()
            .find(|record| record["code"] == "missing")
            .unwrap_or_else(|| panic!("{args:?}: no missing section in {records:?}"));
        assert_eq!(missing["archetype"], "FR", "{missing}");
        assert_eq!(missing["declaration"], "specification", "{missing}");
        // The finding is about a section, so there is no row to name.
        assert!(missing.get("row_id").is_none(), "{missing}");
    }
}

/// A module with one table assert, and a document whose second row is short.
fn plan_with_a_short_row(root: &std::path::Path) -> (String, std::path::PathBuf) {
    let module = root.join("module");
    let docs = root.join("docs");
    std::fs::create_dir_all(&module).expect("mkdir module");
    std::fs::create_dir_all(&docs).expect("mkdir docs");
    std::fs::write(
        module.join("manifest.yaml"),
        "name: rows\nversion: 0.1.0\nartifact_types:\n- name: Plan\n  body_extraction:\n    \
         yield_pattern:\n      match:\n        tasks:\n          from: table_row\n          \
         under_section: Tasks\n          assert:\n            id_column: ID\n            \
         columns: [ID, Type]\n",
    )
    .expect("write manifest");
    std::fs::write(
        docs.join("plan.md"),
        "---\nid: P-1\ntitle: A plan\ntype: Plan\n---\n## Tasks\n\n| ID | Type |\n| - | - |\n\
         | A-1 | Unit |\n| A-2 |\n",
    )
    .expect("write plan");
    (text(&module).to_string(), docs)
}

#[trace("FR-006-AC-10")]
#[test]
fn a_failed_table_row_is_named_in_a_document_and_in_a_bundle() {
    let root = tempfile::tempdir().expect("tempdir");
    let (module, docs) = plan_with_a_short_row(root.path());
    let doc = docs.join("plan.md");
    for args in [
        vec!["validate", text(&doc), "--module", &module],
        vec!["validate", "--okf", text(&docs), "--module", &module],
    ] {
        let records = records(&args);
        let short = records
            .iter()
            .find(|record| record["code"] == "row-width")
            .unwrap_or_else(|| panic!("{args:?}: no short row in {records:?}"));
        assert_eq!(short["archetype"], "Plan", "{short}");
        assert_eq!(short["declaration"], "tasks", "{short}");
        assert_eq!(short["row_id"], "A-2", "{short}");
    }
}

/// A repository of one matrix with the rows `rows`, and one test, `test`, whose
/// module traces a `TC` id from the `Traces To` column.
fn repository(root: &std::path::Path, rows: &str, test: &str) {
    for dir in ["module", "spec", "src"] {
        std::fs::create_dir_all(root.join(dir)).expect("mkdir");
    }
    let marker = "'#\\[trace\\(\"([^\"]+)\"\\)\\]'";
    std::fs::write(
        root.join("module/manifest.yaml"),
        format!(
            "name: m\nartifact_types:\n- name: TestMatrix\ntraceability:\n  trace_targets:\n  \
             - name: case\n    archetype: TestMatrix\n    section: Cases\n    id_column: ID\n  \
             document_references:\n  - name: traces-to\n    archetype: TestMatrix\n    \
             section: Cases\n    column: Traces To\n    row_id_column: ID\n    \
             pattern: '(TC-\\d+)'\n    targets: [case]\n  \
             obligations:\n  - name: case\n    target: case\n    statement_column: Traces To\n  \
             status:\n    column: Status\n    complete: [done]\n  \
             trace_tags:\n    markers:\n    - name: rust-marker\n      language: rust\n      \
             pattern: {marker}\n      template: '#[trace({{ids}})]'\n"
        ),
    )
    .expect("write manifest");
    std::fs::write(
        root.join("spec/tests.md"),
        format!(
            "---\nid: TM-001\ntype: TestMatrix\n---\n## Cases\n\n| ID | Traces To | Status |\n\
             |----|-----------|--------|\n{rows}"
        ),
    )
    .expect("write matrix");
    std::fs::write(root.join("src/lib.rs"), test).expect("write source");
}

const TAGGED: &str = "#[trace(\"TC-001\")]\n#[test]\nfn evidence() { assert!(true); }\n";

#[trace("FR-006-AC-10")]
#[test]
fn a_coverage_record_names_its_declaration_and_row() {
    let root = tempfile::tempdir().expect("tempdir");
    let rows = "| TC-001 | TC-001 | done |\n| TC-002 | TC-002 | done |\n";
    repository(root.path(), rows, TAGGED);
    let module = root.path().join("module");
    let records = records(&[
        "coverage",
        "--scope",
        text(root.path()),
        "--module",
        text(&module),
    ]);
    for kind in ["UnbackedRow", "StatusLie"] {
        let record = of_kind(&records, kind);
        assert_eq!(record["declaration"], "traces-to", "{record}");
        assert_eq!(record["row_id"], "TC-002", "{record}");
        assert_eq!(record["severity"], "error", "{record}");
    }
}

#[trace("FR-006-AC-8")]
#[test]
fn a_suspicion_and_a_coverage_diagnostic_are_warnings() {
    let root = tempfile::tempdir().expect("tempdir");
    // The only assertion sits under a guard, and a row lost its leading pipe.
    let guarded = "#[cfg(test)]\nmod tests {\n#[trace(\"TC-001\")]\n#[test]\n\
        fn holds_property() {\nfor sample in samples() {\n\
        if let Ok(Some(v)) = parse(sample) { prop_assert_eq!(v.len(), 3); }\n}\n}\n}\n";
    let rows = "| TC-001 | TC-001 | done |\nTC-002 | TC-002 | done |\n";
    repository(root.path(), rows, guarded);
    let module = root.path().join("module");
    let target = ["--scope", text(root.path()), "--module", text(&module)];

    let coverage = records(&[&["coverage"][..], &target].concat());
    let suspicion = of_kind(&coverage, "Suspicion");
    assert_eq!(suspicion["code"], "vacuous-under-guard");
    assert_eq!(suspicion["severity"], "warning");
    let diagnostic = of_kind(&coverage, "CoverageDiagnostic");
    assert_eq!(diagnostic["severity"], "warning");

    let matrix = records(&[&["matrix"][..], &target].concat());
    let diagnostic = of_kind(&matrix, "MatrixDiagnostic");
    assert_eq!(diagnostic["severity"], "warning");
}

#[trace("FR-017-AC-27", "FR-026-AC-18")]
#[test]
fn a_row_without_its_leading_pipe_does_not_pass_strict() {
    let root = tempfile::tempdir().expect("tempdir");
    let module = root.path().join("module");
    let status = |command: &str, strict: bool| {
        let mut run = quire();
        run.args([command, "--scope", text(root.path())]);
        run.args(["--module", text(&module)]);
        if strict {
            run.arg("--strict");
        }
        let output = run.output().expect("run quire");
        assert!(!output.stdout.is_empty(), "{command} gave no report");
        let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
        (output.status.code(), stderr)
    };

    // The lost row has no test, which only its absence hides.
    let kept = "| TC-001 | TC-001 | done |\n";
    repository(
        root.path(),
        &format!("{kept}TC-002 | TC-002 | done |\n"),
        TAGGED,
    );
    for command in ["coverage", "matrix"] {
        let (plain, stderr) = status(command, false);
        assert_eq!(plain, Some(0), "{command}: {stderr}");
        assert!(stderr.contains("[row-without-pipe]"), "{command}: {stderr}");
        let (strict, stderr) = status(command, true);
        assert_eq!(strict, Some(1), "{command}: {stderr}");
    }

    repository(root.path(), kept, TAGGED);
    for command in ["coverage", "matrix"] {
        let (strict, stderr) = status(command, true);
        assert_eq!(strict, Some(0), "{command}: {stderr}");
        assert!(!stderr.contains("row-without-pipe"), "{command}: {stderr}");
    }
}

/// `/dev/full` takes an open and refuses every write, as a full disk does.
#[cfg(target_os = "linux")]
mod lost_output {
    use super::*;
    use std::process::Stdio;

    fn full() -> Stdio {
        std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("open /dev/full")
            .into()
    }

    /// A stream whose reader is gone, as in `quire ... | head`.
    fn closed() -> Stdio {
        let (writer, _) = std::os::unix::net::UnixStream::pair().expect("pair");
        std::os::fd::OwnedFd::from(writer).into()
    }

    /// The exit status with the named streams full. A panic is an abort in a
    /// release build and 101 in a test build, so neither gives 4.
    fn status(args: &[&str], stdout_full: bool, stderr_full: bool) -> Option<i32> {
        let mut command = quire();
        command.args(args);
        if stdout_full {
            command.stdout(full());
        }
        if stderr_full {
            command.stderr(full());
        }
        command.output().expect("run quire").status.code()
    }

    #[trace("FR-007-AC-8", "FR-007-AC-12")]
    #[test]
    fn a_failed_write_to_either_stream_exits_4() {
        let module = validate_module();
        let module = text(&module);
        let broken = validate_doc("broken-fr.md");
        let validate = ["validate", text(&broken), "--module", module];
        let schema = ["schema", "FR", "--module", module];
        let lint_module = fixture_root().join("lint-mod");
        let lint_doc = lint_module.join("docs/warn.md");
        let lint = ["lint", text(&lint_doc), "--module", text(&lint_module)];

        // The findings of a refused document, with nowhere to write them.
        assert_eq!(status(&validate, false, false), Some(3));
        assert_eq!(status(&validate, true, true), Some(4));
        assert_eq!(status(&validate, false, true), Some(4));
        for format in ["human", "json"] {
            let args = [&["--diagnostics-format", format][..], &validate[..]].concat();
            assert_eq!(status(&args, false, true), Some(4), "{format}");
        }
        // A result with nowhere to write it, with and without the diagnostic.
        assert_eq!(status(&schema, false, false), Some(0));
        assert_eq!(status(&schema, true, false), Some(4));
        assert_eq!(status(&schema, true, true), Some(4));
        // A run that would succeed, and whose warning is lost.
        assert_eq!(status(&lint, false, false), Some(0));
        assert_eq!(status(&lint, false, true), Some(4));
        // Nothing to write is nothing to fail.
        let valid = validate_doc("valid-fr.md");
        assert_eq!(
            status(&["validate", text(&valid), "--module", module], true, true),
            Some(0)
        );
    }

    #[trace("FR-007-AC-12")]
    #[test]
    fn a_stream_without_a_reader_exits_4() {
        let module = validate_module();
        let module = text(&module);
        let broken = validate_doc("broken-fr.md");
        let result = quire()
            .args(["schema", "FR", "--module", module])
            .stdout(closed())
            .output()
            .expect("run quire");
        assert_eq!(result.status.code(), Some(4));
        let diagnostic = quire()
            .args(["validate", text(&broken), "--module", module])
            .stderr(closed())
            .output()
            .expect("run quire");
        assert_eq!(diagnostic.status.code(), Some(4));
    }
}
