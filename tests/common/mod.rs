//! Shared helpers for process-boundary integration tests.
//!
//! A test listed in `selftest-tests.txt` is also shipped in a self-test runner
//! and run against the installed binary, which `quire selftest --run` names in
//! `QUIRE_SELFTEST_BINARY`. Runners are built with `cfg(selftest_runner)`,
//! which compiles in no path into the build tree.

#![allow(dead_code)]

#[cfg(unix)]
pub mod fault_check;
pub mod semantic;

use std::path::PathBuf;
use std::process::Command;

/// A command for the `quire` executable under test.
pub fn quire() -> Command {
    Command::new(quire_binary())
}

/// The `quire` executable under test: the one `QUIRE_SELFTEST_BINARY` names,
/// else the one Cargo built beside this test.
pub fn quire_binary() -> PathBuf {
    std::env::var_os("QUIRE_SELFTEST_BINARY").map_or_else(built_binary, PathBuf::from)
}

#[cfg(not(selftest_runner))]
fn built_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_quire"))
}

#[cfg(selftest_runner)]
fn built_binary() -> PathBuf {
    panic!("a self-test runner needs QUIRE_SELFTEST_BINARY to name the installed quire")
}

#[cfg(not(selftest_runner))]
pub fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A runner has no source tree: it writes the fixtures its shipped tests read,
/// compiled in from `tests/fixtures`, under the temporary directory.
#[cfg(selftest_runner)]
pub fn fixture_root() -> PathBuf {
    macro_rules! fixtures {
        ($($path:literal),+ $(,)?) => {
            [$(($path, include_str!(concat!("../fixtures/", $path)))),+]
        };
    }
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("quire-fixtures-{}", std::process::id()));
        for (path, content) in fixtures![
            "validate-mod/manifest.yaml",
            "validate-mod/schemas/fr-frontmatter.schema.json",
            "validate-mod/docs/valid-fr.md",
            "validate-mod/docs/broken-fr.md",
            "validate-mod/docs/missing-section-fr.md",
        ] {
            let target = root.join(path);
            std::fs::create_dir_all(target.parent().expect("fixture parent")).expect("mkdir");
            std::fs::write(&target, content).expect("write fixture");
        }
        root
    })
    .clone()
}

pub fn extract_module() -> PathBuf {
    fixture_root().join("extract-mod")
}

pub fn extract_sample_doc() -> PathBuf {
    fixture_root().join("extract-mod/sample.md")
}

/// Module exercising markdown `validate` (FR-004/FR-010): an `FR`
/// type with a `body_extraction` DSL carrying asserts.
pub fn validate_module() -> PathBuf {
    fixture_root().join("validate-mod")
}

/// A document fixture under `validate-mod/docs/`.
pub fn validate_doc(name: &str) -> PathBuf {
    fixture_root().join(format!("validate-mod/docs/{name}"))
}

/// Builds, under `dir`, a copy of the `validate-mod` module whose grammar is
/// named `iso-spec-core`, the name that enables the EARS grammar checks.
/// Returns the module root.
pub fn ears_module(dir: &std::path::Path) -> PathBuf {
    let src = validate_module();
    let root = dir.join("ears-module");
    std::fs::create_dir_all(root.join("schemas")).expect("mkdir schemas");
    let manifest = std::fs::read_to_string(src.join("manifest.yaml")).expect("read manifest");
    std::fs::write(
        root.join("manifest.yaml"),
        manifest.replace("validate-mod-core", "iso-spec-core"),
    )
    .expect("write manifest");
    std::fs::copy(
        src.join("schemas/fr-frontmatter.schema.json"),
        root.join("schemas/fr-frontmatter.schema.json"),
    )
    .expect("copy schema");
    root
}

/// Every command the program offers, as its own `--help` lists them. A command
/// that holds others is replaced by them, as in `clauses evaluate`. clap's own
/// `help` is left out.
pub fn commands() -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![String::new()];
    while let Some(parent) = open.pop() {
        let output = quire()
            .args(parent.split_whitespace())
            .arg("--help")
            .output()
            .expect("run quire --help");
        assert!(output.status.success(), "`{parent} --help` failed");
        let help = String::from_utf8(output.stdout).expect("help is UTF-8");
        let nested: Vec<String> = help
            .lines()
            .skip_while(|line| *line != "Commands:")
            .skip(1)
            .take_while(|line| !line.is_empty())
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| *name != "help")
            .map(|name| format!("{parent} {name}").trim_start().to_owned())
            .collect();
        if nested.is_empty() {
            found.push(parent);
        }
        open.extend(nested);
    }
    found.sort();
    found
}

/// Installs under `cache` a shell stand-in for each self-test runner of this
/// version: it lists its configured tests and passes the one selected.
#[cfg(all(unix, not(selftest_runner)))]
pub fn passing_selftest_runners(cache: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;

    let directory = cache
        .join("quire/selftest")
        .join(format!("v{}", env!("CARGO_PKG_VERSION")))
        .join(env!("QUIRE_TARGET"));
    std::fs::create_dir_all(&directory).expect("runner directory");
    let mut listings = std::collections::BTreeMap::<&str, String>::new();
    for line in include_str!("../../selftest-tests.txt").lines() {
        if let Some((target, id)) = line.split_once(' ').filter(|_| !line.starts_with('#')) {
            *listings.entry(target).or_default() += &format!("echo '{id}: test'\n");
        }
    }
    for (target, listing) in listings {
        let path = directory.join(target);
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nif [ \"$1\" = --list ]; then\n{listing}exit 0\nfi\n\
                 echo 'test result: ok. 1 passed; 0 failed; 0 ignored'\n"
            ),
        )
        .expect("write runner");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}
