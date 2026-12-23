//! The README's self-test and usage commands run as written, each against the built program
//! (or the packed one `QUIRE_SELFTEST_BINARY` names), in a directory holding
//! the files the command names. The commands are read from README.md: a changed,
//! added or removed command fails here until its expected result is stated.
//! Expected results come from the README's text and the fixture documents.
//!
//! The install commands are not run: they need a registry and a network.
#![cfg(unix)]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

const README: &str = include_str!("../README.md");

/// The example artifact. `Behavior` is on body line 14, as `--id behavior-L14`
/// in the README says.
const DOC: &str = "---\nid: FR-001\ntitle: Example\ntype: FR\n---\n# Document Title\n\n## Description\n\nWhat it is.\n\n## Specification\n\nIt SHALL hold.\n\nIt SHALL keep holding.\n\nAlways.\n\n## Behavior {#blk-behavior}\n\nIt behaves.\n\n## Acceptance Criteria\n\n| ID | Criteria |\n|----|----------|\n| FR-001-AC-1 | It holds. |\n\n## Acceptance\n\nAccepted when it holds.\n";
const NEW_AC: &str = "\n| ID | Criteria |\n|----|----------|\n| FR-001-AC-2 | New. |\n\n";
const NEW_BLOCK: &str = "## Behavior {#blk-behavior}\n\nNew behaviour.\n\n";

#[derive(Clone, Copy)]
enum Expect {
    /// Over stand-in modules and repositories: "`semantic.record.steps` holds the
    /// structured rows and `semantic.recordRelations` identifies each typed
    /// receiver and its record path".
    Semantic,
    /// The assurance example, run from the checkout root by its own test.
    Assurance,
    SelfTestList,
    /// Over stand-in runners; self-tests are refused on hosts that are not Linux.
    SelfTestRun,
    ParsePretty,
    Outline,
    Frontmatter,
    Section(&'static str),
    Content(&'static str),
    EditAcceptanceCriteria,
    EditBlock,
    Extract,
    Edges,
    /// `validate` on a valid input: "exits 0 with no output".
    Silent,
    /// An OKF bundle: warnings are allowed on stderr, stdout stays empty.
    Bundle,
    Schema,
}

const COMMANDS: &[(&str, Expect)] = &[
    ("quire selftest --list", Expect::SelfTestList),
    ("quire selftest --run --out selftest.json", Expect::SelfTestRun),
    ("quire --pretty parse spec/functional/FR-001.md", Expect::ParsePretty),
    (
        r#"quire parse spec/functional/FR-001.md | jq -r '.. | objects | select(has("heading") and has("level")) | "\(.level) \(.heading) id=\(.id) block_id=\(.block_id // "-") lines=\(.start_line)-\(.end_line)"'"#,
        Expect::Outline,
    ),
    ("quire parse spec/functional/FR-001.md | jq '.frontmatter'", Expect::Frontmatter),
    ("quire lookup spec/functional/FR-001.md --heading Behavior", Expect::Section("Behavior")),
    (
        r#"quire lookup spec/functional/FR-001.md --heading "Document Title" --level 1"#,
        Expect::Section("Document Title"),
    ),
    ("quire lookup spec/functional/FR-001.md --id behavior-L14", Expect::Section("Behavior")),
    (
        "quire lookup spec/functional/FR-001.md --block-id blk-behavior",
        Expect::Section("Behavior"),
    ),
    (
        r#"quire lookup spec/functional/FR-001.md --heading "Acceptance Criteria" --content"#,
        Expect::Content("| ID | Criteria |\n|----|----------|\n| FR-001-AC-1 | It holds. |"),
    ),
    (
        "quire lookup spec/functional/FR-001.md --block-id blk-behavior --content",
        Expect::Content("It behaves."),
    ),
    ("quire lookup doc.md --block-id blk-behavior", Expect::Section("Behavior")),
    (
        r#"quire lookup FR-001.md --heading "Acceptance Criteria" --content   # read current"#,
        Expect::Content("| ID | Criteria |\n|----|----------|\n| FR-001-AC-1 | It holds. |"),
    ),
    (
        r#"quire edit FR-001.md --heading "Acceptance Criteria" --content new-ac.md --out FR-001.md"#,
        Expect::EditAcceptanceCriteria,
    ),
    ("quire edit FR-001.md --block-id blk-behavior --content - < new-block.md", Expect::EditBlock),
    ("quire extract spec/objects/EX-001.md --module ./extract-mod", Expect::Extract),
    (
        "quire extract EX-001.md --module ./extract-mod --archetype ExtractSample",
        Expect::Extract,
    ),
    ("quire extract EX-001.md --module ./extract-mod | jq '.edges'", Expect::Edges),
    (
        "quire extract workflows/spec/PROCESS.md --semantic --module ./business-module --module ./process-module --repo example/workflows=./workflows --repo example/roles=./roles",
        Expect::Semantic,
    ),
    (
        "quire assurance --scope tests/fixtures/assurance/scope --module tests/fixtures/assurance/module --expect-module assurance-fixture@1.2.3 --expect-schema assurance-fixture/FR --expect-schema assurance-fixture/NFR --expect-schema assurance-fixture/StR",
        Expect::Assurance,
    ),
    (r#"quire validate --scope . "spec/**/*.md""#, Expect::Silent),
    (
        r#"quire validate --scope . "spec/functional/*.md" "spec/usecase/*.md""#,
        Expect::Silent,
    ),
    ("quire validate ./spec/functional/FR-001.md --module ./iso", Expect::Silent),
    ("quire validate ./FR-001.md --module ./iso --archetype FR", Expect::Silent),
    ("cat FR-001.md | quire validate - --module ./iso --archetype FR", Expect::Silent),
    ("quire validate --okf path/to/bundle --module ./iso", Expect::Bundle),
    (
        "quire validate --okf --scope path/to/repo        # bundle root is path/to/repo/spec",
        Expect::Bundle,
    ),
    ("quire validate --okf --strict --vault path/to/vault", Expect::Bundle),
    (
        "quire validate --okf --strict --vault --repo acme/kb=path/to/kb --repo acme/kb-leadership=path/to/kb-leadership",
        Expect::Bundle,
    ),
    ("quire schema FR --module ./iso", Expect::Schema),
    ("quire --pretty schema FR --module ./iso", Expect::Schema),
];

/// The command lines of the `bash` blocks between two headings of the README.
fn readme_commands(from: &str, to: &str) -> Vec<String> {
    let start = README.find(from).expect("section start");
    let end = README.find(to).expect("section end");
    let mut commands = Vec::new();
    let mut in_bash = false;
    let mut pending = String::new();
    for line in README[start..end].lines() {
        if line.starts_with("```") {
            in_bash = line == "```bash";
            continue;
        }
        let line = line.trim();
        if !in_bash || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(head) = line.strip_suffix('\\') {
            pending.push_str(head.trim_end());
            pending.push(' ');
            continue;
        }
        pending.push_str(line);
        commands.push(std::mem::take(&mut pending));
    }
    commands
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, text).expect("write fixture");
}

fn copy_module(from: &Path, to: &Path) {
    fs::create_dir_all(to.join("schemas")).expect("mkdir");
    fs::copy(from.join("manifest.yaml"), to.join("manifest.yaml")).expect("copy manifest");
    if let Ok(entries) = fs::read_dir(from.join("schemas")) {
        for entry in entries {
            let entry = entry.expect("schema");
            fs::copy(entry.path(), to.join("schemas").join(entry.file_name()))
                .expect("copy schema");
        }
    }
}

/// A fresh working directory, home, module search root and `PATH` entry for one
/// command. A module directory the command names is under the working directory;
/// otherwise discovery finds the module in the search root outside it.
struct World {
    dir: TempDir,
}

impl World {
    fn new(command: &str) -> Self {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        let work = root.join("work");
        fs::create_dir_all(root.join("home/.ix/filament/modules")).expect("home");
        fs::create_dir_all(root.join("bin")).expect("bin");
        std::os::unix::fs::symlink(common::quire_binary(), root.join("bin/quire"))
            .expect("link quire");
        copy_module(
            &common::validate_module(),
            &root.join("modules/validate-mod"),
        );

        if command.contains("./iso") {
            copy_module(&common::validate_module(), &work.join("iso"));
        }
        if command.contains("./extract-mod") {
            copy_module(&common::extract_module(), &work.join("extract-mod"));
            let sample = fs::read_to_string(common::extract_sample_doc()).expect("sample");
            write(&work.join("spec/objects/EX-001.md"), &sample);
            write(&work.join("EX-001.md"), &sample);
        } else {
            write(&work.join("spec/functional/FR-001.md"), DOC);
            write(
                &work.join("spec/usecase/FR-002.md"),
                &DOC.replace("FR-001", "FR-002"),
            );
        }
        if command.contains("--semantic") {
            common::semantic::write(
                &work.join("workflows"),
                &work.join("roles"),
                &work.join("process-module"),
                &work.join("business-module"),
                &work.join("workflows/spec/PROCESS.md"),
                "ix://example/roles/ROLE",
            );
        }
        common::passing_selftest_runners(&root.join("home/.cache"));
        write(&work.join("FR-001.md"), DOC);
        write(&work.join("doc.md"), DOC);
        write(&work.join("new-ac.md"), NEW_AC);
        write(&work.join("new-block.md"), NEW_BLOCK);
        for bundle in ["bundle", "repo/spec", "vault", "kb", "kb-leadership"] {
            write(&work.join(format!("path/to/{bundle}/FR-001.md")), DOC);
        }
        Self { dir }
    }

    fn work(&self) -> PathBuf {
        self.dir.path().join("work")
    }

    fn run(&self, command: &str) -> Output {
        self.run_in(&self.work(), command)
    }

    fn run_in(&self, directory: &Path, command: &str) -> Output {
        let root = self.dir.path();
        // `quoin` is not on this PATH: no command may install modules.
        let path = format!("{}:/usr/bin:/bin", root.join("bin").display());
        Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(directory)
            .env_clear()
            .env("PATH", path)
            .env("HOME", root.join("home"))
            .env("IX_FILAMENT_MODULES_PATH", root.join("modules"))
            .output()
            .expect("run sh")
    }
}

/// `document` with the text from `from` up to `to` replaced by `with`.
fn replaced(from: &str, to: &str, with: &str) -> String {
    let start = DOC.find(from).expect("start");
    let end = DOC.find(to).expect("end");
    format!("{}{with}{}", &DOC[..start], &DOC[end..])
}

fn check(command: &str, expect: Expect, world: &World, output: &Output) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let self_tests_refused = matches!(expect, Expect::SelfTestRun) && !cfg!(target_os = "linux");
    let code = if self_tests_refused { 2 } else { 0 };
    assert_eq!(output.status.code(), Some(code), "{command}: {stderr}");
    let json = || -> Value {
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{command}: {e}: {stdout}{stderr}"))
    };
    match expect {
        Expect::Assurance => unreachable!("run by its own test"),
        Expect::Semantic => {
            let semantic = &json()["semantic"];
            assert_eq!(
                semantic["record"]["steps"][0]["name"], "accept_request",
                "{command}: {stdout}"
            );
            let relation = &semantic["recordRelations"][0];
            assert_eq!(relation["target"], "ix://example/roles/ROLE", "{stdout}");
            assert_eq!(relation["validationPath"], "/record/steps/0/receiver");
        }
        // `selftest-tests.txt` configures the list: one `<target> <test>` per line.
        Expect::SelfTestList => {
            let configured: Vec<&str> = include_str!("../selftest-tests.txt")
                .lines()
                .filter(|line| !line.starts_with('#'))
                .filter_map(|line| line.split_whitespace().nth(1))
                .collect();
            assert_eq!(stdout.lines().collect::<Vec<_>>(), configured, "{command}");
        }
        Expect::SelfTestRun if self_tests_refused => {
            assert!(stderr.contains("unsupported-platform"), "{stderr}");
        }
        Expect::SelfTestRun => {
            let record = fs::read(world.work().join("selftest.json")).expect("run record");
            let record: Value = serde_json::from_slice(&record).expect("record is JSON");
            let results = record["results"].as_array().expect("results");
            assert!(!results.is_empty(), "{command}");
            assert!(
                results.iter().all(|case| case["status"] == "pass"),
                "{record}"
            );
        }
        Expect::ParsePretty => {
            assert!(stdout.lines().count() > 1, "{command}: not indented");
            assert_eq!(json()["sections"][0]["heading"], "Document Title");
        }
        Expect::Outline => assert!(
            stdout.contains("\n2 Behavior id=behavior-L14 block_id=blk-behavior lines=14-"),
            "{command}: {stdout}{stderr}"
        ),
        Expect::Frontmatter => assert_eq!(json()["id"], "FR-001", "{command}"),
        Expect::Section(heading) => assert_eq!(json()["heading"], heading, "{command}"),
        Expect::Content(text) => assert_eq!(stdout.trim(), text, "{command}: {stderr}"),
        Expect::EditAcceptanceCriteria => {
            let edited = fs::read_to_string(world.work().join("FR-001.md")).expect("edited");
            let expected = replaced("\n| ID | Criteria |", "## Acceptance\n\n", NEW_AC);
            assert_eq!(edited, expected, "{command}");
        }
        Expect::EditBlock => assert_eq!(
            stdout,
            replaced("## Behavior", "## Acceptance Criteria", NEW_BLOCK),
            "{command}"
        ),
        Expect::Extract => assert_eq!(
            json()["extraction"]["records"][0]["id"],
            "EX-001",
            "{command}"
        ),
        Expect::Edges => {
            let edges = json();
            assert_eq!(edges[0]["type"], "implements", "{command}: {stdout}");
            assert!(
                edges[0]["target"]
                    .as_str()
                    .is_some_and(|t| t.ends_with("StR-001")),
                "{command}: {stdout}"
            );
        }
        Expect::Silent => assert!(
            stdout.is_empty() && stderr.is_empty(),
            "{command}: output on success: {stdout}{stderr}"
        ),
        Expect::Bundle => assert!(stdout.is_empty(), "{command}: {stdout}"),
        Expect::Schema => {
            let schema = json();
            assert_eq!(schema["archetype"], "FR", "{command}");
            assert!(
                schema["frontmatter_schema"].is_object(),
                "{command}: {stdout}"
            );
        }
    }
}

#[trace("NFR-006-AC-4")]
#[test]
fn the_readme_usage_commands_run_as_written() {
    let found = readme_commands("## Self-tests", "## Agent Skills");
    let stated: Vec<&str> = COMMANDS.iter().map(|(command, _)| *command).collect();
    assert_eq!(found, stated, "the README's commands changed");

    let jq = Command::new("jq").arg("--version").output();
    assert!(
        jq.is_ok_and(|o| o.status.success()),
        "the README's commands need `jq` on PATH"
    );
    for &(command, expect) in COMMANDS {
        if matches!(expect, Expect::Assurance) {
            continue;
        }
        let world = World::new(command);
        let output = world.run(command);
        check(command, expect, &world, &output);
    }
}

#[trace("NFR-006-AC-4")]
#[test]
fn every_flag_of_the_readme_synopsis_exists() {
    let mut checked = 0;
    for line in readme_commands("## Commands", "## Install") {
        let mut words = line.split_whitespace();
        if words.next() != Some("quire") {
            continue;
        }
        let mut command = common::quire();
        let mut next = words.next().expect("subcommand");
        command.arg(next);
        if next == "clauses" {
            next = words.next().expect("clauses subcommand");
            command.arg(next);
        }
        let output = command.arg("--help").output().expect("run quire");
        assert_eq!(output.status.code(), Some(0), "{line}");
        let help = String::from_utf8_lossy(&output.stdout);
        let flags: BTreeSet<&str> = line
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .filter(|word| word.starts_with("--"))
            .collect();
        for flag in flags {
            assert!(help.contains(flag), "`{next} --help` has no {flag}: {line}");
            checked += 1;
        }
    }
    assert!(checked > 10, "only {checked} flags read from the README");
}

#[trace("NFR-006-AC-4")]
#[test]
fn the_readme_assurance_example_runs_as_written() {
    let (command, _) = COMMANDS
        .iter()
        .find(|(_, expect)| matches!(expect, Expect::Assurance))
        .expect("the assurance example");
    let world = World::new(command);
    let output = world.run_in(Path::new(env!("CARGO_MANIFEST_DIR")), command);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{command}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The stated command of `COMMANDS` that is exactly `line`.
fn stated(line: &str) -> &'static str {
    let found = COMMANDS.iter().find(|(command, _)| *command == line);
    found.expect("a README command").0
}

// "On success `validate` exits 0 and writes nothing to stdout; notices go to
// stderr." Here the modules are found through `IX_SCHEMA_PATH` only, as the README offers, on a host that has no
// default module root.
#[trace("NFR-006-AC-4")]
#[test]
fn a_successful_validate_with_ix_schema_path_writes_nothing_to_stdout() {
    let command = stated(r#"quire validate --scope . "spec/**/*.md""#);
    let world = World::new(command);
    let root = world.dir.path();
    fs::remove_dir_all(root.join("home/.ix")).expect("no default module root");
    let output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(world.work())
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .env("HOME", root.join("home"))
        .env("IX_SCHEMA_PATH", root.join("modules"))
        .output()
        .expect("run sh");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{command}: {stderr}");
    assert!(output.stdout.is_empty(), "{command}: output on success");
}

// The specification documents of this repository call the section
// "Acceptance Criteria", with no other section whose title starts so.
#[trace("NFR-006-AC-4")]
#[test]
fn the_acceptance_lookup_example_finds_the_acceptance_criteria() {
    let command = stated(
        r#"quire lookup spec/functional/FR-001.md --heading "Acceptance Criteria" --content"#,
    );
    let world = World::new(command);
    let end = DOC.find("## Acceptance\n\n").expect("the extra section");
    write(&world.work().join("spec/functional/FR-001.md"), &DOC[..end]);
    let output = world.run(command);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{command}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("FR-001-AC-1"));
}

const LEAN_ID: &str = "ix://example/rules/FR-001-AC-1";
/// A module whose one trace target mints the criteria of an FR.
const PROCESS_MODULE: &str = "name: process-module\nmanifest_version: 1.0.0\nversion: 0.0.1\n\
    artifact_types:\n- name: FR\ntraceability:\n  trace_targets:\n  - name: acceptance-criterion\n\
    \x20   archetype: FR\n    section: Acceptance Criteria\n    id_column: ID\n\
    \x20 obligations:\n  - name: acceptance-criterion\n    target: acceptance-criterion\n\
    \x20   statement_column: Criteria\n    method_column: Verification\n";

fn git(directory: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(directory)
        .args([
            "-c",
            "user.name=Quire",
            "-c",
            "user.email=quire@example.test",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git output")
}

// "Lean claims come only from an `ix-trace-lean` export of the Git `HEAD` of
// `./rules`, passed with `--lean-traces`."
#[trace("NFR-006-AC-4")]
#[test]
fn the_readme_lean_trace_example_names_the_theorem() {
    let found: Vec<String> = readme_commands("## Commands", "## Install")
        .into_iter()
        .filter(|line| line.starts_with("quire trace --repo"))
        .collect();
    let written = "quire trace --repo example/rules=./rules --module /path/to/process-module \
                   --lean-traces lean-bindings.json --id ix://example/rules/FR-001-AC-1";
    assert_eq!(found, [written], "the README's Lean example changed");

    let world = World::new(written);
    let work = world.work();
    let rules = work.join("rules");
    write(&work.join("process-module/manifest.yaml"), PROCESS_MODULE);
    write(
        &rules.join("spec/FR-001.md"),
        "---\nid: FR-001\ntype: FR\n---\n## Acceptance Criteria\n\n\
         | ID | Criteria | Verification |\n|----|----------|--------------|\n\
         | FR-001-AC-1 | It holds. | Proof |\n",
    );
    write(
        &rules.join("Proof.lean"),
        "namespace Demo\ntheorem holds : True := True.intro\nend Demo\n",
    );
    git(&rules, &["init", "-q", "--object-format=sha1"]);
    git(&rules, &["add", "spec", "Proof.lean"]);
    git(&rules, &["commit", "-qm", "rules"]);
    let export = serde_json::json!({
        "schema": "ix-trace-lean.bindings/v1",
        "revision": git(&rules, &["rev-parse", "HEAD"]).trim(),
        "toolchain": {"version": "4.36.0", "commit": "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9"},
        "modules": [{
            "module": "Proof",
            "path": "Proof.lean",
            "bindings": [{
                "theorem": [{"kind": "string", "value": "Demo"}, {"kind": "string", "value": "holds"}],
                "criterion_id": LEAN_ID,
                "line": 2
            }]
        }]
    });
    write(&work.join("lean-bindings.json"), &export.to_string());

    // The one placeholder of the example.
    let command = written.replace("/path/to/process-module", "./process-module");
    let output = world.run(&command);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{command}: {stderr}");
    assert!(
        stdout.contains("Proof.lean") && stdout.contains("holds"),
        "{command}: {stdout}{stderr}"
    );
}
