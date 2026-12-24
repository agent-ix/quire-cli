//! A scope that holds an entry named `manifest.yaml` is that one module.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::trace;
use tempfile::TempDir;

/// Make `path` the named kind of entry that is not a readable manifest.
fn make_entry(kind: &str, path: &Path) {
    match kind {
        "directory" => fs::create_dir(path).expect("mkdir"),
        "pipe" => assert!(Command::new("mkfifo")
            .arg(path)
            .status()
            .expect("mkfifo")
            .success()),
        "link to a directory" => symlink(".", path).expect("link"),
        "link to nothing" => symlink("absent", path).expect("link"),
        other => panic!("unknown entry kind {other}"),
    }
}

#[trace("FR-004-AC-29")]
#[test]
fn a_scope_manifest_that_is_not_a_file_is_not_passed_over() {
    let dir = TempDir::new().expect("tempdir");
    // A module that discovery would find, so that a command which passes the
    // scope over succeeds rather than failing for want of any module.
    let modules = dir.path().join("modules");
    let discovered = modules.join("discovered");
    fs::create_dir_all(&discovered).expect("mkdir");
    fs::write(
        discovered.join("manifest.yaml"),
        "name: discovered\nmanifest_version: 1.0.0\nversion: 0.0.1\nartifact_types:\n- name: FR\n",
    )
    .expect("write manifest");

    for (number, kind) in [
        "directory",
        "pipe",
        "link to a directory",
        "link to nothing",
    ]
    .into_iter()
    .enumerate()
    {
        let scope = dir.path().join(format!("scope-{number}"));
        fs::create_dir_all(scope.join("spec")).expect("mkdir");
        fs::write(
            scope.join("spec/FR-001.md"),
            "---\nid: FR-001\ntype: FR\n---\n",
        )
        .expect("write doc");
        make_entry(kind, &scope.join("manifest.yaml"));
        let manifest = scope
            .canonicalize()
            .expect("canonicalize")
            .join("manifest.yaml");

        for command in [
            &["validate", "spec/FR-001.md"][..],
            &["coverage"][..],
            &["properties", "spec/FR-001.md"][..],
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_quire"))
                .args(command)
                .arg("--scope")
                .arg(&scope)
                .env("HOME", dir.path())
                .env("IX_FILAMENT_MODULES_PATH", &modules)
                .env_remove("IX_SCHEMA_PATH")
                .output()
                .expect("run");
            let stderr = String::from_utf8_lossy(&out.stderr);
            let case = format!("{} with a {kind}: {stderr}", command[0]);
            assert_eq!(out.status.code(), Some(3), "{case}");
            assert!(out.stdout.is_empty(), "{case}");
            assert!(stderr.contains("module load failed"), "{case}");
            assert!(
                stderr.contains(manifest.to_str().expect("utf-8 path")),
                "{case}"
            );
        }
    }
}

#[trace("FR-004-AC-30")]
#[test]
fn a_discovered_manifest_that_is_not_a_file_is_not_skipped() {
    for kind in [
        "directory",
        "pipe",
        "link to a directory",
        "link to nothing",
    ] {
        let dir = TempDir::new().expect("tempdir");
        // A good module beside the bad one, so that a command which skips the
        // bad one succeeds.
        let modules = dir.path().join("modules");
        let good = modules.join("good");
        fs::create_dir_all(&good).expect("mkdir");
        fs::write(
            good.join("manifest.yaml"),
            "name: good\nmanifest_version: 1.0.0\nversion: 0.0.1\nartifact_types:\n- name: FR\n",
        )
        .expect("write manifest");
        let bad = modules.join("bad");
        fs::create_dir_all(&bad).expect("mkdir");
        make_entry(kind, &bad.join("manifest.yaml"));
        let manifest = bad
            .canonicalize()
            .expect("canonicalize")
            .join("manifest.yaml");

        let scope = dir.path().join("scope");
        fs::create_dir_all(scope.join("spec")).expect("mkdir");
        fs::write(
            scope.join("spec/FR-001.md"),
            "---\nid: FR-001\ntype: FR\n---\n",
        )
        .expect("write doc");

        for command in [
            &["validate", "spec/FR-001.md"][..],
            &["coverage"][..],
            &["properties", "spec/FR-001.md"][..],
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_quire"))
                .args(command)
                .arg("--scope")
                .arg(&scope)
                .env("HOME", dir.path())
                .env("IX_FILAMENT_MODULES_PATH", &modules)
                .env_remove("IX_SCHEMA_PATH")
                .output()
                .expect("run");
            let stderr = String::from_utf8_lossy(&out.stderr);
            let case = format!("{} with a {kind}: {stderr}", command[0]);
            assert_eq!(out.status.code(), Some(3), "{case}");
            assert!(out.stdout.is_empty(), "{case}");
            assert!(
                stderr.contains(manifest.to_str().expect("utf-8 path")),
                "{case}"
            );
        }
    }
}
