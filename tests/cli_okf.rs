//! `validate --okf` ITs — permissive OKF bundle posture.
//!
//! `type` is required in BOTH postures, but under `--okf` unknown types,
//! broken `ix://` links, and `index.md` completeness gaps degrade to
//! warnings (exit 0) instead of errors. Bundles are built in a tempdir and
//! validated against the existing `validate-mod` module.

mod common;

use ix_trace_rs::trace;
use std::fs;

use assert_cmd::prelude::*;
use predicates::prelude::*;
use tempfile::TempDir;

use common::{quire, validate_module};

fn bundle(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (rel, body) in files {
        let path = dir.path().join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }
    dir
}

// FR-014-AC-1, FR-014-AC-8, FR-003-AC-5: `type` stays required under
// OKF — an untyped document is a hard error carrying the shared
// `[frontmatter]` vocabulary.
#[trace("FR-014-AC-1", "FR-014-AC-8", "FR-003-AC-5")]
#[test]
fn okf_untyped_document_is_error() {
    let dir = bundle(&[("NOTE-001.md", "---\nid: NOTE-001\n---\n# note\nbody\n")]);
    quire()
        .arg("validate")
        .arg("--okf")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("type").and(predicate::str::contains("[frontmatter]")));
}

// FR-014-AC-2, FR-014-AC-3: an unknown type and a dangling `ix://`
// link are tolerated as warnings (exit 0).
#[trace("FR-014-AC-2", "FR-014-AC-3")]
#[test]
fn okf_tolerates_unknown_type_and_broken_link() {
    let dir = bundle(&[(
        "X-1.md",
        "---\nid: X-1\ntype: weird\n---\n# x\nsee [missing](ix://o/r/MISSING)\n",
    )]);
    quire()
        .arg("validate")
        .arg("--okf")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("[unknown-type]")
                .and(predicate::str::contains("[dangling-reference]")),
        );
}

// FR-014-AC-4, FR-014-AC-5: an `index.md` missing a sibling artifact
// warns under OKF (exit 0).
#[trace("FR-014-AC-4", "FR-014-AC-5")]
#[test]
fn okf_index_incompleteness_warns() {
    let dir = bundle(&[
        ("X-1.md", "---\nid: X-1\ntype: weird\n---\n# x\nbody\n"),
        ("X-2.md", "---\nid: X-2\ntype: weird\n---\n# x\nbody\n"),
        (
            "index.md",
            "---\ntype: index\n---\n# Root\n\n## Contents\n\n* [X-1](./X-1.md)\n",
        ),
    ]);
    quire()
        .arg("validate")
        .arg("--okf")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success()
        .stderr(
            predicate::str::contains("[index-incomplete]").and(predicate::str::contains("X-2")),
        );
}

// FR-014-AC-6: with no positional, `--okf` validates the document
// root `<scope>/spec` (CR-045) — never the scope itself, which was the
// repo-wide crawl.
#[trace("FR-014-AC-6")]
#[test]
fn okf_defaults_to_scope_spec_directory() {
    let dir = bundle(&[
        ("spec/X-1.md", "---\nid: X-1\ntype: weird\n---\n# x\nbody\n"),
        // An untyped stray at the repo root would be a hard error if it
        // were visited; bounded to spec/, it never is.
        ("NOTE-1.md", "---\nid: NOTE-1\n---\n# note\nbody\n"),
    ]);
    quire()
        .arg("validate")
        .arg("--okf")
        .arg("--scope")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .success();
}

// FR-014-AC-6: a scope with no `spec/` is a named error, never a
// silent fallback to walking the scope (CR-045).
#[trace("FR-014-AC-6")]
#[test]
fn okf_missing_spec_root_is_a_named_error() {
    let dir = bundle(&[("X-1.md", "---\nid: X-1\ntype: weird\n---\n# x\nbody\n")]);
    // The interpolated path, not `contains("spec")`: the module-discovery
    // refusal names `spec-artifacts-process` and would satisfy the weaker
    // assertion (agent-ix/quire-cli#31).
    let expected = dir.path().join("spec").display().to_string();
    quire()
        .arg("validate")
        .arg("--okf")
        .arg("--scope")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .assert()
        .failure()
        .stderr(predicate::str::contains(expected));
}

// (agent-ix/quire-rs#110): a non-fatal bundle warning is emitted as a
// WARNING in the machine surface. Every `report.warnings` entry used to go
// through the error diagnostic path, which hardcoded `"severity": "error"` — so under
// `--diagnostics json` the severity contradicted the exit code, which was
// correctly 0. The frontmatter-less file is the CR-048 warning that made this
// visible, and the engine now distinguishes its two flavors by machine reason
// (quire-rs CR-051).
#[trace("FR-014-AC-6")]
#[test]
fn it088_bundle_warnings_are_emitted_as_warnings_in_json() {
    let dir = bundle(&[
        (
            "spec/FR-001.md",
            "---\nid: FR-001\ntype: FR\n---\n# FR-001\nbody\n",
        ),
        // No frontmatter block at all.
        ("spec/draft.md", "# draft\n\nno front block.\n"),
        // A complete fence block that is not a YAML mapping.
        ("spec/listy.md", "---\n- a\n- b\n---\n# listy\nbody\n"),
    ]);

    let out = quire()
        .arg("--diagnostics-format")
        .arg("json")
        .arg("validate")
        .arg("--okf")
        .arg("--scope")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("run");

    // Warnings never move the exit code.
    assert!(
        out.status.success(),
        "frontmatter-less files are warnings, not errors: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<serde_json::Value> = err
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();

    let warning_for = |needle: &str| {
        lines
            .iter()
            .find(|l| l["message"].as_str().is_some_and(|m| m.contains(needle)))
    };

    let absent = warning_for("draft.md").expect("the no-frontmatter warning");
    assert_eq!(
        absent["severity"], "warning",
        "a warning must not be emitted with error severity: {absent}"
    );
    assert_eq!(absent["kind"], "ValidationWarning");
    assert!(
        absent["message"]
            .as_str()
            .unwrap()
            .contains("[no-frontmatter]"),
        "carries the machine reason: {absent}"
    );

    // The two flavors are distinguishable in the machine surface
    // (quire-rs CR-051) — before it, both read `[no-frontmatter]`.
    let malformed = warning_for("listy.md").expect("the malformed-frontmatter warning");
    assert_eq!(malformed["severity"], "warning");
    assert!(
        malformed["message"]
            .as_str()
            .unwrap()
            .contains("[malformed-frontmatter]"),
        "the malformed flavor carries its own reason: {malformed}"
    );
}

// FR-014-AC-3, FR-014-AC-10 (PLAT-1300, quire-rs FR-076): `--okf` declares the repo's bundle
// package from the scope's `origin` remote, so a cross-repo
// `ix://<other-org>/<other-repo>/ID` target is not dangling while a miss
// under the repo's own authority still is.
#[trace("FR-014-AC-3", "FR-014-AC-10")]
#[test]
fn it178_okf_declares_repo_package_so_cross_repo_targets_are_not_dangling() {
    let dir = bundle(&[(
        "spec/X-1.md",
        "---\nid: X-1\ntype: weird\n---\n# x\n\
         cross [other](ix://other-org/other-repo/FR-9) \
         own [missing](ix://acme/widgets/MISSING)\n",
    )]);
    for args in [
        &["init", "-q"][..],
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widgets.git",
        ][..],
    ] {
        std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .expect("git")
            .success()
            .then_some(())
            .expect("git setup");
    }

    let out = quire()
        .arg("validate")
        .arg("--okf")
        .arg("--scope")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("run");

    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "dangling is a warning: {err}");
    assert!(
        !err.contains("'FR-9'"),
        "cross-repo target must not be reported: {err}"
    );
    assert!(
        err.contains("dangling reference 'MISSING'"),
        "in-repo miss stays dangling: {err}"
    );
}

// FR-014-AC-10 (PLAT-1300): the declared package is the bundle's own
// checkout, not the caller's cwd: a positional bundle with its own origin,
// validated from a different directory, still warns on its own-authority miss
// and skips a foreign one.
#[trace("FR-014-AC-10")]
#[test]
fn it179_positional_bundle_uses_its_own_checkout_identity() {
    let dir = bundle(&[(
        "X-1.md",
        "---\nid: X-1\ntype: weird\n---\n# x\n\
         cross [other](ix://other-org/other-repo/FR-9) \
         own [missing](ix://acme/widgets/MISSING)\n",
    )]);
    for args in [
        &["init", "-q"][..],
        &["remote", "add", "origin", "git@github.com:Acme/Widgets.git"][..],
    ] {
        std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .expect("git")
            .success()
            .then_some(())
            .expect("git setup");
    }
    let elsewhere = tempfile::tempdir().expect("tempdir");

    let out = quire()
        .current_dir(elsewhere.path())
        .arg("validate")
        .arg("--okf")
        .arg(dir.path())
        .arg("--module")
        .arg(validate_module())
        .output()
        .expect("run");

    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "dangling is a warning: {err}");
    assert!(
        !err.contains("'FR-9'"),
        "foreign target must be skipped: {err}"
    );
    assert!(
        err.contains("dangling reference 'MISSING'"),
        "own-authority miss still warns: {err}"
    );
}

fn okf_edge_module() -> std::path::PathBuf {
    common::fixture_root().join("okf-edge-mod")
}

/// A note document with the given `object:` and `mitigates` targets.
fn note_doc(id: &str, object: &str, mitigates: &[&str]) -> String {
    let edges: String = mitigates
        .iter()
        .map(|t| format!("- target: {t}\n  type: mitigates\n"))
        .collect();
    let relationships = if edges.is_empty() {
        String::new()
    } else {
        format!("relationships:\n{edges}")
    };
    format!("---\nid: {id}\ntype: note\nobject: {object}\n{relationships}---\n# {id}\nbody\n")
}

/// A bundle that is otherwise Strict-conformant: a root index listing every
/// document, each a registered `note`.
fn strict_bundle(docs: &[(&str, String)]) -> TempDir {
    let listing: String = docs
        .iter()
        .map(|(name, _)| format!("* [{name}](./{name}.md)\n"))
        .collect();
    let mut files: Vec<(String, String)> = vec![(
        "index.md".into(),
        format!("---\ntype: index\nokf_version: \"0.1\"\n---\n# Root\n\n## Contents\n\n{listing}"),
    )];
    for (name, body) in docs {
        files.push((format!("{name}.md"), body.clone()));
    }
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    bundle(&refs)
}

fn set_origin(dir: &TempDir, url: &str) {
    for args in [&["init", "-q"][..], &["remote", "add", "origin", url][..]] {
        std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .expect("git")
            .success()
            .then_some(())
            .expect("git setup");
    }
}

fn okf(dir: &TempDir, strict: bool) -> assert_cmd::assert::Assert {
    let mut cmd = quire();
    cmd.arg("validate").arg("--okf");
    if strict {
        cmd.arg("--strict");
    }
    cmd.arg(dir.path())
        .arg("--module")
        .arg(okf_edge_module())
        .assert()
}

const ORIGIN: &str = "https://github.com/acme/widgets.git";

// FR-014-AC-11: under `--okf --strict` a dangling `mitigates` bare-id
// target exits 3 and stderr carries the source path, edge type and id. The
// bundle is otherwise conformant: with the target present it exits 0, so the
// dangling edge alone is what fails.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_dangling_mitigates_exits_3_with_located_message() {
    let ok = strict_bundle(&[
        ("a", note_doc("A-1", "control", &["HZ-1"])),
        ("hz", note_doc("HZ-1", "hazard", &[])),
    ]);
    okf(&ok, true).success();

    let dir = strict_bundle(&[("a", note_doc("A-1", "control", &["HZ-9"]))]);
    okf(&dir, true).failure().code(3).stderr(predicate::str::contains(
        "a.md: dangling reference 'HZ-9' (edge 'mitigates') has no target in the bundle [dangling-reference]",
    ));
    okf(&dir, false).success();
}

// FR-014-AC-11: a miss under the bundle's own `ix://` authority exits 3.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_own_authority_miss_exits_3() {
    let dir = strict_bundle(&[("a", note_doc("A-1", "control", &["ix://acme/widgets/HZ-9"]))]);
    set_origin(&dir, ORIGIN);
    okf(&dir, true)
        .failure()
        .code(3)
        .stderr(predicate::str::contains(
            "dangling reference 'HZ-9' (edge 'mitigates')",
        ));
}

// FR-014-AC-11: a foreign-authority target is skipped, so an
// otherwise conformant bundle exits 0.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_foreign_authority_target_exits_0() {
    let dir = strict_bundle(&[("a", note_doc("A-1", "control", &["ix://other/repo/HZ-9"]))]);
    set_origin(&dir, ORIGIN);
    okf(&dir, true).success();
}

// FR-014-AC-11: with no package declared every miss is dangling.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_miss_with_no_package_declared_exits_3() {
    let dir = strict_bundle(&[("a", note_doc("A-1", "control", &["ix://other/repo/HZ-9"]))]);
    okf(&dir, true)
        .failure()
        .code(3)
        .stderr(predicate::str::contains("dangling reference 'HZ-9'"));
}

// FR-014-AC-11: a two-segment `ix://<org>/<id>` link to an absent id
// is dangling even when a package is declared.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_two_segment_link_to_absent_id_exits_3() {
    let dir = strict_bundle(&[("a", note_doc("A-1", "control", &["ix://acme/HZ-9"]))]);
    set_origin(&dir, ORIGIN);
    okf(&dir, true)
        .failure()
        .code(3)
        .stderr(predicate::str::contains("dangling reference 'HZ-9'"));
}

// FR-014-AC-11: a bundle with no findings exits 0 under `--strict`.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_finding_free_bundle_exits_0() {
    let dir = strict_bundle(&[
        ("a", note_doc("A-1", "control", &["HZ-1"])),
        ("hz", note_doc("HZ-1", "hazard", &[])),
    ]);
    okf(&dir, true).success().stderr(predicate::str::is_empty());
}

// FR-014-AC-11: a finding that stays a warning under Strict (the
// FR-040-AC-10 disallowed-edge-target check) exits 3 under `--strict` and is
// a plain warning, exit 0, without it.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_fails_on_warning_only_finding() {
    let dir = strict_bundle(&[
        ("a", note_doc("A-1", "control", &["AS-1"])),
        ("as", note_doc("AS-1", "asset", &[])),
    ]);
    let pred = predicate::str::contains("[disallowed-edge-target]");
    okf(&dir, false).success().stderr(pred.clone());
    okf(&dir, true).failure().code(3).stderr(pred);
}

/// A vault: typed notes in topic folders beside prose notes, one with
/// frontmatter holding neither `type` nor `id` and one with no frontmatter.
fn vault(extra: &[(&str, String)]) -> TempDir {
    let mut files: Vec<(String, String)> = vec![
        (
            "Risks/Controls/a.md".into(),
            note_doc("A-1", "control", &["HZ-1"]),
        ),
        ("Risks/hz.md".into(), note_doc("HZ-1", "hazard", &[])),
        (
            "Meetings/sync.md".into(),
            "---\ntitle: Weekly sync\ntags: [meeting]\n---\n# Weekly sync\n\nSee A-1.\n".into(),
        ),
        ("Home.md".into(), "# Home\n\nWelcome.\n".into()),
    ];
    files.extend(extra.iter().map(|(a, b)| (a.to_string(), b.clone())));
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    bundle(&refs)
}

fn okf_vault(args: &[&std::ffi::OsStr]) -> assert_cmd::assert::Assert {
    let mut cmd = quire();
    cmd.arg("validate").arg("--okf").arg("--strict");
    cmd.args(args)
        .arg("--module")
        .arg(okf_edge_module())
        .assert()
}

// FR-014-AC-18: under `--vault` the typed notes are validated wherever they
// sit and the prose notes are skipped with no finding, so a conformant vault
// passes `--strict`; without `--vault` the note with frontmatter but no
// `type` is the base-contract error. A note with an `id` but no `type`, and a
// present but empty `type`, are still refused, and a frontmatter block that
// is not a mapping still warns.
#[trace("FR-014-AC-18")]
#[test]
fn okf_vault_validates_typed_notes_in_place_and_skips_prose() {
    let dir = vault(&[]);
    okf_vault(&["--vault".as_ref(), dir.path().as_os_str()])
        .success()
        .stderr(predicate::str::is_empty());
    okf_vault(&[dir.path().as_os_str()])
        .failure()
        .code(3)
        .stderr(
            predicate::str::contains("sync.md")
                .and(predicate::str::contains("[frontmatter]"))
                .and(predicate::str::contains("Home.md")),
        );

    let empty_type = vault(&[("Drafts/x.md", "---\nid: X-1\ntype: \"\"\n---\n# x\n".into())]);
    okf_vault(&["--vault".as_ref(), empty_type.path().as_os_str()])
        .failure()
        .code(3)
        .stderr(predicate::str::contains("x.md").and(predicate::str::contains("[frontmatter]")));

    let id_only = vault(&[("Drafts/z.md", "---\nid: Z-1\ntitle: z\n---\n# z\n".into())]);
    okf_vault(&["--vault".as_ref(), id_only.path().as_os_str()])
        .failure()
        .code(3)
        .stderr(predicate::str::contains("z.md").and(predicate::str::contains("[frontmatter]")));

    let malformed = vault(&[("Drafts/y.md", "---\n- a list\n---\n# y\n".into())]);
    okf_vault(&["--vault".as_ref(), malformed.path().as_os_str()])
        .failure()
        .code(3)
        .stderr(
            predicate::str::contains("y.md")
                .and(predicate::str::contains("[malformed-frontmatter]")),
        );
}

// FR-014-AC-19: bare ids resolve across a vault's folders, and a vault with
// no `origin` remote takes its identity from `--repo <ORG/REPO>=<DIR>`,
// which `--vault` reads as the document root with no spec/ folder; a
// dangling bare id fails `--strict`.
#[trace("FR-014-AC-19")]
#[test]
fn okf_vault_resolves_bare_ids_across_folders_and_reads_a_repo_member_in_place() {
    let dir = vault(&[]);
    let member = format!("acme/kb={}", dir.path().display());
    okf_vault(&["--vault".as_ref(), "--repo".as_ref(), member.as_ref()])
        .success()
        .stderr(predicate::str::is_empty());

    okf_vault(&["--repo".as_ref(), member.as_ref()])
        .failure()
        .code(3)
        .stderr(predicate::str::contains("spec"));

    let broken = vault(&[("Risks/Controls/b.md", note_doc("B-1", "control", &["HZ-9"]))]);
    okf_vault(&["--vault".as_ref(), broken.path().as_os_str()])
        .failure()
        .code(3)
        .stderr(predicate::str::contains(
            "dangling reference 'HZ-9' (edge 'mitigates')",
        ));
}

// FR-014-AC-20: with no positional, `--vault` reads `--scope` itself rather
// than `<scope>/spec`; `--vault` without `--okf` is an argv error.
#[trace("FR-014-AC-20")]
#[test]
fn okf_vault_reads_the_scope_in_place_and_requires_okf() {
    let dir = vault(&[]);
    okf_vault(&[
        "--vault".as_ref(),
        "--scope".as_ref(),
        dir.path().as_os_str(),
    ])
    .success()
    .stderr(predicate::str::is_empty());

    quire()
        .arg("validate")
        .arg("--vault")
        .arg(dir.path())
        .arg("--module")
        .arg(okf_edge_module())
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("--okf"));
}

// FR-014-AC-11: a module's required trace target whose archetype no document
// in the bundle has is not a finding when the bundle holds no requirement or
// test document, so a finding-free bundle exits 0 under `--strict`.
#[trace("FR-014-AC-11")]
#[test]
fn okf_strict_passes_a_bundle_without_requirement_documents() {
    let module = bundle(&[(
        "manifest.yaml",
        "name: m\nmanifest_version: 1.0.0\nversion: 0.0.1\nartifact_types:\n\
         - name: FR\n\
         - name: note\n\
         traceability:\n  trace_targets:\n  - name: acceptance-criterion\n\
         \x20   archetype: FR\n    section: Acceptance Criteria\n\
         \x20   id_column: ID\n",
    )]);
    let dir = bundle(&[("N-1.md", "---\nid: N-1\ntype: note\n---\n# N-1\nbody\n")]);
    quire()
        .arg("validate")
        .arg("--okf")
        .arg("--strict")
        .arg(dir.path())
        .arg("--module")
        .arg(module.path())
        .assert()
        .success();
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn an_accepted_untyped_bundle_fails_the_okf_check() {
    common::fault_check::require_failure(
        "okf_untyped_document_is_error",
        "Unexpected success",
        r#"[ "$1 $2" = "validate --okf" ] || exec "$REAL" "$@"
"$REAL" "$@" >/dev/null 2>&1
exit 0"#,
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_okf");
}

#[trace("FR-014-AC-2", "FR-014-AC-11")]
#[test]
fn okf_warns_on_a_type_that_differs_only_in_letter_case() {
    let exact = std::fs::read_to_string(common::validate_doc("valid-fr.md")).expect("fixture");
    let cased = exact.replacen("type: FR", "type: fr", 1);
    assert_ne!(exact, cased, "the fixture has no `type: FR`");
    for (text, warns) in [(&exact, false), (&cased, true)] {
        let dir = bundle(&[("FR-001.md", text)]);
        for (strict, code) in [(false, 0), (true, if warns { 3 } else { 0 })] {
            let mut command = quire();
            command
                .args(["validate", "--okf"])
                .arg(dir.path())
                .arg("--module")
                .arg(validate_module());
            if strict {
                command.arg("--strict");
            }
            let output = command.output().expect("run quire");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(code), "{stderr}");
            assert_eq!(stderr.contains("[unknown-type]"), warns, "{stderr}");
            assert_eq!(stderr.contains("only in letter case"), warns, "{stderr}");
        }
    }
}

// FR-014-AC-21: a bundle without a record is no clean bundle.
#[trace("FR-014-AC-21")]
#[test]
fn a_bundle_without_a_record_says_that_nothing_was_checked() {
    const RECORD: &str = "---\nid: X-1\ntype: weird\n---\n# x\nbody\n";
    const INDEX: &str = "---\ntype: index\nokf_version: \"1.0\"\n---\n# Root\n\n## Contents\n";
    let run = |args: &[&std::ffi::OsStr], strict: bool| {
        let mut command = quire();
        command.args(["validate", "--okf"]).args(args);
        command.arg("--module").arg(validate_module());
        if strict {
            command.arg("--strict");
        }
        let output = command.output().unwrap();
        assert!(output.stdout.is_empty());
        let named = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), named)
    };
    let nothing = "no record was checked [no-record]";
    let vault = std::ffi::OsStr::new("--vault");
    for files in [&[("x.txt", "x")][..], &[("index.md", INDEX)]] {
        let dir = bundle(files);
        for args in [
            vec![dir.path().as_os_str()],
            vec![dir.path().as_os_str(), vault],
        ] {
            let (code, named) = run(&args, false);
            assert_eq!(code, Some(0), "{named}");
            let line = format!("{}: {nothing}", dir.path().display());
            assert!(named.contains(&line), "{named}");
            let (code, named) = run(&args, true);
            assert_eq!(code, Some(3), "{named}");
            assert!(named.contains(&line), "{named}");
        }
    }
    // The bundle with a record does not speak for the one without.
    let (full, empty) = (bundle(&[("X-1.md", RECORD)]), bundle(&[("x.txt", "x")]));
    let (_, named) = run(&[full.path().as_os_str()], false);
    assert!(!named.contains("no-record"), "{named}");
    let both = [full.path().as_os_str(), empty.path().as_os_str()];
    let (_, named) = run(&both, false);
    assert_eq!(named.matches("no-record").count(), 1, "{named}");
    assert!(named.contains(&format!("{}: {nothing}", empty.path().display())));

    let members = bundle(&[("a/spec/X-1.md", RECORD), ("b/spec/x.txt", "x")]);
    let member = |name: &str| format!("--repo=acme/{name}={}", members.path().join(name).display());
    let (a, b) = (member("a"), member("b"));
    let (code, named) = run(&[a.as_ref(), b.as_ref()], false);
    assert_eq!(code, Some(0), "{named}");
    assert_eq!(named.matches("no-record").count(), 1, "{named}");
    assert_eq!(run(&[a.as_ref(), b.as_ref()], true).0, Some(3));
}
