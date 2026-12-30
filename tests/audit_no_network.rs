//! Under `strace -fe network`, none of the subcommands opens an AF_INET /
//! AF_INET6 socket on a happy-path run (registry present). The scoped
//! discovery path (modules found via IX_FILAMENT_MODULES_PATH / the default
//! root) is proven network-free by the same means. The scoped-`validate`
//! empty-discovery lazy-init — which spawns `quoin` to bootstrap modules — is
//! the documented NFR-004 exception (ADR-0001) and is intentionally out of
//! these happy-path traces; its quoin-absent error path is covered
//! in `cli_validate.rs`.
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol (agent-ix/quire-cli#43).
//!
//! `strace` is Linux-only. Every audit here fails if it is absent or does not
//! trace: a run that observed nothing verifies nothing. The audit of every
//! command also needs `engineering-assurance` on `PATH`, which `export` runs.

#![cfg(target_os = "linux")]

mod common;

use ix_trace_rs::trace;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{quire_binary, validate_doc, validate_module};
use quire_rs::clauses::{
    Clause, ClauseForce, ClauseSet, ClauseSetRights, StructureRights, TextRights,
};
use tempfile::TempDir;

/// Fails, rather than skips, on a host that cannot run the audit.
fn require_strace() {
    let available = Command::new("strace")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(
        available,
        "this network audit needs `strace` on PATH; install it, the audit cannot pass without it"
    );
}

/// `export` converts through the real `engineering-assurance`.
fn require_engineering_assurance() {
    let available = Command::new("engineering-assurance")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(
        available,
        "the `export` happy path needs `engineering-assurance` on PATH; install it"
    );
}

/// `strace` ends the trace of a process it followed with its exit line. Without
/// one, nothing was observed (for example, ptrace is not permitted here).
fn assert_traced(trace: &str) {
    assert!(
        trace.contains("+++ exited with"),
        "strace observed no process:\n{trace}"
    );
}

fn run_under_strace(args: &[&str]) -> String {
    let bin = quire_binary();
    let mut cmd = Command::new("strace");
    cmd.arg("-f")
        .arg("-e")
        .arg("trace=network")
        .arg("-o")
        .arg("/dev/stderr");
    cmd.arg(&bin);
    for a in args {
        cmd.arg(a);
    }
    let out = cmd.output().expect("strace failed to launch");
    let trace = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_traced(&trace);
    trace
}

fn clause_module(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("clause-module");
    std::fs::create_dir_all(root.join("clauses")).expect("create clause directory");
    std::fs::write(
        root.join("manifest.yaml"),
        "name: synthetic-clause-module\nclause_sets:\n  - clauses/widget.json\n",
    )
    .expect("write manifest");
    let set = ClauseSet {
        schema_version: "clause-set-v1".into(),
        authority: "example.test".into(),
        id: "widget-assurance".into(),
        title: "Synthetic widget assurance rules".into(),
        version: "1.0.0".into(),
        rights: ClauseSetRights {
            structure: StructureRights::Original,
            text: TextRights::None,
            clearance_ref: None,
        },
        source: None,
        classification_dimensions: Default::default(),
        output_catalog: Default::default(),
        clauses: vec![Clause {
            id: "W-1".into(),
            force: ClauseForce::Mandatory,
            title: Some("Inspect widgets".into()),
            text: None,
            subjects: vec!["widget".into()],
            obligated_actors: vec!["reviewer".into()],
            approval_roles: Vec::new(),
            styles: Default::default(),
            not_excludable: None,
            applicability: None,
            expected_outputs: Vec::new(),
            needs: Default::default(),
            source_digests: None,
        }],
        crosswalks: Vec::new(),
    };
    std::fs::write(
        root.join("clauses/widget.json"),
        serde_json::to_vec_pretty(&set).expect("serialize clause set"),
    )
    .expect("write clause set");
    root
}

/// Assert no socket(AF_INET..) syscall appears in `strace` output.
fn assert_no_inet_socket(trace: &str, subcommand: &str) {
    for line in trace.lines() {
        // A common pattern is `socket(AF_INET, SOCK_STREAM, ...) = ...`.
        // We tolerate AF_UNIX (used by /run/nscd, locale, etc.) and the
        // various `connect()`/`bind()` that follow it.
        if line.contains("socket(AF_INET") || line.contains("socket(AF_INET6") {
            panic!(
                "network audit violation: {subcommand} opened an inet socket:\n  {line}\nfull trace:\n{trace}"
            );
        }
    }
}

/// FR-020-AC-7: `assurance` opens no network socket and executes no
/// child command. The one `execve` is strace starting the quire process itself;
/// a second would be Git, a package manager, runner, solver, or consumer.
#[trace("FR-020-AC-7", "FR-020-CON-2", "NFR-004-AC-2")]
#[test]
fn assurance_does_not_open_inet_socket_or_execute_a_child() {
    require_strace();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let scope = root.join("tests/fixtures/assurance/scope");
    let module = root.join("tests/fixtures/assurance/module");
    let run = |expected_module: &str| {
        let bin = quire_binary();
        let mut command = Command::new("strace");
        command
            .arg("-f")
            .arg("-e")
            .arg("trace=network,execve")
            .arg("-o")
            .arg("/dev/stderr")
            .arg(&bin)
            .arg("assurance")
            .arg("--scope")
            .arg(&scope)
            .arg("--module")
            .arg(&module)
            .arg("--expect-module")
            .arg(expected_module);
        for archetype in ["FR", "NFR", "StR"] {
            command
                .arg("--expect-schema")
                .arg(format!("assurance-fixture/{archetype}"));
        }
        command.output().expect("strace assurance")
    };

    for (expected_module, success) in [
        ("assurance-fixture@1.2.3", true),
        ("assurance-fixture@9.9.9", false),
    ] {
        let output = run(expected_module);
        assert_eq!(
            output.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let trace = String::from_utf8_lossy(&output.stderr);
        assert_no_inet_socket(&trace, "assurance");
        let execs: Vec<&str> = trace
            .lines()
            .filter(|line| line.contains("execve("))
            .collect();
        assert_eq!(
            execs.len(),
            1,
            "assurance must execute only its own initial process, got {execs:?}\n{trace}"
        );
    }
}

// FR-021-AC-7, NFR-004-AC-2: clause evaluation is wholly local.
#[trace("FR-021-AC-7", "NFR-004-AC-2")]
#[test]
fn clauses_does_not_open_inet_socket() {
    require_strace();
    let dir = TempDir::new().expect("tempdir");
    let module = clause_module(&dir);
    let trace = run_under_strace(&[
        "clauses",
        "evaluate",
        "--module",
        module.to_str().unwrap(),
        "--authority",
        "example.test",
        "--set",
        "widget-assurance",
        "--version",
        "1.0.0",
        "--format",
        "json",
    ]);
    assert_no_inet_socket(&trace, "clauses evaluate");
}

// FR-016-AC-2, NFR-004-AC-2: `update --check` on the Unknown install
// source (the test binary lives under `target/`, neither `node_modules` nor
// `.cargo`) opens no inet socket. Until #56 the "performs no install/network"
// clause of the `update` audits held by construction only — the Unknown path never
// shells out — with nothing observing it (SR-006 FND-001); this is the
// observation.
#[trace("FR-016-AC-2", "NFR-004-AC-2")]
#[test]
fn update_check_does_not_open_inet_socket() {
    require_strace();
    let trace = run_under_strace(&["update", "--check"]);
    assert_no_inet_socket(&trace, "update --check");
}

// FR-016-AC-2, NFR-004-AC-2: bare `update` on the Unknown source is
// equally network-free — the manual-instructions path installs nothing and
// opens no socket.
#[trace("FR-016-AC-2", "NFR-004-AC-2")]
#[test]
fn update_without_check_does_not_open_inet_socket() {
    require_strace();
    let trace = run_under_strace(&["update"]);
    assert_no_inet_socket(&trace, "update");
}

// FR-004-AC-13, NFR-004-AC-2: scoped validation that discovers its
// module via the new `IX_FILAMENT_MODULES_PATH` root (modules present, so no
// `quoin` is spawned) validates the document AND opens no inet socket. HOME is
// pointed at an empty dir so the default install root resolves to a missing
// path, isolating the test from the host's real ~/.ix.
#[trace("FR-004-AC-13", "NFR-004-AC-2")]
#[test]
fn scoped_env_discovery_validates_without_inet_socket() {
    require_strace();
    let base = std::env::temp_dir().join(format!("quire-cli-it081-{}", std::process::id()));
    let modroot = base.join("modroot");
    let home = base.join("home");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&modroot).expect("mk modroot");
    std::fs::create_dir_all(&home).expect("mk home");
    // The module is reachable ONLY one level below the search root, via
    // IX_FILAMENT_MODULES_PATH — exercising the discovery root added in FR-004.
    std::os::unix::fs::symlink(validate_module(), modroot.join("validate-mod"))
        .expect("symlink module");

    // Scope is a doc-only dir (no modules of its own).
    let scope = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/validate-mod/docs");
    let doc = validate_doc("valid-fr.md");
    let bin = quire_binary();

    let mut cmd = Command::new("strace");
    cmd.arg("-f")
        .arg("-e")
        .arg("trace=network")
        .arg("-o")
        .arg("/dev/stderr")
        .arg(&bin)
        .arg("validate")
        .arg(&doc)
        .arg("--scope")
        .arg(&scope)
        .env("HOME", &home)
        .env("IX_FILAMENT_MODULES_PATH", &modroot)
        .env_remove("IX_SCHEMA_PATH");
    let out = cmd.output().expect("strace failed to launch");
    let trace = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&base);
    assert_traced(&trace);

    assert!(
        out.status.success(),
        "scoped validate via IX_FILAMENT_MODULES_PATH should exit 0; output:\n{trace}"
    );
    assert_no_inet_socket(&trace, "validate (scoped env discovery)");
}

/// One successful run per command: `{f}` is the fixture folder and `{w}` the
/// folder [`world`] makes.
const HAPPY_PATHS: &[(&str, &str)] = &[
    (
        "assurance",
        "--scope {f}/assurance/scope --module {f}/assurance/module \
         --expect-module assurance-fixture@1.2.3 --expect-schema assurance-fixture/FR \
         --expect-schema assurance-fixture/NFR --expect-schema assurance-fixture/StR",
    ),
    ("check-lock", "{f}/check-lock/aligned.lock"),
    (
        "clauses diff",
        "--module {w}/clause-module --authority example.test --set widget-assurance \
         --before-version 1.0.0 --after-version 1.0.0",
    ),
    (
        "clauses evaluate",
        "--module {w}/clause-module --authority example.test --set widget-assurance \
         --version 1.0.0",
    ),
    (
        "coverage",
        "--scope {f}/assurance/scope --module {f}/assurance/module",
    ),
    (
        "edit",
        "{w}/repo/FR-001.md --heading Description --content {w}/new.md",
    ),
    (
        "export",
        "{w}/repo/FR-001.md --to docx --output {w}/out.docx --module {f}/validate-mod \
         --pandoc {w}/pandoc",
    ),
    (
        "extract",
        "{f}/extract-mod/sample.md --module {f}/extract-mod",
    ),
    ("fix", "{f}/assurance/scope/spec"),
    (
        "impact",
        "--repo {w}/repo --base HEAD~1 --head HEAD --check-tags",
    ),
    ("lint", "{f}/lint-mod/docs/clean.md --module {f}/lint-mod"),
    ("lookup", "{f}/extract-mod/sample.md --heading Purpose"),
    (
        "matrix",
        "--scope {f}/assurance/scope --module {f}/assurance/module",
    ),
    ("parse", "{f}/extract-mod/sample.md"),
    (
        "properties",
        "{f}/validate-mod/docs/valid-fr.md --module {f}/validate-mod",
    ),
    ("provenance", "--json"),
    ("publish-check", "--module {w}/clause-module"),
    (
        "relations",
        "--scope {f}/json-contract/repo --module {f}/json-contract/module",
    ),
    ("schema", "FR --module {f}/validate-mod"),
    (
        "selftest",
        "--run --case it_013_empty_doc_parses_to_empty_json --out {w}/selftest.json",
    ),
    ("symbols", "--scope {f}/assurance/scope"),
    (
        "trace",
        "--scope {f}/assurance/scope --module {f}/assurance/module --id FR-001-AC-1",
    ),
    ("update", "--check"),
    (
        "validate",
        "{f}/validate-mod/docs/valid-fr.md --module {f}/validate-mod",
    ),
];

fn git(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=Fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// What the happy paths need beside the fixtures: a clause module, replacement
/// content, a stand-in pandoc that copies its input, stand-in self-test runners
/// under `cache`, and a repository of two
/// commits holding a document, a traceability model and a changed source file.
fn world() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    clause_module(&dir);
    let root = dir.path();
    common::passing_selftest_runners(&root.join("cache"));
    std::fs::write(root.join("new.md"), "\nNew text.\n\n").expect("write content");
    let pandoc = root.join("pandoc");
    std::fs::write(
        &pandoc,
        "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in --output) out=\"$2\"; shift ;; \
         *) last=\"$1\" ;; esac\n  shift\ndone\ncp \"$last\" \"$out\"\n",
    )
    .expect("write pandoc");
    std::fs::set_permissions(&pandoc, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let repo = root.join("repo");
    std::fs::create_dir_all(repo.join("spec")).expect("mkdir");
    std::fs::create_dir_all(repo.join("src")).expect("mkdir");
    std::fs::copy(
        validate_module().join("../export/export-fr.md"),
        repo.join("FR-001.md"),
    )
    .expect("copy document");
    std::fs::write(
        repo.join("manifest.yaml"),
        "name: impact-fixture\nmanifest_version: 1.0.0\nversion: 0.0.1\nartifact_types: []\n\
         traceability:\n  trace_targets: []\n  trace_tags:\n    markers:\n    \
         - name: rust-trace-attribute\n      language: rust\n      \
         pattern: '#\\[trace\\(([^)]*)\\)\\]'\n      template: '#[trace({ids})]'\n",
    )
    .expect("write module");
    std::fs::write(repo.join("spec/N-001.md"), "---\nid: N-001\n---\n# N\n").expect("write");
    git(&repo, &["init", "-q", "-b", "main"]);
    for body in ["1", "2"] {
        let source = format!("pub fn target() -> u8 {{ {body} }}\n");
        std::fs::write(repo.join("src/lib.rs"), source).expect("write source");
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", body]);
    }
    dir
}

/// NFR-004-AC-2: every command, on a run that succeeds, makes no `socket()`
/// call but a local (`AF_UNIX`) one, and neither does a program it starts.
/// glibc opens such a socket to look up a user name, as `git` does.
#[trace("NFR-004-AC-2", "NFR-004-M-2")]
#[test]
fn no_command_makes_a_socket_call() {
    require_strace();
    require_engineering_assurance();
    let covered: Vec<&str> = HAPPY_PATHS.iter().map(|(command, _)| *command).collect();
    assert_eq!(
        common::commands(),
        covered,
        "each command of the program needs a happy path here"
    );

    let world = world();
    let fixtures = common::fixture_root().display().to_string();
    let made = world.path().display().to_string();
    for (command, args) in HAPPY_PATHS {
        let args = args.replace("{f}", &fixtures).replace("{w}", &made);
        let trace = world.path().join("network.trace");
        let output = Command::new("strace")
            .args(["-f", "-e", "trace=network", "-o"])
            .arg(&trace)
            .arg(quire_binary())
            .args(command.split(' '))
            .args(args.split_whitespace())
            .current_dir(world.path())
            .env("QUIRE_SELFTEST_CACHE_DIR", world.path().join("cache"))
            .output()
            .expect("strace starts");
        assert_eq!(
            output.status.code(),
            Some(0),
            "`{command}` is not on its happy path: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let trace = std::fs::read_to_string(&trace).expect("trace");
        assert_traced(&trace);
        let network: Vec<&str> = trace
            .lines()
            .filter(|line| line.contains("socket(") && !line.contains("socket(AF_UNIX"))
            .collect();
        assert!(
            network.is_empty(),
            "`{command}` made a network socket call: {network:#?}\n{trace}"
        );
    }
}
