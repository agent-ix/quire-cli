//! Sandbox ITs (path-safety / FR-005).
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol (agent-ix/quire-cli#43).

mod common;

use ix_trace_rs::trace;
use std::io::Write;

use assert_cmd::prelude::*;
use predicates::prelude::*;

use common::{quire, validate_doc, validate_module};

// FR-005-AC-1, StR-003-AC-1, FR-007-AC-2: `--module ../escape` exits 1
// with a path-safety violation.
#[trace("FR-005-AC-1", "FR-007-AC-2")]
#[test]
fn it_005_module_dotdot_rejected() {
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg("foo/../bar")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("PathTraversal"));
}

// FR-005-AC-8, FR-012: the `--out` write-target path-safety survives
// on `edit`. A `..` out path is rejected before any write.
#[trace("FR-005-AC-8")]
#[test]
fn it_022_out_dotdot_rejected() {
    quire()
        .arg("edit")
        .arg(validate_doc("valid-fr.md"))
        .arg("--heading")
        .arg("[FR-001] A valid functional requirement")
        .arg("--content")
        .arg(validate_doc("valid-fr.md"))
        .arg("--out")
        .arg("../escape.md")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("PathTraversal"));
}

// FR-007-AC-3: a `--module` root that holds no manifest (here a symlink to
// /etc) is invalid input. This says nothing about references that leave a
// valid module; those are below.
#[trace("FR-007-AC-3")]
#[cfg(unix)]
#[test]
fn it_006_a_module_root_without_a_manifest_exits_3() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("escape");
    std::os::unix::fs::symlink("/etc", &link).unwrap();

    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(&link)
        .assert()
        .failure()
        .code(3);
}

/// A marker that only the file outside the module holds.
#[cfg(unix)]
const OUTSIDE: &str = "outside-the-module-root";
#[cfg(unix)]
const SCHEMA_REF: &str = "schemas/fr-frontmatter.schema.json";

/// A copy of the valid fixture module under `<tmp>/mod`, and a JSON schema that
/// accepts anything, marked, at `<tmp>/secret.json`, outside the module.
#[cfg(unix)]
fn module_beside_a_secret() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let module = dir.path().join("mod");
    std::fs::create_dir_all(module.join("schemas")).unwrap();
    for file in ["manifest.yaml", SCHEMA_REF] {
        std::fs::copy(validate_module().join(file), module.join(file)).unwrap();
    }
    std::fs::write(
        dir.path().join("secret.json"),
        format!("{{\"description\":\"{OUTSIDE}\"}}"),
    )
    .unwrap();
    dir
}

#[cfg(unix)]
fn point_schema_ref_at(dir: &std::path::Path, reference: &str) {
    let manifest = dir.join("mod/manifest.yaml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    assert!(text.contains(SCHEMA_REF));
    std::fs::write(&manifest, text.replace(SCHEMA_REF, reference)).unwrap();
}

/// `schema FR` and `validate` both refuse the module, name `reference` and
/// print nothing of the outside file.
#[cfg(unix)]
fn assert_module_refused(dir: &std::path::Path, reference: &str) {
    let module = dir.join("mod");
    let schema = quire()
        .args(["schema", "FR", "--module"])
        .arg(&module)
        .output()
        .unwrap();
    let validate = quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(&module)
        .output()
        .unwrap();
    for (command, out) in [("schema", schema), ("validate", validate)] {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stdout.contains(OUTSIDE) && !stderr.contains(OUTSIDE),
            "{command} printed the outside file: {stdout}{stderr}"
        );
        assert!(
            matches!(out.status.code(), Some(2 | 3)),
            "{command} did not refuse the module: {:?} {stderr}",
            out.status.code()
        );
        assert!(
            stderr.contains(reference),
            "{command} does not name {reference}: {stderr}"
        );
    }
}

// Control for the three tests below: a schema that stays inside the module,
// by path or by symlink, is read.
#[trace("FR-005-AC-4")]
#[cfg(unix)]
#[test]
fn a_schema_link_that_stays_inside_the_module_is_read() {
    let dir = module_beside_a_secret();
    let module = dir.path().join("mod");
    std::fs::rename(module.join(SCHEMA_REF), module.join("schemas/real.json")).unwrap();
    std::os::unix::fs::symlink("real.json", module.join(SCHEMA_REF)).unwrap();

    quire()
        .args(["schema", "FR", "--module"])
        .arg(&module)
        .assert()
        .success()
        .stdout(predicate::str::contains("frontmatter"));
    quire()
        .arg("validate")
        .arg(validate_doc("valid-fr.md"))
        .arg("--module")
        .arg(&module)
        .assert()
        .success();
}

#[trace("FR-005-AC-4")]
#[cfg(unix)]
#[test]
fn a_schema_reference_with_dotdot_out_of_the_module_is_refused() {
    let dir = module_beside_a_secret();
    point_schema_ref_at(dir.path(), "../secret.json");
    assert_module_refused(dir.path(), "../secret.json");
}

#[trace("FR-005-AC-4")]
#[cfg(unix)]
#[test]
fn an_absolute_schema_reference_out_of_the_module_is_refused() {
    let dir = module_beside_a_secret();
    let outside = dir.path().join("secret.json");
    let outside = outside.to_str().unwrap();
    point_schema_ref_at(dir.path(), outside);
    assert_module_refused(dir.path(), outside);
}

#[trace("FR-005-AC-4")]
#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_module_is_refused() {
    let dir = module_beside_a_secret();
    let link = dir.path().join("mod").join(SCHEMA_REF);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(dir.path().join("secret.json"), &link).unwrap();
    assert_module_refused(dir.path(), SCHEMA_REF);
}

// FR-005-AC-5: a positional `-` reads the document from stdin; the
// path-safety guard must not gate it. The document still validates
// structurally.
#[trace("FR-005-AC-5")]
#[test]
fn it_023_positional_stdin_bypasses_path_safety() {
    let valid = std::fs::read(validate_doc("valid-fr.md")).unwrap();
    let mut child = quire()
        .arg("validate")
        .arg("-")
        .arg("--module")
        .arg(validate_module())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(&valid).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stdin validate should succeed; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "no stdout on success");
}

#[cfg(unix)]
#[trace("FR-007-AC-2")]
#[test]
fn a_module_path_behind_a_folder_without_permission_exits_2() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir_all(locked.join("module")).unwrap();
    let permissions = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    permissions(0o000);
    let out = quire()
        .args(["schema", "FR", "--module"])
        .arg(locked.join("module"))
        .output()
        .unwrap();
    permissions(0o755);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("module"), "{stderr}");
}

// A `frontmatter_schema_ref` may name a file of another module of the same
// load, and only then.
#[trace("FR-005-AC-4")]
#[cfg(unix)]
#[test]
fn a_frontmatter_schema_of_another_loaded_module_is_used() {
    let dir = module_beside_a_secret();
    let shared = dir.path().join("shared");
    std::fs::create_dir_all(shared.join("schemas")).unwrap();
    std::fs::write(
        shared.join("manifest.yaml"),
        "name: shared\nversion: 0.1.0\n",
    )
    .unwrap();
    std::fs::write(
        shared.join("schemas/front.json"),
        r#"{"type": "object", "required": ["owner"]}"#,
    )
    .unwrap();
    point_schema_ref_at(dir.path(), "../shared/schemas/front.json");
    let validate = |modules: &[&std::path::Path]| {
        let mut command = quire();
        command.arg("validate").arg(validate_doc("valid-fr.md"));
        for module in modules {
            command.arg("--module").arg(module);
        }
        command.assert()
    };

    validate(&[&dir.path().join("mod"), &shared])
        .code(3)
        .stderr(predicate::str::contains("owner"));
    validate(&[&dir.path().join("mod")])
        .failure()
        .stderr(predicate::str::contains("leaves the module root"));
}
