//! Static-audit gates as test symbols.
//!
//! `make ci` runs the native thin-boundary and unsafe-comment gates plus
//! `cargo deny check bans`. These tests do not replace those gates. They exist
//! because the matrix rows they back declare
//! `Type: Static`, which is NOT in the module's `no_source_symbol` exemption
//! list, so a row whose only evidence is a shell script can never be backed
//! however it is tagged (agent-ix/quire-cli#43).
//!
//! Trace ids sit on the tests, not in this header — a `//!` block attaches to
//! the file and binds to no symbol.

use ix_trace_rs::trace;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// `src/` is a
// thin process boundary — no markdown parsing, no structural-validation logic,
// no render/template code outside the documented dispatch sites.
#[trace(
    "StR-004-VC-2",
    "StR-004-VC-3",
    "FR-004-AC-9",
    "FR-014-AC-9",
    "FR-015-AC-6",
    "FR-017-AC-9",
    "FR-020-AC-6"
)]
#[test]
fn tc090_src_is_a_thin_boundary_over_quire_rs() {
    quire_qualify::source::check_thin_boundary(&repo_root()).expect("native thin-boundary audit");
}

// NFR-004-AC-1, NFR-004-AC-3, NFR-004-M-1: no HTTP/RPC client crate reaches the
// build. `cargo
// deny check bans` is the gate; this asserts the same property directly
// against `deny.toml` and `Cargo.lock` so the row is backed without depending
// on cargo-deny being installed, and so a ban silently dropped from deny.toml
// is caught by the second half rather than passing an empty check.
#[trace("NFR-004-AC-1", "NFR-004-AC-3", "NFR-004-M-1")]
#[test]
fn tc091_no_http_client_crate_is_banned_or_linked() {
    let root = repo_root();
    let deny = std::fs::read_to_string(root.join("deny.toml")).expect("deny.toml");
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).expect("Cargo.lock");

    // `gix` and its network crates stay banned: the export reads git with the
    // gitoxide component crates, never the facade that links the transport.
    const CLIENTS: &[&str] = &[
        "reqwest",
        "hyper",
        "tonic",
        "surf",
        "ureq",
        "git2",
        "libgit2-sys",
        "openssl-sys",
        "libssh2-sys",
        "curl",
        "curl-sys",
        "gix",
        "gix-protocol",
        "gix-transport",
        "gix-command",
    ];
    for client in CLIENTS {
        assert!(
            deny.contains(&format!("name = \"{client}\"")),
            "deny.toml no longer bans `{client}` (NFR-004-AC-1)"
        );
        assert!(
            !lock
                .lines()
                .any(|l| l.trim() == format!("name = \"{client}\"")),
            "`{client}` is in Cargo.lock — the process can leave the sandbox"
        );
    }
}

// NFR-003-AC-1, NFR-003-AC-2, NFR-003-M-1: every `unsafe {` block in `src/` carries
// a `// SAFETY:` comment or sits in the reviewed baseline (AC-1), AND the gate
// actually fails on a violation (AC-2).
//
// The second half is the point. Asserting only that the script exits 0 today
// proves the tree is clean, not that the gate would catch anything — a script
// that unconditionally returned 0 would pass it. So the check is run a second
// time against a synthetic tree containing an undocumented `unsafe` block, and
// a third against the same block with its `// SAFETY:` comment, in a tempdir,
// so neither run touches this repo.
#[trace("NFR-003-AC-1", "NFR-003-AC-2", "NFR-003-M-1")]
#[test]
fn tc092_every_unsafe_block_is_documented_and_the_gate_catches_violations() {
    // AC-1: this repository is clean.
    quire_qualify::unsafe_comments::check(&repo_root()).expect("native unsafe-comment audit");

    // AC-2: the gate refuses an undocumented `unsafe` block.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::create_dir_all(dir.path().join("scripts")).unwrap();
    std::fs::write(dir.path().join("scripts/unsafe_comment_baseline.txt"), "").unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "pub fn f() {\n    unsafe {\n        let _ = 1;\n    }\n}\n",
    )
    .unwrap();
    let error = quire_qualify::unsafe_comments::check(dir.path())
        .expect_err("the gate must reject an undocumented unsafe block");
    assert!(matches!(
        error,
        quire_qualify::Error::UnsafeBaseline { unreviewed, stale }
            if unreviewed == ["src/lib.rs:2"] && stale.is_empty()
    ));

    // ...and accepts the same block once documented, so the refusal is about
    // the comment and not about the file merely containing `unsafe`.
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "pub fn f() {\n    // SAFETY: nothing is dereferenced here.\n    unsafe {\n        let _ = 1;\n    }\n}\n",
    )
    .unwrap();
    quire_qualify::unsafe_comments::check(dir.path())
        .expect("the gate must accept the documented block");

    // A build script at the repository root is first-party source too.
    std::fs::write(
        dir.path().join("build.rs"),
        "fn main() {\n    unsafe {\n        let _ = 1;\n    }\n}\n",
    )
    .unwrap();
    let error = quire_qualify::unsafe_comments::check(dir.path())
        .expect_err("the gate must reject an undocumented unsafe block in a build script");
    assert!(matches!(
        error,
        quire_qualify::Error::UnsafeBaseline { unreviewed, stale }
            if unreviewed == ["build.rs:2"] && stale.is_empty()
    ));
}

// FR-016-AC-5, FR-016-AC-6, StR-004-AC-2: the update command imports
// the shared engine, supplies quire's coordinates, and contains no parser,
// renderer, or validator logic. The source audit also rejects a local copy of
// the engine.
#[trace("FR-016-AC-5", "FR-016-AC-6")]
#[test]
fn tc093_self_update_engine_is_package_agnostic() {
    quire_qualify::source::check_thin_boundary(&repo_root())
        .expect("AST-backed self-update and CLI boundary audit");
}

/// The lines of `source`, comments left out, that write to stderr by other
/// means than a diagnostic record.
fn stderr_writes(source: &str) -> Vec<&str> {
    const WRITES: &[&str] = &[
        "eprint!",
        "eprintln!",
        "dbg!",
        "io::stderr",
        "stderr as ",
        "/dev/stderr",
        "Stdio::inherit",
        ".print()",
    ];
    // A call of `stderr` imported by name. A method of another type, and a
    // longer name that ends the same way, are not one.
    let calls_stderr = |line: &str| {
        line.match_indices("stderr(").any(|(at, _)| {
            !line[..at].ends_with(|c: char| c == '.' || c == '_' || c.is_alphanumeric())
        })
    };
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter(|line| WRITES.iter().any(|write| line.contains(write)) || calls_stderr(line))
        .collect()
}

// Every line of `src/` that writes to stderr other than by emitting a
// diagnostic record is listed: the argument parser's print, and the locked
// stream that takes the path-query diagnostic, with its two writes.
#[trace("NFR-005-AC-1", "NFR-005-M-1")]
#[test]
fn every_stderr_write_in_src_is_listed() {
    let permitted = [
        ("main.rs", "if error.print().is_err() {"),
        ("main.rs", "let mut stderr = std::io::stderr().lock();"),
    ];
    let src = repo_root().join("src");
    let mut directories = vec![src.clone()];
    let mut found = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            let name = path.strip_prefix(&src).unwrap().display().to_string();
            found.extend(
                stderr_writes(&source)
                    .into_iter()
                    .map(|line| (name.clone(), line.to_owned())),
            );
        }
    }
    found.sort();
    assert_eq!(
        found,
        permitted.map(|(file, line)| (file.to_owned(), line.to_owned()))
    );

    // What goes to the locked stream: the engine's JSON, or a record.
    let main = std::fs::read_to_string(src.join("main.rs")).unwrap();
    let uses: Vec<&str> = main
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && line.contains("&mut stderr"))
        .collect();
    assert_eq!(
        uses,
        [
            "ix_cli_kit::streams::write_result(&mut stderr, &message)?;",
            ".write(ctx.diagnostics, &mut stderr)?;",
        ]
    );

    // The audit sees the writes it is there to refuse.
    let refused = "    eprintln!(\"x\");\n// eprintln!\n\
                   use std::io::{stderr, Write};\n    writeln!(stderr(), \"x\")?;\n\
                   use std::io::{stderr as err};\n    command.stderr(Stdio::piped());\n\
                   error.use_stderr();\n";
    assert_eq!(
        stderr_writes(refused),
        [
            "eprintln!(\"x\");",
            "writeln!(stderr(), \"x\")?;",
            "use std::io::{stderr as err};"
        ]
    );
}

/// Each file of `src/` that refers to process execution, with each line that
/// does, `use` lines left out.
fn launch_lines() -> Vec<(String, String)> {
    let src = repo_root().join("src");
    let mut directories = vec![src.clone()];
    let mut found = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            let name = path.strip_prefix(&src).unwrap().display().to_string();
            let lines: Vec<_> = source.lines().collect();
            found.extend(
                quire_qualify::source::process_execution_lines(&source)
                    .expect("parse src")
                    .into_iter()
                    .map(|number| lines[number - 1].trim().to_owned())
                    .filter(|line| !line.starts_with("use "))
                    .map(|line| (name.clone(), line)),
            );
        }
    }
    found.sort();
    found
}

// Every place `src/` starts a process is listed. Export runs Engineering
// Assurance for conversion and, on request, live approval verification.
// The other sites run git, quoin, kill and the self-test runner with its binary.
#[trace("NFR-010-M-2")]
#[test]
fn the_export_launches_only_the_producer_executor_and_approval_verifier() {
    const APPROVAL_LAUNCH: &str = "let mut child = Command::new(executable)";

    let found = launch_lines();
    let export: Vec<_> = found
        .iter()
        .filter(|(file, _)| file.starts_with("commands/export"))
        .collect();
    assert_eq!(
        export,
        [
            &(
                "commands/export/approval.rs".to_owned(),
                APPROVAL_LAUNCH.to_owned()
            ),
            &(
                "commands/export/producer.rs".to_owned(),
                "let mut child = Command::new(&executor.path)".to_owned()
            )
        ]
    );
    let approval = std::fs::read_to_string(repo_root().join("src/commands/export/approval.rs"))
        .expect("read the approval-verification launch");
    assert_eq!(
        approval
            .lines()
            .map(str::trim)
            .skip_while(|line| *line != APPROVAL_LAUNCH)
            .nth(1),
        Some(r#".args(["approval-verify", "--request", "-"])"#)
    );

    let elsewhere: Vec<_> = found
        .iter()
        .filter(|(file, _)| !file.starts_with("commands/export"))
        .map(|(file, line)| (file.as_str(), line.as_str()))
        .collect();
    assert_eq!(elsewhere, OTHER_LAUNCHES);
}

// Each resolver is listed by file and tool name, including the Engineering
// Assurance resolver for live approval verification.
#[trace("NFR-010-M-1")]
#[test]
fn the_export_resolves_only_the_declared_tools() {
    let export = repo_root().join("src/commands/export");
    let mut sources = vec![repo_root().join("src/commands/export.rs")];
    sources.extend(
        std::fs::read_dir(export)
            .unwrap()
            .map(|entry| entry.unwrap().path()),
    );
    let mut resolved = Vec::new();
    for path in sources {
        let file = path.file_name().unwrap().to_str().unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        for call in source.split("tool::resolve(").skip(1) {
            let name = call.split('"').nth(1).expect("a literal tool name");
            resolved.push((file.to_owned(), name.to_owned()));
        }
    }
    resolved.sort();
    assert_eq!(
        resolved,
        [
            ("approval.rs", "engineering-assurance"),
            ("producer.rs", "engineering-assurance"),
            ("producer.rs", "mmdr"),
            ("producer.rs", "pandoc"),
            ("producer.rs", "typst"),
        ]
        .map(|(file, name)| (file.to_owned(), name.to_owned()))
    );
}

/// The process references of `src/` outside the export.
const OTHER_LAUNCHES: [(&str, &str); 12] = [
    ("commands/impact.rs", "let output = Command::new(\"git\")"),
    (
        "commands/impact_snapshot.rs",
        "let mut child = Command::new(\"git\")",
    ),
    (
        "commands/impact_snapshot.rs",
        "let output = Command::new(\"git\")",
    ),
    (
        "commands/selftest.rs",
        "let killed = Command::new(\"/bin/kill\")",
    ),
    (
        "commands/selftest.rs",
        "let mut command = Command::new(runner);",
    ),
    (
        "commands/selftest.rs",
        "let mut command = Command::new(runner);",
    ),
    ("commands/selftest.rs", "let output = Command::new(binary)"),
    ("commands/selftest.rs", "mut command: Command,"),
    (
        "commands/validate.rs",
        "let output = std::process::Command::new(\"git\")",
    ),
    (
        "commands/validate.rs",
        "let output = std::process::Command::new(\"git\")",
    ),
    (
        "commands/validate.rs",
        "let output = std::process::Command::new(\"quoin\")",
    ),
    (
        "commands/validate.rs",
        "let version_output = std::process::Command::new(\"quoin\")",
    ),
];
