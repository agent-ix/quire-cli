//! `validate` ITs — markdown-only structural validation over
//! `quire_rs::validate_document_in_registry` (FR-004 / FR-010), composing
//! the `type` archetype with the frontmatter `object:` archetype
//! (FR-032-AC-11..13). The `--json` context mode was removed with the
//! render retirement (FR-004 CR note).
//!
//! Covers the validate sweep, path-safety, and the composed
//! type+object + `--strict` traces.

mod common;

use assert_cmd::prelude::*;
use ix_trace_rs::trace;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

use common::{ears_module, quire, validate_doc, validate_module};

// ----------------------------------------------------------------------
// Markdown structural validation — FR-004 / FR-010 over validate_document.
// ----------------------------------------------------------------------

// FR-004-AC-1, FR-010-AC-4: a valid document exits 0, no output.
#[trace("FR-004-AC-1", "FR-010-AC-4")]
#[test]
fn it_047_valid_markdown_exits_0_no_output() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());
    // The control: the silence above means acceptance only if the same program
    // rejects a broken document.
    quire()
        .arg("validate")
        .arg(validate_doc("broken-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .code(3);
}

#[trace("FR-004-AC-26")]
#[test]
fn explicit_module_set_reports_missing_manifest_and_validates_with_surviving_root() {
    let empty = tempdir().expect("module root without a manifest");
    let missing = empty.path().canonicalize().expect("canonical module root");
    let valid = validate_module();
    let message = format!(
        "module load failed: manifest.yaml not found in module root ({})",
        missing.join("manifest.yaml").display()
    );

    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(&missing)
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(&message));

    for (first, second) in [(&missing, &valid), (&valid, &missing)] {
        quire()
            .arg("validate")
            .arg(validate_doc("valid-fr.md"))
            .arg("--module")
            .arg(first)
            .arg("--module")
            .arg(second)
            .assert()
            .success()
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains(&message));

        let output = quire()
            .args(["--diagnostics-format", "json", "validate"])
            .arg(validate_doc("broken-fr.md"))
            .arg("--module")
            .arg(first)
            .arg("--module")
            .arg(second)
            .output()
            .expect("validate with one loadable root");
        assert_eq!(output.status.code(), Some(3));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostics");
        let records: Vec<serde_json::Value> = stderr
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON diagnostic"))
            .collect();
        assert!(
            records.iter().any(|record| {
                record["kind"] == "ModuleLoadFailure" && record["message"] == message
            }),
            "missing root was not diagnosed: {stderr}"
        );
        assert!(
            records.iter().any(|record| {
                record["kind"] == "ValidationError" && record["reason"] == "assert"
            }),
            "surviving root did not validate the document: {stderr}"
        );
    }
}

#[trace("FR-004-AC-26")]
#[test]
fn explicit_module_set_recovers_from_malformed_manifest() {
    let temp = tempdir().expect("module fixtures");
    let root = temp.path().canonicalize().expect("canonical fixture root");
    let malformed = root.join("malformed");
    let missing = root.join("missing");
    let manifest = malformed.join("manifest.yaml");
    fs::create_dir(&malformed).expect("malformed module root");
    fs::create_dir(&missing).expect("module root without a manifest");
    fs::write(&manifest, "name: [\n").expect("malformed manifest");

    let single = quire()
        .args(["--diagnostics-format", "json", "validate"])
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(&malformed)
        .output()
        .expect("validate with only the malformed root");
    assert_eq!(single.status.code(), Some(3));
    assert!(single.stdout.is_empty());
    let single: serde_json::Value =
        serde_json::from_slice(&single.stderr).expect("JSON refusal for malformed manifest");
    assert_eq!(single["kind"], "QuireError");
    let message = single["message"].as_str().expect("refusal message");
    assert!(message.contains("ManifestError"), "{message}");
    assert!(
        message.contains(&manifest.display().to_string()),
        "{message}"
    );

    let valid = validate_module();
    for roots in [
        &[&malformed, &valid][..],
        &[&valid, &malformed],
        &[&missing, &valid, &malformed],
    ] {
        let mut command = quire();
        command
            .args(["--diagnostics-format", "json", "validate"])
            .arg(validate_doc("valid-fr.md"));
        for root in roots {
            command.arg("--module").arg(root);
        }
        let output = command.output().expect("validate with mixed module roots");
        let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostics");
        assert!(output.status.success(), "roots {roots:?}: {stderr}");
        assert!(output.stdout.is_empty());
        let records: Vec<serde_json::Value> = stderr
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON diagnostic"))
            .collect();
        assert_eq!(records.len(), roots.len() - 1, "roots {roots:?}: {stderr}");
        assert!(
            records.iter().any(|record| {
                record["kind"] == "ModuleLoadFailure" && record["message"] == message
            }),
            "malformed root was not diagnosed: {stderr}"
        );
        if roots.contains(&&missing) {
            let path = missing.join("manifest.yaml").display().to_string();
            assert!(
                records.iter().any(|record| {
                    record["kind"] == "ModuleLoadFailure"
                        && record["message"].as_str().is_some_and(|message| {
                            message.contains("manifest.yaml not found") && message.contains(&path)
                        })
                }),
                "missing root was not diagnosed alongside the malformed root: {stderr}"
            );
        }
    }
}

// FR-004-AC-2: a broken document exits 1 with a line-numbered
// diagnostic naming the failing section/assert.
#[trace("FR-004-AC-2")]
#[test]
fn it_048_broken_markdown_exits_1_with_line_numbered_diagnostic() {
    quire()
        .arg("validate")
        .arg(validate_doc("broken-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::is_match(r"line \d+")
                .unwrap()
                .and(predicate::str::contains("FR")),
        );
}

// quire-cli#65: JSON diagnostics expose validation facts and the
// corrective move as fields. Consumers must not have to regex `message` to
// locate or act on a finding; the human message remains present for backwards
// compatibility.
#[test]
fn it_136_json_validation_error_is_locatable_and_actionable() {
    let output = quire()
        .arg("--diagnostics-format")
        .arg("json")
        .arg("validate")
        .arg(validate_doc("broken-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("run quire validate");

    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
    let finding = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|record| {
            record["kind"] == "ValidationError"
                && record["reason"] == "assert"
                && record["line"].is_number()
        })
        .unwrap_or_else(|| panic!("no structured assert finding in: {stderr}"));

    assert_eq!(finding["severity"], "error");
    assert_eq!(
        finding["path"],
        validate_doc("broken-fr.md").display().to_string()
    );
    assert!(finding["message"]
        .as_str()
        .is_some_and(|value| value.contains("[assert]")));
    assert!(finding["subject"]
        .as_str()
        .is_some_and(|value| !value.trim().is_empty()));
    assert!(finding["change_target"]
        .as_str()
        .is_some_and(|value| value.ends_with(&format!(":{}", finding["line"]))));
    assert!(finding["remedy"]
        .as_str()
        .is_some_and(|value| !value.trim().is_empty()));
    assert!(finding.get("next_diagnostic_step").is_none());
}

// FR-004-AC-3: `--archetype` overrides frontmatter resolution.
// The document has no `type`, so default resolution fails; the
// override lets it resolve to FR and validate clean.
#[trace("FR-004-AC-3")]
#[test]
fn it_049_archetype_flag_overrides_frontmatter_resolution() {
    // Without override → resolution fails (no type).
    quire()
        .arg("validate")
        .arg(validate_doc("override-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3);

    // With override → resolves to FR, validates clean.
    quire()
        .arg("validate")
        .arg(validate_doc("override-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .arg("--archetype")
        .arg("FR")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

// FR-004-AC-6, FR-007-AC-3: an unknown `--archetype` → exit 1 with
// `UnknownArchetype` on stderr (re-pointed off the removed `--json` mode).
#[trace("FR-004-AC-6", "FR-007-AC-3")]
#[test]
fn it_050_unknown_archetype_reports_unknown() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .arg("--archetype")
        .arg("NONEXISTENT")
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("UnknownArchetype"));
}

// An invalid module semantic block must be surfaced before a document's
// unknown type can hide the more useful module-load failure.
#[trace("FR-004-AC-25")]
#[test]
fn semantic_module_failure_is_reported_before_unknown_document_type() {
    let temp = tempdir().expect("temp dir");
    let module = temp.path().join("module");
    let schemas = module.join("schemas");
    fs::create_dir_all(&schemas).expect("schema dir");

    let manifest =
        fs::read_to_string(validate_module().join("manifest.yaml")).expect("fixture manifest");
    fs::write(
        module.join("manifest.yaml"),
        format!("{manifest}  foo: true\n"),
    )
    .expect("manifest with unknown semantic key");
    fs::copy(
        validate_module().join("schemas/fr-frontmatter.schema.json"),
        schemas.join("fr-frontmatter.schema.json"),
    )
    .expect("frontmatter schema");

    let document = temp.path().join("ADR-001.md");
    fs::write(
        &document,
        "---\nid: ADR-001\ntype: ADR\n---\n# ADR-001\n\nDecision.\n",
    )
    .expect("unknown-type document");

    let load_modes = [
        ("--module", module.as_path()),
        ("--scope", module.as_path()),
        ("--scope", temp.path()),
    ];
    for (load_mode, load_path) in load_modes {
        let output = quire()
            .arg("validate")
            .arg(&document)
            .arg(load_mode)
            .arg(load_path)
            .output()
            .expect("run quire validate");
        assert_eq!(output.status.code(), Some(3));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
        assert!(
            stderr.contains("semantic.unknown-key")
                && stderr.contains("foo")
                && stderr.contains("manifest.yaml"),
            "{load_mode}: {stderr}"
        );
        assert!(
            !stderr.contains("unknown type 'ADR'"),
            "the module failure should be surfaced before document validation: {stderr}"
        );
    }
}

// FR-010-AC-1: placeholder-only Specification → reason
// `placeholder`.
#[trace("FR-010-AC-1")]
#[test]
fn it_051_placeholder_section_reports_placeholder() {
    quire()
        .arg("validate")
        .arg(validate_doc("placeholder-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("placeholder"));
}

// FR-010-AC-2: a missing required section → reason `missing`,
// naming the offending section.
#[trace("FR-010-AC-2")]
#[test]
fn it_052_missing_section_reports_missing() {
    quire()
        .arg("validate")
        .arg(validate_doc("missing-section-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("missing").and(predicate::str::contains("Specification")));
}

// FR-010-AC-3: an Acceptance Criteria table with wrong columns
// (and zero conforming rows) → reason `assert`.
#[trace("FR-010-AC-3")]
#[test]
fn it_053_bad_table_reports_assert() {
    quire()
        .arg("validate")
        .arg(validate_doc("broken-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("assert"));
}

// FR-010-AC-5: structural failure → empty stdout, non-empty stderr
// carrying the quire-rs diagnostics.
#[trace("FR-010-AC-5")]
#[test]
fn it_054_structural_failure_empty_stdout_nonempty_stderr() {
    quire()
        .arg("validate")
        .arg(validate_doc("placeholder-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty().not());
}

// FR-004-AC-1, FR-006: `validate` writes nothing to stdout on
// success.
#[trace("FR-004-AC-1")]
#[test]
fn it_021_valid_markdown_writes_nothing_to_stdout() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

// ----------------------------------------------------------------------
// FR-004 archetype-resolution failure paths + path-safety arg label.
// ----------------------------------------------------------------------

// FR-004-AC-4: a document with no frontmatter and no `--archetype`
// exits 1; stderr names the missing frontmatter / `--archetype` remedy;
// empty stdout.
#[trace("FR-004-AC-4")]
#[test]
fn it_056_no_frontmatter_names_archetype_remedy() {
    quire()
        .arg("validate")
        .arg(validate_doc("no-frontmatter.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("frontmatter").and(predicate::str::contains("--archetype")),
        );
}

// FR-004-AC-5: frontmatter present but no string `type` and no
// `--archetype` exits 1; the diagnostic names `type` / `--archetype` and
// rides the `frontmatter` reason vocabulary.
#[trace("FR-004-AC-5")]
#[test]
fn it_057_no_type_names_archetype() {
    quire()
        .arg("validate")
        .arg(validate_doc("no-type.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("type")
                .and(predicate::str::contains("--archetype"))
                .and(predicate::str::contains("frontmatter")),
        );
}

// FR-004-AC-7: the path-safety diagnostic names the offending
// arg label, here `--module`.
#[trace("FR-004-AC-7")]
#[test]
fn it_058_path_safety_diagnostic_names_arg_label() {
    // Module arg violation names `--module`.
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg("../nope")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("--module"));
}

// FR-004-AC-8: `validate - --module $ISO` reads the document from
// stdin (path-safety-exempt) and still validates structurally.
#[trace("FR-004-AC-8")]
#[test]
fn it_059_stdin_dash_is_path_safety_exempt_and_validated() {
    use std::io::Write;

    let valid = std::fs::read(validate_doc("valid-fr.md")).unwrap();
    let mut cmd = quire();
    cmd.arg("validate")
        .arg("-")
        .arg("--module")
        .arg(validate_module());
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&valid).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stdin validate should succeed");
    assert!(out.stdout.is_empty(), "no stdout on success");
}

// FR-004-AC-19: a relative document path resolves under --scope and
// validates against the module that scope carries, with no --module argument —
// so CI/agents can validate touched artifacts without passing a module per
// file. Two things this case is NOT: it passes a plain path, never a glob
// (the glob tests cover expansion), and the fixture root holds `manifest.yaml`,
// so this is the exact-module branch — search-root discovery is another test's.
#[trace("FR-004-AC-19")]
#[test]
fn it_101_scoped_relative_path_validates_without_module() {
    quire()
        .arg("validate")
        .arg("docs/valid-fr.md")
        .arg("--scope")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());
}

// FR-004-AC-20: a relative glob expands under --scope and a matching
// non-conformant document exits 1 with a line-numbered diagnostic naming it.
#[trace("FR-004-AC-20")]
#[test]
fn it_102_scope_glob_surfaces_invalid_document() {
    quire()
        .arg("validate")
        .arg("docs/broken-*.md")
        .arg("--scope")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("broken-fr.md")
                .and(predicate::str::contains("line"))
                .and(predicate::str::contains("FR")),
        );
}

// FR-004-AC-14: the quoin-absent path — scoped validation with zero
// discoverable modules and no `quoin` on PATH exits 1 with an actionable
// diagnostic naming `quoin module ensure-defaults`; stdout stays empty. HOME
// is pointed at an empty dir so the default install root resolves to a missing
// path, isolating the test from the host's real ~/.ix.
#[trace("FR-004-AC-14")]
#[test]
fn it_082_scoped_no_modules_without_quoin_reports_actionable_error() {
    let base = std::env::temp_dir().join(format!("quire-cli-it082-{}", std::process::id()));
    let empty_home = base.join("home");
    let empty_bin = base.join("bin");
    let scope = base.join("scope");
    for dir in [&empty_home, &empty_bin, &scope] {
        std::fs::create_dir_all(dir).expect("mkdir test dir");
    }

    quire()
        .env_clear()
        .env("HOME", &empty_home) // default_module_root -> empty_home/.ix/... (missing)
        .env("PATH", &empty_bin) // no `quoin` discoverable on PATH
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--scope")
        .arg(&scope)
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("quoin module ensure-defaults"));

    let _ = std::fs::remove_dir_all(&base);
}

// ----------------------------------------------------------------------
// Composed type+object validation + --strict (FR-004-AC-10..12,
// FR-032-AC-12 upstream). The doc is FR-conformant but declares an
// unresolvable frontmatter `object:`, which quire-rs surfaces as an
// advisory WARNING (not an error).
// ----------------------------------------------------------------------

// FR-004-AC-10: an unknown `object:` warns. Without --strict,
// exit 0, empty stdout; stderr carries a `warning:`-prefixed line naming
// the unknown object, distinct from any error.
#[trace("FR-004-AC-10")]
#[test]
fn it_073_unknown_object_warns_exit_0_without_strict() {
    quire()
        .arg("validate")
        .arg(validate_doc("unknown-object-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("warning:")
                .and(predicate::str::contains("totally-unknown"))
                .and(predicate::str::contains("unknown-object-type"))
                // No error-severity vocabulary leaked.
                .and(predicate::str::contains("ValidationError").not()),
        );
}

// FR-004-AC-11: --strict escalates the warning to exit 1; the
// warning still prints; empty stdout. A clean doc still exits 0 under
// --strict (no warnings → no escalation).
#[trace("FR-004-AC-11")]
#[test]
fn it_074_strict_escalates_warning_to_exit_1() {
    quire()
        .arg("validate")
        .arg(validate_doc("unknown-object-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .arg("--strict")
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("warning:").and(predicate::str::contains("totally-unknown")),
        );

    // A warning-free, conformant document still exits 0 under --strict.
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .arg("--strict")
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());
}

// FR-004-AC-12: under --diagnostics-format json, the warning is a
// distinct JSON object carrying `severity: "warning"` and a warning
// `kind`, separable from an error object.
#[trace("FR-004-AC-12")]
#[test]
fn it_075_json_warning_has_distinct_severity() {
    quire()
        .arg("--diagnostics-format")
        .arg("json")
        .arg("validate")
        .arg(validate_doc("unknown-object-fr.md"))
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("\"severity\":\"warning\"")
                .and(predicate::str::contains("\"kind\":\"ValidationWarning\""))
                .and(predicate::str::contains("totally-unknown")),
        );
}

// ----------------------------------------------------------------------
// EARS requirement-grammar surfacing (quire-rs FR-042). The EARS module is
// built in a tempdir (`common::ears_module`): FR bound to `iso-spec-core`.
// ----------------------------------------------------------------------

// FR-004-AC-21, FR-004-AC-15: a structurally-valid FR carrying EARS
// violations exits 0 (grammar findings are advisory) and surfaces them as
// warnings under their `[ears:<check>]` labels; --summary prints the doc-level
// conformance + per-check histogram on stderr, stdout stays empty.
#[trace("FR-004-AC-21", "FR-004-AC-15")]
#[test]
fn it_105_ears_grammar_warnings_are_advisory_and_summarized() {
    let tmp = tempfile::tempdir().unwrap();
    quire()
        .arg("validate")
        .arg(validate_doc("ears-warn-fr.md"))
        .arg("--module")
        .arg(ears_module(tmp.path()))
        .arg("--summary")
        .assert()
        .success()
        // CR-012: the grammar census is a result (stdout); the findings it
        // summarizes are diagnostics (stderr).
        .stdout(
            predicate::str::contains("docs grammar-clean")
                .and(predicate::str::contains("vague-response=1")),
        )
        .stderr(
            predicate::str::contains("[ears:vague-response]")
                .and(predicate::str::contains("[ears:non-canonical-trigger]")),
        );
}

// FR-004-AC-22: --strict escalates the advisory EARS warnings to a
// failing exit code — the per-repo promotion lever: a converted repo flips
// EARS to blocking in CI. The same document exits 0 without it.
#[trace("FR-004-AC-22")]
#[test]
fn it_106_ears_grammar_warnings_fail_under_strict() {
    let tmp = tempfile::tempdir().unwrap();
    quire()
        .arg("validate")
        .arg(validate_doc("ears-warn-fr.md"))
        .arg("--module")
        .arg(ears_module(tmp.path()))
        .arg("--strict")
        .assert()
        .failure()
        .code(3);
}

// FR-004-AC-19 (CR-011, #63): `--scope` decides where a relative glob
// resolves, and `--module` does NOT change that.
//
// This gated on `args.module.is_none()`, so passing `--module` silently moved
// resolution to the process cwd. Run from a repository root against a corpus
// elsewhere, `validate` reported **failures belonging to the caller's own
// repo** — exit 1, plausible diagnostics, wrong tree, nothing saying so. The
// two invocations below must agree; before the fix the second one read
// whatever `spec/` happened to sit in the cwd.
#[trace("FR-004-AC-19", "FR-004-AC-23", "FR-018-AC-5")]
#[test]
fn it_121_module_does_not_move_glob_resolution_off_scope() {
    let expected = quire()
        .arg("validate")
        .arg("docs/valid-fr.md")
        .arg("--scope")
        .arg(validate_module())
        .assert()
        .success();
    let without = String::from_utf8_lossy(&expected.get_output().stderr).to_string();

    // Same scope, same document, now with the module pinned explicitly.
    let with_module = quire()
        .arg("validate")
        .arg("docs/valid-fr.md")
        .arg("--scope")
        .arg(validate_module())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success();
    let with = String::from_utf8_lossy(&with_module.get_output().stderr).to_string();

    assert_eq!(
        without, with,
        "--module must not change which documents --scope selects"
    );
}

// FR-004-AC-20 (CR-011, #63): the glob form of the same guard, run
// with the process cwd deliberately elsewhere.
//
// A glob is the case that bit: `--scope <corpus> --module <m> "docs/*.md"`
// expanded against the cwd, so the run graded a repository nobody named.
#[trace("FR-004-AC-20", "FR-004-AC-23")]
#[test]
fn it_122_scoped_glob_ignores_the_process_directory() {
    let elsewhere = tempfile::tempdir().expect("temp cwd");
    std::fs::create_dir_all(elsewhere.path().join("docs")).expect("decoy docs dir");
    // A decoy the run must NOT read: if resolution slips to the cwd, this
    // invalid document is what gets validated and the assertion below fails.
    std::fs::write(
        elsewhere.path().join("docs").join("valid-fr.md"),
        "---\ntype: FR\n---\n\n# not the corpus\n",
    )
    .expect("decoy document");

    quire()
        .current_dir(elsewhere.path())
        .arg("validate")
        .arg("docs/valid-fr.md")
        .arg("--scope")
        .arg(validate_module())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stderr(predicate::str::is_empty());
}

// FR-004-AC-24: named files from a repository choose that repository as the
// default scope even when the caller is in an unrelated workspace.
#[trace("FR-004-AC-24")]
#[test]
fn named_document_uses_its_bounded_parent_as_default_scope() {
    use std::fs;

    let temp = tempfile::tempdir().expect("temporary test directory");
    let workspace = temp.path().join("workspace");
    let repo = workspace.join("project");
    fs::create_dir_all(&repo).expect("create repo");
    fs::create_dir_all(workspace.join("empty-home/.ix/filament/modules"))
        .expect("create empty default module root");
    fs::create_dir_all(workspace.join("empty-bin")).expect("create empty bin");
    fs::write(
        workspace.join("manifest.yaml"),
        "name: unrelated-workspace-module\nversion: 0.1.0\ndescription: decoy\nartifact_types:\n  - name: Other\n",
    )
    .expect("write unrelated workspace module");
    let module = validate_module();
    copy_module_tree(&module, &repo);
    let document = repo.join("valid-fr.md");
    fs::copy(validate_doc("valid-fr.md"), &document).expect("copy valid document");
    let output = quire()
        .current_dir(&workspace)
        .env_clear()
        .env("HOME", workspace.join("empty-home"))
        .env("PATH", workspace.join("empty-bin"))
        .arg("validate")
        .arg(&document)
        .output()
        .expect("run named-document validation");

    assert!(
        output.status.success(),
        "validation should use the named document's bounded parent as scope; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "success emits no stdout");
    assert!(
        output.stderr.is_empty(),
        "valid document emits no stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

// FR-004-AC-24: repository inference uses the actual Git root, and ignored
// nested worktrees do not add duplicate modules to the discovery walk.
#[trace("FR-004-AC-24")]
#[test]
fn named_document_uses_git_root_and_skips_ignored_nested_worktrees() {
    use std::fs;
    use std::process::Command;

    let temp = tempfile::tempdir().expect("temporary test directory");
    let workspace = temp.path().join("workspace");
    let repo = workspace.join("project");
    let module_root = repo.join(".ix/modules/primary");
    fs::create_dir_all(&module_root).expect("create module root");
    fs::create_dir_all(repo.join("spec")).expect("create document directory");
    fs::create_dir_all(workspace.join("empty-home/.ix/filament/modules"))
        .expect("create empty default module root");
    fs::write(repo.join(".gitignore"), ".worktrees/\n").expect("ignore nested worktrees");
    fs::write(
        workspace.join("manifest.yaml"),
        "name: unrelated-workspace-module\nversion: 0.1.0\ndescription: decoy\nartifact_types:\n  - name: Other\n",
    )
    .expect("write unrelated workspace module");
    let git_init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&repo)
        .status()
        .expect("initialize test repository");
    assert!(git_init.success(), "git init succeeds");

    let module = validate_module();
    copy_module_tree(&module, &module_root);
    let ignored_module = repo.join(".worktrees/decoy/primary");
    copy_module_tree(&module, &ignored_module);
    let document = repo.join("spec/valid-fr.md");
    fs::copy(validate_doc("valid-fr.md"), &document).expect("copy valid document");

    let output = quire()
        .current_dir(&workspace)
        .env_clear()
        .env("HOME", workspace.join("empty-home"))
        .env("PATH", std::env::var_os("PATH").expect("test PATH"))
        .arg("validate")
        .arg(&document)
        .output()
        .expect("run named-document validation");

    assert!(
        output.status.success(),
        "validation should use the Git root and ignore its nested worktree; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "success emits no stdout");
    assert!(
        output.stderr.is_empty(),
        "ignored worktree discovery should not add diagnostics: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn copy_module_tree(source: &std::path::Path, destination: &std::path::Path) {
    use std::fs;

    fs::create_dir_all(destination).expect("create copied module");
    for entry in fs::read_dir(source).expect("read module fixture") {
        let entry = entry.expect("module fixture entry");
        let target = destination.join(entry.file_name());
        if entry.file_type().expect("fixture entry type").is_dir() {
            fs::create_dir_all(&target).expect("create fixture subdirectory");
            for child in fs::read_dir(entry.path()).expect("read fixture subdirectory") {
                let child = child.expect("fixture child");
                fs::copy(child.path(), target.join(child.file_name())).expect("copy fixture file");
            }
        } else {
            fs::copy(entry.path(), target).expect("copy fixture file");
        }
    }
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn an_accepted_broken_document_fails_the_validation_check() {
    common::fault_check::require_failure(
        "it_048_broken_markdown_exits_1_with_line_numbered_diagnostic",
        "Unexpected success",
        r#"[ "$1" = validate ] || exec "$REAL" "$@"
"$REAL" "$@" >/dev/null 2>&1
exit 0"#,
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_validate");
}
