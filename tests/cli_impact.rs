//! Process-boundary tests for `quire impact` (FR-049).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

struct Repo {
    dir: TempDir,
    base: String,
    head: String,
}

fn repository(with_non_rust_change: bool) -> Repo {
    repository_with_dependency_revisions(with_non_rust_change, "old-pin", "new-pin")
}

fn repository_with_dependency_revisions(
    with_non_rust_change: bool,
    old_revision: &str,
    new_revision: &str,
) -> Repo {
    let dir = TempDir::new().expect("temporary repository");
    let root = dir.path();
    write(root, "manifest.yaml", module_manifest());
    write(
        root,
        "spec/FR-900.md",
        "---\nid: FR-900\ntitle: Impact fixture\n---\n\n## Acceptance Criteria\n\n| ID | Criterion |\n| --- | --- |\n| FR-900-AC-1 | The fixture criterion is available. |\n\n## Rejected suggestions\n\n| ID | Suggestion |\n| --- | --- |\n| FR-900-AC-9 | This is not an acceptance criterion. |\n",
    );
    write(
        root,
        "src/lib.rs",
        "#[implements(\"FR-900-AC-1\")]\npub fn target() { let _value = 1; }\n\
         #[implements(\"FR-900-AC-1\")]\npub fn sibling() {}\n",
    );
    write(
        root,
        "tests/impact.rs",
        "#[trace(\"FR-900-AC-1\")]\n#[test]\nfn selected_impact_test() { target(); }\n",
    );
    write(root, "Cargo.lock", &cargo_lock(old_revision));
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Impact test"]);
    git(
        root,
        &["config", "user.email", "impact-test@example.invalid"],
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    let base = git(root, &["rev-parse", "HEAD"]);

    write(
        root,
        "src/lib.rs",
        "#[implements(\"FR-900-AC-1\")]\npub fn target() { let _value = 2; }\n\
         #[implements(\"FR-900-AC-1\")]\npub fn sibling() {}\n",
    );
    if with_non_rust_change {
        write(
            root,
            "src/Changed.kt",
            "final class Changed { int value() { return 2; } }\n",
        );
    }
    write(root, "Cargo.lock", &cargo_lock(new_revision));
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "head"]);
    let head = git(root, &["rev-parse", "HEAD"]);
    Repo { dir, base, head }
}

fn cargo_lock(revision: &str) -> String {
    format!(
        "[[package]]\nname = \"quire-rs\"\nversion = \"0.63.2\"\nsource = \"git+https://github.com/agent-ix/quire-rs?rev={revision}#{revision}\"\n"
    )
}

fn module_manifest() -> &'static str {
    r#"name: impact-fixture
manifest_version: 1.0.0
version: 0.0.1
artifact_types: []
traceability:
  trace_targets: []
  trace_tags:
    markers:
    - name: rust-trace
      language: rust
      pattern: '#\[trace\(([^)]*)\)\]'
      template: '#[trace({ids})]'
    implements:
    - name: rust-implements
      language: rust
      pattern: '#\[implements\(([^)]*)\)\]'
      template: '#[implements({ids})]'
      syntax: rust_attribute
"#
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).expect("create fixture directory");
    fs::write(path, contents).expect("write fixture file");
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("git output is UTF-8")
        .trim()
        .to_owned()
}

fn run(repo: &Repo, format: &str, extra: &[&str]) -> std::process::Output {
    let mut command = quire();
    command
        // Local Git object operations remain available; remote protocols are
        // denied so an accidental fetch makes this process-boundary test fail.
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args([
            "impact",
            "--repo",
            repo.dir.path().to_str().unwrap(),
            "--base",
            &repo.base,
            "--head",
            &repo.head,
            "--caller-depth",
            "2",
            "--format",
            format,
        ])
        .args(extra);
    command.output().expect("run quire impact")
}

/// A directory that goes first on `PATH` and stands in for `git` while
/// `quire impact` materializes its snapshots.
#[cfg(unix)]
struct Shims(TempDir);

#[cfg(unix)]
impl Shims {
    fn new() -> Self {
        Self(TempDir::new().expect("shim directory"))
    }

    /// Installs `name` with the shell `body`. `cp` writes the executable, so
    /// this process never holds a write descriptor that a concurrent spawn
    /// could inherit and turn into "text file busy".
    fn add(&self, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let source = self.0.path().join(format!("{name}.source"));
        let target = self.0.path().join(name);
        fs::write(&source, format!("#!/bin/sh\n{body}")).expect("write shim source");
        let copied = Command::new("cp")
            .args([&source, &target])
            .status()
            .expect("run cp");
        assert!(copied.success(), "copy shim {name}");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).expect("chmod shim");
    }

    /// A `git` that runs the real one, except that `subcommand` runs `instead`.
    fn add_git(&self, subcommand: &str, instead: &str) {
        let real = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|directory| directory.join("git"))
            .find(|candidate| candidate.is_file())
            .expect("git on PATH");
        let real = real.display();
        self.add(
            "git",
            &format!(
                "for argument in \"$@\"; do\n\
                 if [ \"$argument\" = {subcommand} ]; then\n\
                 {instead}\n\
                 fi\n\
                 done\n\
                 exec '{real}' \"$@\"\n"
            ),
        );
    }

    fn run(&self, repo: &Repo, extra: &[&str]) -> std::process::Output {
        let inherited = std::env::var_os("PATH").expect("PATH");
        let path = std::env::join_paths(
            std::iter::once(self.0.path().to_path_buf()).chain(std::env::split_paths(&inherited)),
        )
        .expect("join PATH");
        let mut command = quire();
        command
            .env("PATH", path)
            .args(["impact", "--format", "json", "--repo"])
            .arg(repo.dir.path())
            .args(["--base", &repo.base, "--head", &repo.head])
            .args(extra);
        command.output().expect("run quire impact")
    }
}

#[cfg(unix)]
#[test]
#[trace("FR-049-AC-3")]
fn it_impact_reports_the_status_and_stderr_of_a_failed_git_cat_file() {
    let repo = repository(false);
    let shims = Shims::new();
    shims.add_git("cat-file", "echo 'shim git cat-file failed' >&2\nexit 9");

    let output = shims.run(&repo, &[]);

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    for expected in [
        "git cat-file",
        &repo.base,
        "exit status: 9",
        "shim git cat-file failed",
    ] {
        assert!(stderr.contains(expected), "missing {expected}: {stderr}");
    }
}

#[test]
#[trace("FR-049-AC-2")]
fn it_impact_json_and_human_reports_required_fields_filters_and_reasons() {
    let repo = repository(false);
    let json_run = run(&repo, "json", &[]);
    assert!(
        json_run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_run.stderr)
    );
    let report: Value = serde_json::from_slice(&json_run.stdout).expect("impact JSON");
    for field in [
        "base_revision",
        "head_revision",
        "changed_files",
        "changed_symbols",
        "unmapped_changes",
        "selected_tests",
        "related_implementations",
        "selection_complete",
        "findings",
        "caller_search",
    ] {
        assert!(report.get(field).is_some(), "missing JSON field {field}");
    }
    assert!(
        report.get("caller_searches").is_none(),
        "the public key is caller_search"
    );
    let selected = report["selected_tests"].as_array().unwrap();
    let test = selected
        .iter()
        .find(|test| test["filter"] == "selected_impact_test")
        .expect("bound test filter");
    assert_eq!(test["filter_kind"], "rust_test_name", "{test}");
    assert!(test["reasons"].to_string().contains("implemented_id"));
    assert!(report["related_implementations"]
        .to_string()
        .contains("sibling"));

    let human_run = run(&repo, "human", &[]);
    assert!(human_run.status.success());
    let human = String::from_utf8_lossy(&human_run.stdout);
    assert!(
        human.contains("(Rust test name: selected_impact_test)"),
        "{human}"
    );
    assert!(human.contains("reasons="), "{human}");
    assert!(human.contains("Related implementation"), "{human}");
}

#[test]
#[trace("FR-049-AC-3")]
#[trace("FR-049-AC-4")]
fn it_impact_reports_unsupported_source_and_incomplete_status() {
    let repo = repository(true);
    let output = run(&repo, "json", &[]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    assert_eq!(report["selection_complete"], false);
    let findings = report["findings"].to_string();
    assert!(findings.contains("unsupported_source"), "{findings}");
    assert!(findings.contains("src/Changed.kt"), "{findings}");
    assert!(!report.to_string().contains("confidence"), "{report}");

    let human = run(&repo, "human", &[]);
    assert!(human.status.success());
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(human.contains("Selection complete: false"), "{human}");
    assert!(human.contains("UnsupportedSource"), "{human}");
    assert!(
        human.contains(
            "Not analysed src/Changed.kt: impact analysis does not read this kind of source file"
        ),
        "{human}"
    );
    assert!(
        human.contains("Languages analysed: rust (1 file)\n"),
        "{human}"
    );
    assert_eq!(statuses(&report, "src/Changed.kt"), ["uncovered_language"]);
    assert_eq!(statuses(&report, "src/lib.rs"), ["analyzed", "analyzed"]);
}

#[test]
#[trace("FR-049-AC-7")]
fn it_impact_json_is_byte_identical_for_identical_inputs() {
    let repo = repository(false);
    let first = run(&repo, "json", &[]);
    let second = run(&repo, "json", &[]);
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);
}

#[test]
#[trace("FR-049-CON-4")]
fn it_impact_does_not_modify_the_analyzed_repository() {
    let repo = repository(false);
    let root = repo.dir.path();
    git(
        root,
        &[
            "remote",
            "add",
            "origin",
            "https://network-disabled.invalid/quire-impact-fixture.git",
        ],
    );
    let before_head = git(root, &["rev-parse", "HEAD"]);
    let before_status = git(root, &["status", "--porcelain"]);
    let output = run(&repo, "json", &[]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(git(root, &["rev-parse", "HEAD"]), before_head);
    assert_eq!(git(root, &["status", "--porcelain"]), before_status);
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_findings_are_opt_in_and_fail_only_when_requested() {
    let mut repo = repository(false);
    let clean = run(&repo, "json", &["--check-tags", "--fail-on-tag-findings"]);
    assert!(
        clean.status.success(),
        "ordinary requirement documents expose criterion IDs: {}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let clean_report: Value = serde_json::from_slice(&clean.stdout).expect("impact JSON");
    assert!(clean_report["findings"].as_array().unwrap().is_empty());

    let root = repo.dir.path();
    write(
        root,
        "src/lib.rs",
        "#[implements(\"FR-900-AC-9\")]\npub fn rejected_suggestion_link() {}\n",
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "rejected suggestion link"]);
    repo.head = git(root, &["rev-parse", "HEAD"]);
    let rejected = run(&repo, "json", &["--check-tags", "--fail-on-tag-findings"]);
    assert!(!rejected.status.success());
    let rejected_report: Value = serde_json::from_slice(&rejected.stdout).expect("impact JSON");
    assert!(rejected_report["findings"]
        .to_string()
        .contains("unresolved_id"));

    write(
        root,
        "src/lib.rs",
        "pub fn target() { let _value = 3; }\n\
         pub fn missing_link() { let _value = 4; }\n\
         #[implements(\"FR-999-AC-1\")]\n\
         pub fn invalid_link() { let _value = 5; }\n\
         #[implements(\"FR-901-AC-1\")]\n\
         pub fn unavailable_link() { let _value = 6; }\n\
         #[trace(\"FR-900-AC-1\")]\n\
         pub fn nonbinding_link() { let _value = 7; }\n",
    );
    write(
        root,
        "spec/FR-901-AC-1.md",
        "This document has no frontmatter.\n",
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "tag findings"]);
    repo.head = git(root, &["rev-parse", "HEAD"]);

    let default = run(&repo, "json", &[]);
    assert!(default.status.success());
    let default_report: Value = serde_json::from_slice(&default.stdout).expect("impact JSON");
    assert!(default_report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|finding| {
            !matches!(
                finding["kind"].as_str(),
                Some(
                    "unlinked_symbol"
                        | "unresolved_id"
                        | "unavailable_specification"
                        | "non_binding_marker"
                )
            )
        }));

    let checked = run(&repo, "json", &["--check-tags"]);
    assert!(checked.status.success());
    let checked_report: Value = serde_json::from_slice(&checked.stdout).expect("impact JSON");
    let findings = checked_report["findings"].to_string();
    assert!(findings.contains("unlinked_symbol"), "{findings}");
    assert!(findings.contains("unresolved_id"), "{findings}");
    assert!(findings.contains("unavailable_specification"), "{findings}");
    assert!(findings.contains("non_binding_marker"), "{findings}");

    let failed = run(&repo, "json", &["--check-tags", "--fail-on-tag-findings"]);
    assert!(!failed.status.success());
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(stderr.contains("requirement link findings"), "{stderr}");

    let invalid = run(&repo, "json", &["--fail-on-tag-findings"]);
    assert!(!invalid.status.success());
}

struct DependencyFixture {
    upstream: TempDir,
    old_revision: String,
    new_revision: String,
    updated_repo: Repo,
}

/// A local repository whose lockfile moves `quire-rs` between two revisions of a local upstream
/// repository, with one adapter that calls a changed upstream function and one test that reaches it.
fn dependency_fixture() -> DependencyFixture {
    let upstream = TempDir::new().expect("temporary upstream repository");
    let upstream_root = upstream.path();
    write(
        upstream_root,
        "Cargo.toml",
        "[package]\nname = \"quire-rs\"\nversion = \"0.63.2\"\nedition = \"2024\"\n",
    );
    write(
        upstream_root,
        "src/lib.rs",
        "pub fn changed_api() { let _value = 1; }\npub fn unrelated_api() { let _value = 1; }\n",
    );
    write(
        upstream_root,
        "spec/FR-940.md",
        "# Upstream API\n\nOld behavior.\n",
    );
    write(upstream_root, "schema/adapter.json", "{\"version\":1}\n");
    git(upstream_root, &["init", "-q", "-b", "main"]);
    git(upstream_root, &["config", "user.name", "Impact test"]);
    git(
        upstream_root,
        &["config", "user.email", "impact-test@example.invalid"],
    );
    git(upstream_root, &["add", "-A"]);
    git(upstream_root, &["commit", "-q", "-m", "upstream base"]);
    let old_revision = git(upstream_root, &["rev-parse", "HEAD"]);
    write(
        upstream_root,
        "src/lib.rs",
        "pub fn changed_api() { let _value = 2; }\npub fn unrelated_api() { let _value = 2; }\n",
    );
    write(
        upstream_root,
        "spec/FR-940.md",
        "# Upstream API\n\nNew behavior.\n",
    );
    write(upstream_root, "schema/adapter.json", "{\"version\":2}\n");
    git(upstream_root, &["add", "-A"]);
    git(upstream_root, &["commit", "-q", "-m", "upstream head"]);
    let new_revision = git(upstream_root, &["rev-parse", "HEAD"]);

    let repo = repository_with_dependency_revisions(false, &old_revision, &new_revision);
    let root = repo.dir.path();
    write(
        root,
        "src/lib.rs",
        "#[implements(\"FR-900-AC-1\")]\npub fn adapter() { quire_rs::changed_api(); }\n#[implements(\"FR-900-AC-1\")]\npub fn second_adapter() { quire_rs::changed_api(); }\n",
    );
    write(
        root,
        "tests/impact.rs",
        "#[trace(\"FR-900-AC-1\")]\n#[test]\nfn selected_impact_test() { adapter(); }\n",
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "adapter"]);
    let updated_head = git(root, &["rev-parse", "HEAD"]);
    let updated_repo = Repo {
        dir: repo.dir,
        base: repo.base,
        head: updated_head,
    };
    DependencyFixture {
        upstream,
        old_revision,
        new_revision,
        updated_repo,
    }
}

#[test]
#[trace("FR-049-AC-6")]
fn it_impact_reports_dependency_move_chain_and_unavailable_upstream() {
    let DependencyFixture {
        upstream,
        old_revision,
        new_revision,
        updated_repo,
    } = dependency_fixture();
    let upstream_root = upstream.path();

    let output = run(
        &updated_repo,
        "json",
        &[
            "--dependency-move",
            upstream_root.to_str().unwrap(),
            &old_revision,
            &new_revision,
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    let movement = &report["dependency_moves"][0];
    assert_eq!(movement["old_revision"], old_revision);
    assert_eq!(movement["new_revision"], new_revision);
    assert!(movement["upstream_changes"]
        .to_string()
        .contains("changed_api"));
    assert!(movement["upstream_changes"]
        .to_string()
        .contains("spec/FR-940.md"));
    assert!(movement["upstream_changes"]
        .to_string()
        .contains("schema/adapter.json"));
    assert!(movement["local_references"].to_string().contains("adapter"));
    assert!(movement["local_references"]
        .to_string()
        .contains("second_adapter"));
    assert!(movement["selected_tests"]
        .to_string()
        .contains("selected_impact_test"));
    assert!(movement["uncovered"].to_string().contains("unrelated_api"));

    let human = run(
        &updated_repo,
        "human",
        &[
            "--dependency-move",
            upstream_root.to_str().unwrap(),
            &old_revision,
            &new_revision,
        ],
    );
    assert!(human.status.success());
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(human.contains("Dependency move"), "{human}");
    assert!(human.contains("changed_api"), "{human}");
    assert!(human.contains("spec/FR-940.md"), "{human}");
    assert!(human.contains("schema/adapter.json"), "{human}");
    assert!(
        human.contains("Local reference src/lib.rs#adapter upstream_path=src/lib.rs upstream_reference=changed_api"),
        "{human}"
    );
    assert!(
        human.contains("Local reference src/lib.rs#second_adapter upstream_path=src/lib.rs upstream_reference=changed_api"),
        "{human}"
    );
    assert!(human.contains("| call path "), "{human}");
    assert!(human.contains("Unmatched upstream change"), "{human}");

    let unavailable = run(
        &updated_repo,
        "json",
        &[
            "--dependency-move",
            upstream_root.to_str().unwrap(),
            "not-a-revision",
            &new_revision,
        ],
    );
    assert!(unavailable.status.success());
    let report: Value = serde_json::from_slice(&unavailable.stdout).expect("impact JSON");
    let movement = &report["dependency_moves"][0];
    assert_eq!(movement["unresolved"], true);
    assert!(movement["unavailable_upstream"]
        .to_string()
        .contains("base"));
    assert!(movement["upstream_changes"].as_array().unwrap().is_empty());
}

/// Commits `source` as `src/lib.rs` on top of the fixture and returns the repository
/// with that commit as its head.
fn with_head_source(mut repo: Repo, source: &str) -> Repo {
    let root = repo.dir.path();
    write(root, "src/lib.rs", source);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "tag fixture"]);
    repo.head = git(root, &["rev-parse", "HEAD"]);
    repo
}

const LINKED_TARGET: &str = "#[implements(\"FR-900-AC-1\")]\npub fn target() { let _value = 2; }\n\
     #[implements(\"FR-900-AC-1\")]\npub fn sibling() {}\n";

/// Runs the tag check and returns its `tag_check` entries and the whole process output.
fn tag_check(repo: &Repo, extra: &[&str]) -> (Vec<Value>, std::process::Output) {
    let mut args = vec!["--check-tags"];
    args.extend_from_slice(extra);
    let output = run(repo, "json", &args);
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    let entries = report["tag_check"]["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("tag_check.entries missing: {report}"))
        .clone();
    (entries, output)
}

fn only_kind(entries: &[Value], kind: &str) -> Value {
    assert_eq!(entries.len(), 1, "exactly one entry expected: {entries:?}");
    assert_eq!(entries[0]["kind"], kind, "{entries:?}");
    entries[0].clone()
}

fn one_of_kind(entries: &[Value], kind: &str) -> Value {
    let matching: Vec<&Value> = entries
        .iter()
        .filter(|entry| entry["kind"] == kind)
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "exactly one {kind} entry expected: {entries:?}"
    );
    matching[0].clone()
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_presents_a_missing_link_with_its_symbol_and_reason() {
    let repo = with_head_source(
        repository(false),
        &format!("{LINKED_TARGET}pub fn missing_link() {{ let _value = 4; }}\n"),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = only_kind(&entries, "missing_link");
    assert_eq!(entry["path"], "src/lib.rs");
    assert_eq!(entry["symbol"], "missing_link");
    assert!(entry["reason_chain"]
        .to_string()
        .contains("no requirement link"));

    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Missing link: src/lib.rs#missing_link"),
        "{human}"
    );
    assert!(
        human.contains("Tag check scope: the changed files in rust (1 file)\n"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_presents_an_invalid_id() {
    let repo = with_head_source(
        repository(false),
        &format!("{LINKED_TARGET}#[implements(\"FR-999-AC-1\")]\npub fn invalid_link() {{ let _value = 5; }}\n"),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = only_kind(&entries, "invalid_id");
    assert_eq!(entry["trace_id"], "FR-999-AC-1");
    assert_eq!(entry["path"], "src/lib.rs");
    assert_eq!(entry["symbol"], "invalid_link");
    assert_eq!(entry["side"], "head");
    assert!(entry.get("source_line").is_none(), "{entry}");
    assert!(entry["reason_chain"]
        .to_string()
        .contains("no specification artifact"));

    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Invalid id: FR-999-AC-1 in src/lib.rs"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_presents_an_unverifiable_id() {
    let repo = repository(false);
    write(
        repo.dir.path(),
        "spec/FR-901-AC-1.md",
        "This document has no frontmatter.\n",
    );
    let repo = with_head_source(
        repo,
        &format!("{LINKED_TARGET}#[implements(\"FR-901-AC-1\")]\npub fn unavailable_link() {{ let _value = 6; }}\n"),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = only_kind(&entries, "unverifiable_id");
    assert_eq!(entry["trace_id"], "FR-901-AC-1");
    assert_eq!(entry["symbol"], "unavailable_link");
    assert_eq!(entry["side"], "head");
    assert!(entry["reason_chain"]
        .to_string()
        .contains("could not be read"));

    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Unverifiable id: FR-901-AC-1 in src/lib.rs"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_takes_each_id_a_lost_page_states() {
    let repo = repository(false);
    write(
        repo.dir.path(),
        "spec/lost.md",
        "# FR-901\n\n| FR-902-AC-1 | It holds |\n",
    );
    let repo = with_head_source(
        repo,
        &format!("{LINKED_TARGET}#[implements(\"FR-902-AC-1\")]\npub fn unavailable_link() {{ let _value = 6; }}\n"),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = only_kind(&entries, "unverifiable_id");
    assert_eq!(entry["trace_id"], "FR-902-AC-1");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_takes_the_requirement_id_of_a_broken_page_name() {
    let repo = repository(false);
    write(
        repo.dir.path(),
        "spec/FR-902-title.md",
        "---\nid: [\n---\nThis page states no id.\n",
    );
    let repo = with_head_source(
        repo,
        &format!("{LINKED_TARGET}#[implements(\"FR-902-AC-1\")]\npub fn unavailable_link() {{ let _value = 6; }}\n"),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = only_kind(&entries, "unverifiable_id");
    assert_eq!(entry["trace_id"], "FR-902-AC-1");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_presents_non_binding_attributes_including_path_qualified() {
    let repo = with_head_source(
        repository(false),
        &format!(
            "{LINKED_TARGET}#[trace(\"FR-900-AC-1\")]\npub fn nonbinding_link() {{ let _value = 7; }}\n"
        ),
    );
    let (entries, _) = tag_check(&repo, &[]);
    let entry = one_of_kind(&entries, "non_binding_attribute");
    assert_eq!(
        one_of_kind(&entries, "missing_link")["symbol"],
        "nonbinding_link"
    );
    assert_eq!(entry["trace_id"], "FR-900-AC-1");
    assert_eq!(entry["symbol"], "nonbinding_link");
    assert_eq!(entry["side"], "head");
    assert_eq!(
        entry["line"], 5,
        "the engine's mention line is the display line"
    );

    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Non-binding attribute: FR-900-AC-1 at src/lib.rs:"),
        "{human}"
    );

    let qualified = with_head_source(
        repository(false),
        &format!(
            "{LINKED_TARGET}#[ix_trace_rs::implements(\"FR-900-AC-1\")]\npub fn qualified_link() {{ let _value = 8; }}\n"
        ),
    );
    let (entries, _) = tag_check(&qualified, &[]);
    let entry = one_of_kind(&entries, "non_binding_attribute");
    assert_eq!(
        one_of_kind(&entries, "missing_link")["symbol"],
        "qualified_link"
    );
    assert_eq!(entry["symbol"], "qualified_link");
    assert_eq!(entry["side"], "head");
    assert_eq!(entry["line"], 5);
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_clean_fixture_has_no_entries_and_passes_the_failing_option() {
    let repo = with_head_source(
        repository(false),
        &LINKED_TARGET.replace("_value = 2", "_value = 3"),
    );
    let (entries, output) = tag_check(&repo, &["--fail-on-tag-findings"]);
    assert!(entries.is_empty(), "{entries:?}");
    assert!(output.status.success());

    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(human.contains("Tag check: no findings"), "{human}");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_output_is_absent_without_the_option() {
    let repo = with_head_source(
        repository(false),
        &format!("{LINKED_TARGET}pub fn missing_link() {{ let _value = 4; }}\n"),
    );
    let output = run(&repo, "json", &[]);
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    assert!(report.get("tag_check").is_none());
}

/// Commits `base_source` and then `head_source` as `src/lib.rs` on top of the fixture
/// and returns the repository with those two commits as its base and head.
fn with_base_and_head(repo: Repo, base_source: &str, head_source: &str) -> Repo {
    let mut repo = with_head_source(repo, base_source);
    repo.base = repo.head.clone();
    with_head_source(repo, head_source)
}

fn of_kind(entries: &[Value], kind: &str) -> Vec<Value> {
    entries
        .iter()
        .filter(|entry| entry["kind"] == kind)
        .cloned()
        .collect()
}

fn sides_of(entries: &[Value]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| entry["side"].as_str().unwrap_or("<none>").to_owned())
        .collect()
}

fn symbols_of(entries: &[Value]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| entry["symbol"].as_str().unwrap_or("<none>").to_owned())
        .collect()
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_shows_the_engines_symbol_side_and_line_for_each_revision() {
    let base = "pub fn target() { let _value = 1; }\n\
                #[ix_trace_rs::implements(\"FR-900-AC-1\")]\n\
                pub fn moved() { let _value = 1; }\n";
    let head = "pub fn target() { let _value = 1; }\n\
                pub fn unrelated() { let _value = 2; }\n\
                pub fn pad() {}\n\
                pub fn pad_more() {}\n\
                #[ix_trace_rs::implements(\"FR-900-AC-1\")]\n\
                pub fn moved() { let _value = 2; }\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    let nonbinding = of_kind(&entries, "non_binding_attribute");
    assert_eq!(nonbinding.len(), 2, "{entries:?}");
    let place = |side: &str| -> (String, u64) {
        let entry = nonbinding
            .iter()
            .find(|entry| entry["side"] == side)
            .unwrap_or_else(|| panic!("no {side} entry: {entries:?}"));
        assert_eq!(entry["symbol"], "moved", "{entries:?}");
        assert!(entry.get("source_line").is_none(), "{entry}");
        (entry["symbol"].to_string(), entry["line"].as_u64().unwrap())
    };
    assert_eq!(place("base").1, 2, "{entries:?}");
    assert_eq!(place("head").1, 5, "{entries:?}");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_names_the_base_side_for_a_removed_symbol() {
    let base = "#[implements(\"FR-999-AC-1\")]\npub fn removed() {}\n";
    let head = "pub fn kept() {}\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    let invalid = of_kind(&entries, "invalid_id");
    assert_eq!(invalid.len(), 1, "{entries:?}");
    assert_eq!(invalid[0]["symbol"], "removed", "{entries:?}");
    assert_eq!(invalid[0]["side"], "base", "{entries:?}");
    let human = run(&repo, "human", &["--check-tags"]);
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Affected changed symbol: removed (base)"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_names_the_changed_symbol_that_carries_the_invalid_id() {
    let base = "#[implements(\"FR-999-AC-1\")]\npub fn a() {}\n\
                pub fn b() { let _value = 0; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 0; }\n";
    let head = "#[implements(\"FR-999-AC-1\")]\npub fn a() {}\n\
                pub fn b() { let _value = 1; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 1; }\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    let invalid = of_kind(&entries, "invalid_id");
    assert_eq!(symbols_of(&invalid), vec!["c", "c"], "{entries:?}");
    assert_eq!(sides_of(&invalid), vec!["base", "head"], "{entries:?}");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_lists_every_changed_symbol_with_the_same_invalid_id() {
    let base = "#[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 0; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn d() { let _value = 0; }\n";
    let head = "#[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 1; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn d() { let _value = 1; }\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    let invalid = of_kind(&entries, "invalid_id");
    assert_eq!(
        symbols_of(&invalid),
        vec!["c", "c", "d", "d"],
        "{entries:?}"
    );
    assert_eq!(
        sides_of(&invalid),
        vec!["base", "head", "base", "head"],
        "{entries:?}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_does_not_match_an_id_that_is_a_prefix_of_another() {
    let base = "#[implements(\"FR-999-AC-10\")]\npub fn a() {}\n\
                pub fn b() { let _value = 0; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 0; }\n";
    let head = "#[implements(\"FR-999-AC-10\")]\npub fn a() {}\n\
                pub fn b() { let _value = 1; }\n\
                #[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 1; }\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    let short: Vec<Value> = of_kind(&entries, "invalid_id")
        .into_iter()
        .filter(|entry| entry["trace_id"] == "FR-999-AC-1")
        .collect();
    assert_eq!(symbols_of(&short), vec!["c", "c"], "{entries:?}");
    assert_eq!(sides_of(&short), vec!["base", "head"], "{entries:?}");
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_tag_check_presents_identical_findings_once() {
    let base = "#[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 0; }\n\
                pub fn missing() { let _value = 0; }\n";
    let head = "#[implements(\"FR-999-AC-1\")]\npub fn c() { let _value = 1; }\n\
                pub fn missing() { let _value = 1; }\n";
    let repo = with_base_and_head(repository(false), base, head);
    let (entries, _) = tag_check(&repo, &[]);
    assert_eq!(of_kind(&entries, "missing_link").len(), 1, "{entries:?}");
    assert_eq!(of_kind(&entries, "invalid_id").len(), 2, "{entries:?}");
    let mut unique: Vec<String> = entries.iter().map(Value::to_string).collect();
    unique.dedup();
    assert_eq!(unique.len(), entries.len(), "{entries:?}");
}

fn dependency_args(fixture: &DependencyFixture) -> [String; 4] {
    [
        "--dependency-move".to_owned(),
        fixture.upstream.path().to_str().unwrap().to_owned(),
        fixture.old_revision.clone(),
        fixture.new_revision.clone(),
    ]
}

fn run_with(repo: &Repo, format: &str, extra: &[String]) -> std::process::Output {
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    run(repo, format, &extra)
}

#[test]
#[trace("FR-049-AC-6")]
fn it_impact_dependency_move_json_gives_every_selected_test_a_runner_filter() {
    let fixture = dependency_fixture();
    let output = run_with(&fixture.updated_repo, "json", &dependency_args(&fixture));
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    let selected = report["dependency_moves"][0]["selected_tests"]
        .as_array()
        .unwrap();
    assert!(!selected.is_empty());
    for test in selected {
        assert_eq!(
            test["filter"], test["test_symbol"],
            "the filter is the qualified test name the Rust runner matches: {test}"
        );
    }
    assert_eq!(selected[0]["filter"], "selected_impact_test");
}

#[test]
#[trace("FR-049-AC-6")]
fn it_impact_dependency_move_human_lists_each_test_with_its_filter_and_reason_chain() {
    let fixture = dependency_fixture();
    let output = run_with(&fixture.updated_repo, "human", &dependency_args(&fixture));
    assert!(output.status.success());
    let human = String::from_utf8_lossy(&output.stdout);
    assert!(
        human.contains(&format!(
            "Dependency move quire-rs {} -> {}",
            fixture.old_revision, fixture.new_revision
        )),
        "{human}"
    );
    assert!(
        human.contains("Selected test filter=selected_impact_test (tests/impact.rs)"),
        "{human}"
    );
    assert!(
        human.contains(&format!(
            "    Reason: {} -> {} | upstream src/lib.rs item changed_api | local src/lib.rs#adapter | call path selected_impact_test > adapter",
            fixture.old_revision, fixture.new_revision
        )),
        "{human}"
    );
    assert!(
        human.contains("Unmatched upstream change src/lib.rs items=[\"unrelated_api\"]"),
        "{human}"
    );
    assert!(
        human.contains("Tests that are not listed are not shown to be unaffected"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-6")]
#[trace("FR-049-AC-7")]
fn it_impact_dependency_move_output_is_byte_identical_for_identical_inputs() {
    let fixture = dependency_fixture();
    let args = dependency_args(&fixture);
    for format in ["json", "human"] {
        let first = run_with(&fixture.updated_repo, format, &args);
        let second = run_with(&fixture.updated_repo, format, &args);
        assert!(first.status.success());
        assert_eq!(first.stdout, second.stdout, "{format} output differs");
    }
}

#[test]
#[trace("FR-049-AC-6")]
fn it_impact_dependency_move_human_marks_an_unavailable_upstream_not_as_no_impact() {
    let fixture = dependency_fixture();
    let args = [
        "--dependency-move".to_owned(),
        fixture.upstream.path().to_str().unwrap().to_owned(),
        "not-a-revision".to_owned(),
        fixture.new_revision.clone(),
    ];
    let output = run_with(&fixture.updated_repo, "human", &args);
    assert!(output.status.success());
    let human = String::from_utf8_lossy(&output.stdout);
    assert!(human.contains("Unavailable upstream: base"), "{human}");
    assert!(
        human.contains("Dependency move result is unresolved"),
        "{human}"
    );
    assert!(!human.contains("Selected test filter="), "{human}");
}

const UNLINKED: &str = "pub fn nolink() { let _v = 2; }\n";
const LINKED: &str = "#[implements(\"FR-900-AC-1\")]\npub fn target() { let _v = 1; }\n";

/// A committed project with one linked Rust function under `prefix`.
fn project(prefix: &str) -> TempDir {
    let dir = TempDir::new().expect("temporary repository");
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Impact test"]);
    git(
        root,
        &["config", "user.email", "impact-test@example.invalid"],
    );
    write(root, &format!("{prefix}manifest.yaml"), module_manifest());
    write(
        root,
        &format!("{prefix}spec/FR-900.md"),
        "---\nid: FR-900\ntitle: x\n---\n\n## Acceptance Criteria\n\n| ID | Criterion |\n| --- | --- |\n| FR-900-AC-1 | x |\n",
    );
    write(root, &format!("{prefix}src/lib.rs"), LINKED);
    dir
}

fn commit(root: &Path) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "c"]);
    git(root, &["rev-parse", "HEAD"])
}

fn append(root: &Path, relative: &str, bytes: &[u8]) {
    let mut contents = fs::read(root.join(relative)).unwrap_or_default();
    contents.extend_from_slice(bytes);
    fs::write(root.join(relative), contents).expect("append to fixture file");
}

/// `quire impact` of the last commit with the tag gate on.
fn gate(repo: &Path) -> (Option<i32>, Value) {
    let output = quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD"])
        .args(["--check-tags", "--fail-on-tag-findings", "--format", "json"])
        .arg("--repo")
        .arg(repo)
        .output()
        .expect("run quire impact");
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (output.status.code(), report)
}

fn not_analysed(report: &Value) -> Vec<String> {
    report["not_analysed"]
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .map(|entry| entry["path"].as_str().expect("path").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn assert_finds_unlinked(code: Option<i32>, report: &Value) {
    assert_eq!(code, Some(1), "{report}");
    assert!(
        report["findings"].to_string().contains("nolink"),
        "{report}"
    );
}

#[test]
#[trace("FR-049-AC-5")]
fn it_impact_gate_fails_on_an_unlinked_function() {
    let dir = project("");
    commit(dir.path());
    append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    let (code, report) = gate(dir.path());
    assert_finds_unlinked(code, &report);
}

#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_source_file_that_is_not_utf8() {
    for bad_in_base in [true, false] {
        let dir = project("");
        if bad_in_base {
            append(dir.path(), "src/lib.rs", b"// \xe9\n");
        }
        commit(dir.path());
        append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
        if !bad_in_base {
            append(dir.path(), "src/lib.rs", b"// \xe9\n");
        }
        commit(dir.path());

        let (code, report) = gate(dir.path());

        assert_eq!(code, Some(1), "bad_in_base={bad_in_base} {report}");
        assert_eq!(report["selection_complete"], false, "{report}");
        assert_eq!(not_analysed(&report), ["src/lib.rs"], "{report}");
        assert!(report["not_analysed"].to_string().contains("UTF-8"));
    }
}

#[test]
#[trace("FR-049-AC-11")]
fn it_impact_ignores_export_attributes() {
    let report_under = |attributes: &str| {
        let dir = project("");
        write(dir.path(), ".gitattributes", attributes);
        append(dir.path(), "src/lib.rs", b"// $Format:%H$\n");
        commit(dir.path());
        append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
        commit(dir.path());
        let (code, report) = gate(dir.path());
        assert_finds_unlinked(code, &report);
        assert!(not_analysed(&report).is_empty(), "{report}");
        ["changed_symbols", "unmapped_changes"].map(|key| report[key].clone())
    };
    let plain = report_under("");
    for attributes in ["src export-ignore\n", "src/lib.rs export-subst\n"] {
        assert_eq!(report_under(attributes), plain, "{attributes}");
    }
}

#[test]
#[trace("FR-049-AC-12")]
fn it_impact_of_a_subdirectory_is_that_of_the_top() {
    let dir = project("svc/");
    write(dir.path(), "manifest.yaml", module_manifest());
    commit(dir.path());
    append(dir.path(), "svc/src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    let top = gate(dir.path());
    assert_finds_unlinked(top.0, &top.1);
    assert_eq!(gate(&dir.path().join("svc")), top);
}

#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_gate_names_every_source_file_it_does_not_analyse() {
    for name in [
        "n.cxx",
        "n.hh",
        "n.hxx",
        "n.lean",
        "n.pyi",
        "n.kt",
        "n.sh",
        "n.qsl",
        "n.native",
        "n.ipp",
        "n.inl",
        "n.tpp",
        "n.tcc",
        "n.c++",
        "n.cppm",
        "N.CXX",
        "n.adb",
        "n.ads",
        "n.f90",
        "n.F",
        "n.sv",
        "n.svh",
        "n.v",
        "n.vhd",
        "n.vhdl",
        "n.S",
        "n.asm",
        "n.cu",
        "n.cl",
        "n.groovy",
        "n.st",
        "n.scl",
        "n.bash",
        "n.zsh",
        "n.h++",
        "n.ixx",
        "n.inc",
        "n.bats",
        "n.robot",
        "n.resource",
        "n.feature",
        "n.story",
        "n.hurl",
        "n.slt",
        "n.phpt",
        "n.t",
        "n.test",
    ] {
        let dir = project("");
        commit(dir.path());
        let path = format!("src/{name}");
        write(dir.path(), &path, "x\n");
        commit(dir.path());
        let (code, report) = gate(dir.path());
        assert_eq!(code, Some(1), "{name} {report}");
        assert_eq!(report["selection_complete"], false, "{name} {report}");
        assert_eq!(not_analysed(&report), [path], "{report}");
    }
}

#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_gate_passes_over_named_files_that_are_not_source() {
    let dir = project("");
    commit(dir.path());
    let names = ["a \"quoted\" name.md", "caf\u{e9}.txt", "with space.toml"];
    for name in names {
        write(dir.path(), name, "x\n");
    }
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(not_analysed(&report), names, "{report}");

    let human = quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD", "--repo"])
        .arg(dir.path())
        .output()
        .expect("run quire impact");
    let human = String::from_utf8_lossy(&human.stdout);
    for name in names {
        assert!(human.contains(&format!("Not analysed {name}: ")), "{human}");
    }
}

#[test]
#[trace("FR-049-AC-9")]
fn it_impact_gate_checks_both_sides_of_a_rename() {
    let dir = project("");
    append(dir.path(), "src/lib.rs", UNLINKED.as_bytes());
    commit(dir.path());
    fs::rename(
        dir.path().join("src/lib.rs"),
        dir.path().join("src/a b \u{e9}.rs"),
    )
    .expect("rename");
    commit(dir.path());
    let (code, report) = gate(dir.path());
    assert_finds_unlinked(code, &report);
    let changed = report["changed_symbols"].to_string();
    assert!(changed.contains("src/lib.rs"), "{changed}");
    assert!(changed.contains("src/a b \u{e9}.rs"), "{changed}");
}

#[cfg(unix)]
#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_names_symbolic_links_and_submodules() {
    let dir = project("");
    let base = commit(dir.path());
    std::os::unix::fs::symlink("lib.rs", dir.path().join("src/link.rs")).expect("link");
    git(
        dir.path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{base},vendor"),
        ],
    );
    git(dir.path(), &["add", "src/link.rs"]);
    git(dir.path(), &["commit", "-q", "-m", "link and submodule"]);

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(not_analysed(&report), ["src/link.rs", "vendor"], "{report}");
    let reasons = report["not_analysed"].to_string();
    assert!(reasons.contains("symbolic link"), "{reasons}");
    assert!(reasons.contains("submodule"), "{reasons}");
}

/// The gate over a commit that only points the link `link` somewhere else.
#[cfg(unix)]
fn gate_of_a_moved_link(link: &str, from: &str, to: &str) -> (Option<i32>, Value) {
    let dir = project("");
    for file in ["v1/a.rs", "v2/a.rs", "v1.md", "v2.md"] {
        write(dir.path(), file, "\n");
    }
    std::os::unix::fs::symlink(from, dir.path().join(link)).expect("link");
    commit(dir.path());
    fs::remove_file(dir.path().join(link)).expect("unlink");
    std::os::unix::fs::symlink(to, dir.path().join(link)).expect("relink");
    commit(dir.path());
    gate(dir.path())
}

#[cfg(unix)]
#[test]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_moved_link_that_may_hold_source() {
    for (from, to) in [
        ("../v1", "../v2"),
        ("../v1.md", "../v2"),
        ("../v1.md", "../gone"),
        ("../v1.md", "../../outside.md"),
        ("../v1.md", "../v1/a.rs"),
    ] {
        let (code, report) = gate_of_a_moved_link("src/platform", from, to);
        assert_eq!(code, Some(1), "{from} {to} {report}");
        assert_eq!(report["selection_complete"], false, "{from} {to} {report}");
        assert_eq!(not_analysed(&report), ["src/platform"], "{report}");
    }
    let (code, report) = gate_of_a_moved_link("src/platform", "../v1.md", "../v2.md");
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(not_analysed(&report), ["src/platform"], "{report}");
}

#[cfg(unix)]
#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-15")]
fn it_impact_analyses_a_file_with_a_backslash_in_its_name() {
    let dir = project("");
    commit(dir.path());
    write(dir.path(), "src/a\\b.rs", UNLINKED);
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_finds_unlinked(code, &report);
    assert!(not_analysed(&report).is_empty(), "{report}");
    let changed = report["changed_symbols"].to_string();
    assert!(changed.contains("src/a\\\\b.rs"), "{changed}");
}

#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_source_file_it_cannot_extract() {
    let dir = project("");
    commit(dir.path());
    append(dir.path(), "src/lib.rs", b"pub fn broken( {\n");
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(not_analysed(&report), ["src/lib.rs"], "{report}");
    assert!(
        report["not_analysed"]
            .to_string()
            .contains("extraction failed in the head revision"),
        "{report}"
    );
}

#[test]
#[trace("FR-049-AC-3")]
#[trace("FR-049-AC-16")]
fn it_impact_names_an_unchanged_file_it_cannot_read() {
    let dir = project("");
    fs::create_dir_all(dir.path().join("tests")).expect("directory");
    for name in ["tests/old.c", "tests/old.rs"] {
        write(dir.path(), name, "");
        append(dir.path(), name, b"// \xe9\n");
    }
    commit(dir.path());
    append(dir.path(), "notes.txt", b"x\n");
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
    assert_eq!(
        not_analysed(&report),
        ["notes.txt", "tests/old.c", "tests/old.rs"],
        "{report}"
    );
}

#[test]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_changed_submodule_alone() {
    let dir = project("");
    let base = commit(dir.path());
    git(
        dir.path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{base},vendor"),
        ],
    );
    git(dir.path(), &["commit", "-q", "-m", "submodule"]);

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
}

#[test]
#[trace("FR-049-AC-13")]
fn it_impact_invalid_input_exits_three() {
    let dir = project("");
    commit(dir.path());
    commit(dir.path());
    let not_a_repository = TempDir::new().expect("directory");
    for (repo, base, head) in [
        (dir.path(), "nope", "HEAD"),
        (dir.path(), "HEAD", "HEAD"),
        (not_a_repository.path(), "HEAD~1", "HEAD"),
        (&dir.path().join("absent"), "HEAD~1", "HEAD"),
    ] {
        let output = quire()
            .args(["impact", "--base", base, "--head", head, "--repo"])
            .arg(repo)
            .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
            .output()
            .expect("run quire impact");
        assert_eq!(output.status.code(), Some(3), "{base} {head} {repo:?}");
    }
}

#[test]
#[trace("FR-049-AC-14")]
fn it_impact_names_an_upstream_file_it_cannot_read() {
    let repo = repository(false);
    let upstream = project("");
    let old = commit(upstream.path());
    append(upstream.path(), "src/lib.rs", b"// \xe9\n");
    write(upstream.path(), "notes.md", "");
    append(upstream.path(), "notes.md", b"\xe9\n");
    let new = commit(upstream.path());

    let output = run(
        &repo,
        "json",
        &[
            "--dependency-move",
            upstream.path().to_str().unwrap(),
            &old,
            &new,
        ],
    );

    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    let movement = &report["dependency_moves"][0];
    assert_eq!(
        not_analysed(movement),
        ["notes.md", "src/lib.rs"],
        "{movement}"
    );
    assert_eq!(movement["unresolved"], true, "{movement}");
    let changes = movement["upstream_changes"].to_string();
    assert!(!changes.contains("src/lib.rs"), "{changes}");

    let human = run(
        &repo,
        "human",
        &[
            "--dependency-move",
            upstream.path().to_str().unwrap(),
            &old,
            &new,
        ],
    );
    let human = String::from_utf8_lossy(&human.stdout);
    assert!(
        human.contains("Not analysed upstream src/lib.rs: "),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_script_without_an_ending() {
    let dir = project("");
    commit(dir.path());
    write(dir.path(), "tools/deploy", "#!/bin/sh\nexit 0\n");
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
    assert_eq!(not_analysed(&report), ["tools/deploy"], "{report}");
}

#[test]
#[trace("FR-049-AC-10")]
fn it_impact_gate_passes_over_files_of_no_known_source_language() {
    let dir = project("");
    commit(dir.path());
    let names = ["CMakeLists.txt", "LICENSE", "Makefile"];
    for name in names {
        write(dir.path(), name, "x\n");
    }
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(not_analysed(&report), names, "{report}");
    for entry in report["not_analysed"].as_array().expect("entries") {
        assert_eq!(
            entry["reason"], "its ending is not that of a known source language",
            "{report}"
        );
    }
}

#[cfg(target_os = "linux")]
fn bad_name() -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    Path::new("src").join(std::ffi::OsStr::from_bytes(b"a\xff.rs"))
}

#[cfg(target_os = "linux")]
#[test]
#[trace("FR-049-AC-9")]
#[trace("FR-049-AC-10")]
fn it_impact_gate_fails_on_a_changed_file_whose_name_is_not_utf8() {
    let dir = project("");
    commit(dir.path());
    fs::write(dir.path().join(bad_name()), UNLINKED).expect("write");
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
    assert_eq!(not_analysed(&report), ["src/a\u{fffd}.rs"], "{report}");
}

#[cfg(target_os = "linux")]
#[test]
#[trace("FR-049-AC-16")]
fn it_impact_names_an_unchanged_file_whose_name_is_not_utf8() {
    let dir = project("");
    fs::write(dir.path().join(bad_name()), UNLINKED).expect("write");
    commit(dir.path());
    append(dir.path(), "notes.txt", b"x\n");
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
    assert_eq!(
        not_analysed(&report),
        ["notes.txt", "src/a\u{fffd}.rs"],
        "{report}"
    );
}

/// The dependency move from `old` to `new` of the upstream folder `upstream`.
fn movement(upstream: &Path, old: &str, new: &str) -> Value {
    let repo = repository(false);
    let output = run(
        &repo,
        "json",
        &["--dependency-move", upstream.to_str().unwrap(), old, new],
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
    report["dependency_moves"][0].clone()
}

#[cfg(target_os = "linux")]
#[test]
#[trace("FR-049-AC-14")]
fn it_impact_names_an_upstream_link_and_name_it_does_not_analyse() {
    let upstream = project("");
    let root = upstream.path();
    write(root, "schemas/v1.json", "{}\n");
    write(root, "schemas/v2.json", "{}\n");
    std::os::unix::fs::symlink("v1.json", root.join("schemas/current.json")).expect("link");
    let old = commit(root);
    fs::remove_file(root.join("schemas/current.json")).expect("unlink");
    std::os::unix::fs::symlink("v2.json", root.join("schemas/current.json")).expect("relink");
    fs::write(root.join(bad_name()), UNLINKED).expect("write");
    let new = commit(root);

    let movement = movement(root, &old, &new);

    assert_eq!(
        not_analysed(&movement),
        ["schemas/current.json", "src/a\u{fffd}.rs"],
        "{movement}"
    );
    assert_eq!(movement["unresolved"], true, "{movement}");
}

#[test]
#[trace("FR-049-AC-14")]
fn it_impact_leaves_an_unchanged_upstream_file_out_of_the_move() {
    let upstream = project("");
    let root = upstream.path();
    write(root, "tests/old.rs", "");
    append(root, "tests/old.rs", b"// \xe9\n");
    let old = commit(root);
    append(root, "src/lib.rs", UNLINKED.as_bytes());
    let new = commit(root);

    let movement = movement(root, &old, &new);

    assert!(not_analysed(&movement).is_empty(), "{movement}");
}

#[test]
#[trace("FR-049-AC-17")]
fn it_impact_reads_the_named_crate_folder_as_the_upstream_package() {
    let upstream = project("");
    let root = upstream.path();
    write(root, "Cargo.toml", "[package]\nname = \"bar\"\n");
    write(root, "crates/foo/Cargo.toml", "[package]\nname = \"foo\"\n");
    write(root, "crates/foo/src/lib.rs", "pub fn foo_api() {}\n");
    let old = commit(root);
    write(
        root,
        "crates/foo/src/lib.rs",
        "pub fn foo_api() { let _v = 1; }\n",
    );
    append(root, "src/lib.rs", UNLINKED.as_bytes());
    let new = commit(root);

    let movement = movement(&root.join("crates/foo"), &old, &new);

    assert_eq!(movement["dependency"], "foo", "{movement}");
    let changed: Vec<&str> = movement["upstream_changes"]
        .as_array()
        .expect("changes")
        .iter()
        .map(|change| change["path"].as_str().expect("path"))
        .collect();
    assert_eq!(changed, ["src/lib.rs"], "{movement}");
}

#[cfg(unix)]
#[test]
#[trace("FR-049-AC-13")]
fn it_impact_refuses_a_repository_it_may_not_read_with_two() {
    use std::os::unix::fs::PermissionsExt;
    let outer = TempDir::new().expect("directory");
    let repo = outer.path().join("repo");
    fs::create_dir(&repo).expect("repository folder");
    let mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("permissions");
    };
    for locked in [repo.as_path(), outer.path()] {
        mode(locked, 0o000);
        let output = quire()
            .args(["impact", "--base", "HEAD~1", "--head", "HEAD", "--repo"])
            .arg(&repo)
            .output()
            .expect("run quire impact");
        mode(locked, 0o700);
        assert_eq!(output.status.code(), Some(2), "{locked:?}");
    }
}

#[test]
#[trace("FR-049-AC-13")]
fn it_impact_refuses_an_invalid_tree_entry_with_three() {
    let dir = project("");
    let root = dir.path();
    commit(root);
    let blob = git(root, &["rev-parse", "HEAD:src/lib.rs"]);
    let entries = format!(
        "{}\n100644 blob {blob}\t.git\n",
        git(root, &["ls-tree", "HEAD"])
    );
    let mut child = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("mktree")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("git mktree");
    std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), entries.as_bytes())
        .expect("write entries");
    let tree = child.wait_with_output().expect("git mktree");
    let tree = String::from_utf8(tree.stdout).expect("tree id");
    let commit_id = git(
        root,
        &["commit-tree", tree.trim(), "-p", "HEAD", "-m", "bad"],
    );

    let output = quire()
        .args(["impact", "--base", "HEAD", "--head", &commit_id, "--repo"])
        .arg(root)
        .output()
        .expect("run quire impact");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains(".git"), "{stderr}");
}

/// A module that declares both tag relations in every language that impact
/// analysis covers.
const EVERY_LANGUAGE: &str = r#"name: impact-fixture
manifest_version: 1.0.0
version: 0.0.1
artifact_types: []
traceability:
  trace_targets: []
  trace_tags:
    markers:
    - name: rust-trace
      language: rust
      pattern: '#\[trace\(((?:\s*"[^"]*"\s*,?)+)\)\]'
      template: '#[trace({ids})]'
    - name: python-trace
      language: python
      pattern: '@pytest\.mark\.trace\(((?:\s*"[^"]*"\s*,?)+)\)'
      template: '@pytest.mark.trace({ids})'
    - name: typescript-trace
      language: typescript
      pattern: '\btrace\(((?:\s*"[^"]*"\s*,?)+)\)'
      template: 'trace({ids})'
    - name: c-trace
      language: c
      syntax: comment
      pattern: '//\s*trace:\s*(FR-[0-9]+-AC-[0-9]+)$'
    - name: csharp-trace
      language: csharp
      syntax: csharp_attribute
      pattern: 'Trace\("(FR-[0-9]+-AC-[0-9]+)"\)'
    - name: java-trace
      language: java
      syntax: java_annotation
      pattern: '@Trace\("(FR-[0-9]+-AC-[0-9]+)"\)'
    - name: cpp-trace
      language: cpp
      syntax: comment
      pattern: '//\s*trace:\s*(FR-[0-9]+-AC-[0-9]+)$'
    implements:
    - name: rust-implements
      language: rust
      syntax: rust_attribute
      pattern: '#\[implements\(((?:\s*"[^"]*"\s*,?)+)\)\]'
      template: '#[implements({ids})]'
    - name: python-implements
      language: python
      syntax: python_decorator
      pattern: '\A@implements\(((?:\s*"[^"]*"\s*,?)+)\)'
      template: '@implements({ids})'
    - name: typescript-implements
      language: typescript
      syntax: typescript_wrapper
      pattern: '\Aimplementing\(((?:\s*"[^"]*"\s*,?)+)\)'
      template: 'implementing({ids})'
    - name: c-implements
      language: c
      syntax: comment
      pattern: '//\s*implements:\s*(FR-[0-9]+-AC-[0-9]+)$'
    - name: csharp-implements
      language: csharp
      syntax: csharp_attribute
      pattern: 'Implements\("(FR-[0-9]+-AC-[0-9]+)"\)'
    - name: java-implements
      language: java
      syntax: java_annotation
      pattern: '@Implements\("(FR-[0-9]+-AC-[0-9]+)"\)'
    - name: cpp-implements
      language: cpp
      syntax: comment
      pattern: '//\s*implements:\s*(FR-[0-9]+-AC-[0-9]+)$'
"#;

const UNITY_TEST: &str = "#include \"unity.h\"\nvoid setUp(void) {}\nvoid tearDown(void) {}\n\
     // trace: FR-900-AC-1\nvoid test_lamp(void) {\n  TEST_ASSERT_TRUE(1);\n}\n\
     int main(void) {\n  UNITY_BEGIN();\n  RUN_TEST(test_lamp);\n  return UNITY_END();\n}\n";
const GOOGLE_TEST: &str =
    "#include <gtest/gtest.h>\n\n// trace: FR-900-AC-1\nTEST(Lamp, HasLevel) {}\n";
const PYTHON_TEST: &str = "@pytest.mark.trace(\"FR-900-AC-1\")\ndef test_lamp():\n    pass\n";
const TYPESCRIPT_TEST: &str = "it(\"has a level\", () => {\n  trace(\"FR-900-AC-1\");\n});\n";
const RUST_TEST: &str = "#[trace(\"FR-900-AC-1\")]\n#[test]\nfn lamp_test() {}\n";
const CSHARP_TEST: &str =
    "public class LampTests\n{\n    [Fact, Trace(\"FR-900-AC-1\")]\n    public void HasLevel() { }\n}\n";

const JAVA_TEST: &str =
    "class LampTest {\n  @Test\n  @Trace(\"FR-900-AC-1\")\n  void hasLevel() { }\n}\n";

/// A project whose module reads the tags of every covered language.
fn project_of_every_language() -> TempDir {
    let dir = project("");
    write(dir.path(), "manifest.yaml", EVERY_LANGUAGE);
    dir
}

/// The human report of the last commit, with the tag check.
fn human_check(repo: &Path) -> String {
    let output = quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD"])
        .args(["--check-tags", "--repo"])
        .arg(repo)
        .output()
        .expect("run quire impact");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The engine's status of `path` on each side it reports.
fn statuses<'a>(report: &'a Value, path: &str) -> Vec<&'a str> {
    report["changed_files"]
        .as_array()
        .expect("changed_files")
        .iter()
        .filter(|file| file["path"] == path)
        .map(|file| file["status"].as_str().expect("status"))
        .collect()
}

/// `(path, reason)` of each changed path the tag check did not check.
fn not_checked(report: &Value) -> Vec<(&str, &str)> {
    report["tag_check"]["not_checked"]
        .as_array()
        .expect("tag_check.not_checked")
        .iter()
        .map(|entry| {
            (
                entry["path"].as_str().expect("path"),
                entry["reason"].as_str().expect("reason"),
            )
        })
        .collect()
}

#[test]
#[trace("FR-049-AC-1", "FR-049-AC-18")]
fn it_impact_selects_the_tests_of_every_covered_language() {
    let implementations = [
        (
            "src/lamp.h",
            "// implements: FR-900-AC-1\nstatic inline int level(void) { return V; }\n",
        ),
        (
            "src/lamp.c",
            "// implements: FR-900-AC-1\nint level(void) { return V; }\n",
        ),
        (
            "src/lamp.hpp",
            "// implements: FR-900-AC-1\ninline int level() { return V; }\n",
        ),
        (
            "src/lamp.cpp",
            "// implements: FR-900-AC-1\nint level() { return V; }\n",
        ),
        (
            "src/lamp.py",
            "@implements(\"FR-900-AC-1\")\ndef level():\n    return V\n",
        ),
        (
            "src/lamp.ts",
            "export const level = implementing(\"FR-900-AC-1\")(() => V);\n",
        ),
        (
            "src/lamp.js",
            "export const level = implementing(\"FR-900-AC-1\")(() => V);\n",
        ),
        (
            "src/lamp.rs",
            "#[implements(\"FR-900-AC-1\")]\npub fn level() -> i32 { V }\n",
        ),
        (
            "src/Lamp.cs",
            "[Implements(\"FR-900-AC-1\")]\npublic static class Lamp\n{\n    [Implements(\"FR-900-AC-1\")]\n    public static int Level() => V;\n}\n",
        ),
        (
            "src/Lamp.java",
            "@Implements(\"FR-900-AC-1\")\nclass Lamp {\n  @Implements(\"FR-900-AC-1\")\n  static int level() { return V; }\n}\n",
        ),
    ];
    for (path, source) in implementations {
        let dir = project_of_every_language();
        let root = dir.path();
        write(root, "tests/lamp.c", UNITY_TEST);
        write(root, "tests/lamp.cpp", GOOGLE_TEST);
        write(root, "tests/lamp.cs", CSHARP_TEST);
        write(root, "tests/lamp.java", JAVA_TEST);
        write(root, "tests/lamp.rs", RUST_TEST);
        for ending in ["cts", "mjs", "mts", "ts"] {
            write(root, &format!("tests/lamp.test.{ending}"), TYPESCRIPT_TEST);
        }
        write(root, "tests/test_lamp.py", PYTHON_TEST);
        write(root, path, &source.replace('V', "1"));
        commit(root);
        write(root, path, &source.replace('V', "2"));
        commit(root);

        let (code, report) = gate(root);

        assert_eq!(code, Some(0), "{path} {report}");
        assert_eq!(report["selection_complete"], true, "{path} {report}");
        assert_eq!(
            statuses(&report, path),
            ["analyzed", "analyzed"],
            "{report}"
        );
        let selected: Vec<(&str, &str, Option<&str>)> = report["selected_tests"]
            .as_array()
            .expect("selected_tests")
            .iter()
            .map(|test| {
                (
                    test["path"].as_str().expect("path"),
                    test["filter_kind"].as_str().expect("filter_kind"),
                    test["filter"].as_str(),
                )
            })
            .collect();
        assert_eq!(
            selected,
            [
                ("tests/lamp.c", "inexpressible", None),
                ("tests/lamp.cpp", "google_test_name", Some("Lamp.HasLevel")),
                (
                    "tests/lamp.cs",
                    "dotnet_test_filter",
                    Some("FullyQualifiedName~LampTests.HasLevel")
                ),
                ("tests/lamp.java", "java_method", Some("LampTest#hasLevel")),
                ("tests/lamp.rs", "rust_test_name", Some("lamp_test")),
                ("tests/lamp.test.cts", "title_pattern", Some("has a level")),
                ("tests/lamp.test.mjs", "title_pattern", Some("has a level")),
                ("tests/lamp.test.mts", "title_pattern", Some("has a level")),
                ("tests/lamp.test.ts", "title_pattern", Some("has a level")),
                (
                    "tests/test_lamp.py",
                    "pytest_node_id",
                    Some("tests/test_lamp.py::test_lamp")
                ),
            ],
            "{path}"
        );

        let human = human_check(root);
        for expected in [
            "Selected test tests/lamp.c#test_lamp (no filter selects this test: run the whole file)",
            "Selected test tests/lamp.cpp#Lamp.HasLevel (--gtest_filter=Lamp.HasLevel)",
            "Selected test tests/lamp.cs#LampTests.HasLevel (dotnet test --filter: FullyQualifiedName~LampTests.HasLevel)",
            "Selected test tests/lamp.java#LampTest.hasLevel (Maven Surefire -Dtest='LampTest#hasLevel')",
            "Selected test tests/lamp.rs#lamp_test (Rust test name: lamp_test)",
            "Selected test tests/lamp.test.mjs#has a level (vitest or jest -t: has a level)",
            "Selected test tests/lamp.test.ts#has a level (vitest or jest -t: has a level)",
            "Selected test tests/test_lamp.py#test_lamp (pytest node id: tests/test_lamp.py::test_lamp)",
            "Tag check: no findings",
        ] {
            assert!(human.contains(expected), "{path} {expected}: {human}");
        }
    }
}

#[test]
#[trace("FR-049-AC-19")]
fn it_impact_gate_fails_on_a_tag_that_names_no_requirement_in_every_covered_language() {
    let c_code = "// implements: FR-900-AC-1\nint level(void) {\n  return 1;\n}\n";
    let cases = [
        ("tests/lamp.c", UNITY_TEST, "c", "test_lamp"),
        ("tests/lamp.cpp", GOOGLE_TEST, "cpp", "Lamp.HasLevel"),
        ("tests/lamp.cc", GOOGLE_TEST, "cpp", "Lamp.HasLevel"),
        ("tests/lamp.cs", CSHARP_TEST, "csharp", "LampTests.HasLevel"),
        ("tests/lamp.java", JAVA_TEST, "java", "LampTest.hasLevel"),
        (
            "tests/lamp.test.ts",
            TYPESCRIPT_TEST,
            "typescript",
            "has a level",
        ),
        ("tests/test_lamp.py", PYTHON_TEST, "python", "test_lamp"),
        ("tests/lamp.rs", RUST_TEST, "rust", "lamp_test"),
        ("src/lamp.c", c_code, "c", "level"),
        ("src/lamp.h", c_code, "c", "level"),
        ("src/lamp.cxx", c_code, "cpp", "level"),
        ("src/lamp.hh", c_code, "cpp", "level"),
        ("src/lamp.hpp", c_code, "cpp", "level"),
        ("src/lamp.hxx", c_code, "cpp", "level"),
    ];
    for (path, source, language, symbol) in cases {
        let gate_with = |id: &str| {
            let dir = project_of_every_language();
            commit(dir.path());
            write(dir.path(), path, &source.replace("FR-900-AC-1", id));
            commit(dir.path());
            let (code, report) = gate(dir.path());
            (code, report, human_check(dir.path()))
        };

        let (code, report, human) = gate_with("FR-999-AC-1");
        assert_eq!(code, Some(1), "{path} {report}");
        let entries = report["tag_check"]["entries"].as_array().expect("entries");
        let entry = only_kind(entries, "invalid_id");
        assert_eq!(entry["trace_id"], "FR-999-AC-1", "{path} {entry}");
        assert_eq!(entry["path"], path, "{entry}");
        assert_eq!(entry["symbol"], symbol, "{path} {entry}");
        assert!(
            human.contains(&format!("Invalid id: FR-999-AC-1 in {path}")),
            "{human}"
        );

        let (code, report, human) = gate_with("FR-900-AC-1");
        assert_eq!(code, Some(0), "{path} {report}");
        assert_eq!(not_checked(&report), [], "{path}");
        assert!(
            human.contains(&format!(
                "Tag check scope: the changed files in {language} (1 file)\n"
            )),
            "{path} {human}"
        );
        assert!(human.contains("Tag check: no findings\n"), "{path} {human}");
    }
}

#[test]
#[trace("FR-049-AC-4", "FR-049-AC-20")]
fn it_impact_tag_check_does_not_call_an_unchecked_file_clean() {
    let dir = project_of_every_language();
    commit(dir.path());
    write(dir.path(), "src/Changed.kt", "final class Changed {}\n");
    write(dir.path(), "tools/deploy.sh", "exit 0\n");
    commit(dir.path());
    let unchecked = [
        (
            "src/Changed.kt",
            "impact analysis does not read this kind of source file",
        ),
        (
            "tools/deploy.sh",
            "impact analysis does not cover shell source",
        ),
    ];

    let (code, report) = gate(dir.path());
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(not_checked(&report), unchecked, "{report}");
    assert_eq!(
        report["tag_check"]["coverage"], "no changed source file",
        "{report}"
    );
    let human = human_check(dir.path());
    assert!(human.contains("Languages analysed: none\n"), "{human}");
    for (path, reason) in unchecked {
        let line = format!("Tag check: not checked {path}: {reason}\n");
        assert!(human.contains(&line), "{line}: {human}");
    }
    assert!(!human.contains("no findings"), "{human}");
    assert!(!human.contains("nothing found"), "{human}");

    // Beside a checked file the unchecked ones are still named.
    write(dir.path(), "src/Changed.kt", "final class Changed2 {}\n");
    write(
        dir.path(),
        "src/lib.rs",
        &LINKED.replace("_v = 1", "_v = 2"),
    );
    commit(dir.path());
    let human = human_check(dir.path());
    assert!(
        human.contains("Languages analysed: rust (1 file)\n"),
        "{human}"
    );
    assert!(
        human.contains("Tag check: not checked src/Changed.kt: "),
        "{human}"
    );
    assert!(
        human.contains("Tag check: nothing found in the other changed source files\n"),
        "{human}"
    );
    assert!(!human.contains("no findings"), "{human}");
}

#[test]
#[trace("FR-049-AC-4", "FR-049-AC-9", "FR-049-AC-20")]
fn it_impact_names_a_file_that_was_read_only_in_part() {
    for (path, source, expected) in [
        (
            "src/lamp.c",
            "// implements: FR-900-AC-1\nint level(void) {\n  int x = ;\n  return 1;\n}\n",
            "",
        ),
        // Without the include of its framework this is no test.
        (
            "tests/lamp.cpp",
            "// trace: FR-900-AC-1\nTEST(Lamp, HasLevel) {}\n",
            "uncounted-test",
        ),
    ] {
        let dir = project_of_every_language();
        commit(dir.path());
        write(dir.path(), path, source);
        commit(dir.path());

        let (code, report) = gate(dir.path());

        assert_eq!(code, Some(1), "{path} {report}");
        assert_eq!(report["selection_complete"], false, "{path} {report}");
        assert_eq!(statuses(&report, path), ["partly_analyzed"], "{report}");
        assert_eq!(not_analysed(&report), [path], "{report}");
        let gaps = not_checked(&report);
        assert_eq!(gaps.len(), 1, "{report}");
        let (_, reason) = gaps[0];
        assert!(
            reason.starts_with("only a part was read in the head revision: "),
            "{reason}"
        );
        assert!(reason.contains(expected), "{path} {reason}");
        let human = human_check(dir.path());
        assert!(
            human.contains(&format!("Not analysed {path}: only a part was read")),
            "{human}"
        );
        assert!(human.contains("Languages analysed: none\n"), "{human}");
        assert!(!human.contains("no findings"), "{human}");
    }
}

#[test]
#[trace("FR-049-AC-20")]
fn it_impact_gate_fails_on_a_language_whose_tags_the_model_does_not_declare() {
    for (path, source) in [
        ("tests/test_lamp.py", PYTHON_TEST),
        ("src/settings.py", "LEVEL = 1\n"),
    ] {
        // The module of `project` declares Rust forms only.
        let dir = project("");
        commit(dir.path());
        write(dir.path(), path, source);
        commit(dir.path());

        let (code, report) = gate(dir.path());

        assert_eq!(code, Some(1), "{path} {report}");
        assert!(not_analysed(&report).is_empty(), "{path} {report}");
        assert_eq!(
            not_checked(&report),
            [(
                path,
                "the traceability model declares no verifies and no implements tag form for python"
            )],
            "{report}"
        );
        let human = human_check(dir.path());
        assert!(
            human.contains("Languages analysed: python (1 file)\n"),
            "{human}"
        );
        assert!(!human.contains("no findings"), "{human}");
    }
}

#[test]
#[trace("FR-049-AC-3", "FR-049-AC-21")]
fn it_impact_says_that_callers_were_not_searched_outside_rust() {
    let dir = project_of_every_language();
    commit(dir.path());
    write(dir.path(), "src/lamp.c", "int level(void) { return 1; }\n");
    commit(dir.path());

    let output = quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD"])
        .args(["--caller-depth", "2", "--repo"])
        .arg(dir.path())
        .output()
        .expect("run quire impact");

    let human = String::from_utf8_lossy(&output.stdout);
    assert!(human.contains("Selection complete: false\n"), "{human}");
    assert!(
        human.contains(
            "Caller search src/lamp.c#level: not searched, callers are followed in Rust and Go source only\n"
        ),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-14", "FR-049-AC-22")]
fn it_impact_names_an_upstream_file_in_another_language_than_rust() {
    let upstream = project("");
    let root = upstream.path();
    let old = commit(root);
    write(root, "src/lamp.c", "int level(void) { return 1; }\n");
    let new = commit(root);

    let movement = movement(root, &old, &new);

    assert_eq!(
        movement["not_analysed"],
        serde_json::json!([{
            "path": "src/lamp.c",
            "reason": "dependency moves are analysed in Rust source only",
        }]),
        "{movement}"
    );
    assert_eq!(movement["unresolved"], true, "{movement}");
}

#[test]
#[trace("FR-049-AC-22")]
fn it_impact_leaves_a_move_unresolved_when_a_local_file_is_not_rust() {
    let mut fixture = dependency_fixture();
    let unresolved = |fixture: &DependencyFixture| {
        let output = run_with(&fixture.updated_repo, "json", &dependency_args(fixture));
        let report: Value = serde_json::from_slice(&output.stdout).expect("impact JSON");
        report["dependency_moves"][0]["unresolved"].clone()
    };
    assert_eq!(unresolved(&fixture), false);

    let root = fixture.updated_repo.dir.path();
    write(root, "tests/test_adapter.py", PYTHON_TEST);
    let head = commit(root);
    fixture.updated_repo.head = head;

    assert_eq!(unresolved(&fixture), true);
}

#[test]
#[trace("FR-049-AC-18")]
fn it_impact_names_the_options_of_each_kind_of_cpp_test() {
    let dir = project_of_every_language();
    commit(dir.path());
    write(
        dir.path(),
        "tests/google.cpp",
        "#include <gtest/gtest.h>\nTEST(Lamp, DISABLED_Old) {}\nTEST_P(Rows, Adds) {}\n",
    );
    write(
        dir.path(),
        "tests/group.cpp",
        "#include \"CppUTest/TestHarness.h\"\nTEST(Group, Runs) {}\n",
    );
    commit(dir.path());

    let (_, report) = gate(dir.path());
    let filters: Vec<(&str, &str)> = report["selected_tests"]
        .as_array()
        .expect("selected_tests")
        .iter()
        .map(|test| {
            (
                test["filter_kind"].as_str().expect("filter_kind"),
                test["filter"].as_str().expect("filter"),
            )
        })
        .collect();
    assert_eq!(
        filters,
        [
            ("disabled_google_test_name", "Lamp.DISABLED_Old"),
            ("google_test_name", "*Rows.Adds/*"),
            ("cpputest_arguments", "-sg Group -sn Runs"),
        ],
        "{report}"
    );
    let human = human_check(dir.path());
    for expected in [
        "google.cpp#Lamp.DISABLED_Old (--gtest_also_run_disabled_tests --gtest_filter=Lamp.DISABLED_Old)",
        "google.cpp#Rows.Adds (--gtest_filter='*Rows.Adds/*')",
        "group.cpp#Group.Runs (arguments of its CppUTest program: -sg Group -sn Runs)",
    ] {
        assert!(human.contains(expected), "{expected}: {human}");
    }
}

#[test]
#[trace("FR-049-AC-1", "FR-049-AC-23")]
fn it_impact_leaves_what_stands_between_two_edits_unchanged() {
    let dir = project("");
    let source = "#[implements(\"FR-900-AC-1\")]\npub fn first() -> i32 { V }\n\n\
                  pub fn between() {}\n\n\
                  #[implements(\"FR-900-AC-1\")]\npub fn last() -> i32 { V }\n";
    write(dir.path(), "src/lib.rs", &source.replace('V', "1"));
    commit(dir.path());
    write(dir.path(), "src/lib.rs", &source.replace('V', "2"));
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], true, "{report}");
    assert_eq!(report["unmapped_changes"], serde_json::json!([]));
    let mut changed: Vec<&str> = report["changed_symbols"]
        .as_array()
        .expect("changed_symbols")
        .iter()
        .map(|symbol| symbol["name"].as_str().expect("name"))
        .collect();
    changed.dedup();
    assert_eq!(changed, ["first", "last"], "{report}");
}

#[test]
#[trace("FR-049-AC-5", "FR-049-AC-23")]
fn it_impact_tag_check_has_one_missing_link_for_a_symbol_changed_in_two_places() {
    let dir = project("");
    let source = "pub fn nolink() {\n    let _a = V;\n    let _b = 0;\n    let _c = V;\n}\n";
    write(dir.path(), "src/lib.rs", &source.replace('V', "1"));
    commit(dir.path());
    write(dir.path(), "src/lib.rs", &source.replace('V', "2"));
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    let entries = report["tag_check"]["entries"].as_array().expect("entries");
    let entry = only_kind(entries, "missing_link");
    assert_eq!(entry["symbol"], "nolink", "{entry}");
    assert_eq!(entry["lines"], serde_json::json!({"start": 2, "end": 4}));
}

#[test]
#[trace("FR-049-AC-23")]
fn it_impact_finds_no_changed_line_in_an_empty_file_or_a_mode_change() {
    let dir = project_of_every_language();
    let root = dir.path();
    git(root, &["config", "core.fileMode", "false"]);
    commit(root);
    write(root, "src/__init__.py", "");
    git(root, &["update-index", "--chmod=+x", "src/lib.rs"]);
    commit(root);

    let (code, report) = gate(root);

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], true, "{report}");
    assert_eq!(statuses(&report, "src/__init__.py"), ["analyzed"]);
    assert_eq!(statuses(&report, "src/lib.rs"), ["analyzed", "analyzed"]);
    for empty in ["changed_symbols", "unmapped_changes", "selected_tests"] {
        assert_eq!(report[empty], serde_json::json!([]), "{empty} {report}");
    }
}

/// The gate and the human report of a change of the linked function of `project`,
/// beside the unchanged file `path`.
fn beside(dir: &TempDir, path: &str, contents: &[u8]) -> (Value, String) {
    let root = dir.path();
    write(root, path, "");
    append(root, path, contents);
    commit(root);
    write(root, "src/lib.rs", &LINKED.replace("_v = 1", "_v = 2"));
    commit(root);
    let (code, report) = gate(root);
    assert_eq!(code, Some(0), "{path} {report}");
    assert_eq!(not_checked(&report), [], "{path} {report}");
    assert_eq!(report["tag_check"]["entries"], serde_json::json!([]));
    (report, human_check(root))
}

#[test]
#[trace("FR-049-AC-3", "FR-049-AC-24")]
fn it_impact_names_the_test_tags_that_were_not_read() {
    // A tag behind `cfg_attr` matches the declared form and binds nothing.
    let tagged = b"#[test]\n#[cfg_attr(miri, trace(\"FR-900-AC-1\"))]\nfn lamp_test() {}\n";
    let (report, human) = beside(&project(""), "tests/lamp.rs", tagged);
    assert_eq!(report["selection_complete"], false, "{report}");
    assert!(
        human.contains(
            "Unread test tag: FR-900-AC-1 at tests/lamp.rs:2 in lamp_test: \
             the test could be missing from the selection\n"
        ),
        "{human}"
    );

    // The module of `project` declares Rust forms only.
    let test = b"def test_lamp():\n    pass\n";
    let (report, human) = beside(&project(""), "tests/test_lamp.py", test);
    assert_eq!(report["selection_complete"], false, "{report}");
    assert!(
        human.contains(
            "Unread test tags: the traceability model declares no verifies tag form for python: \
             tests in it could be missing from the selection\n"
        ),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-16", "FR-049-AC-24")]
fn it_impact_lists_an_unchanged_file_it_does_not_read_that_names_the_id() {
    let shell = "unchanged, and it names an id that the selection looks up: \
                 impact analysis does not cover shell source";
    let unread = "unchanged, and it names an id that the selection looks up: \
                      impact analysis does not read this kind of source file";
    let cases: [(&str, &[u8], &str); 9] = [
        ("tests/lamp.sh", b"# FR-900-AC-1\n", shell),
        ("tests/old.sh", b"# \xe9 FR-900-AC-1\n", shell),
        ("tests/lamp_test.rb", b"// FR-900-AC-1\n", unread),
        ("tests/LampTest.kt", b"// fr_900_ac_1\n", unread),
        ("tests/run", b"#!/bin/sh\n# FR-900-AC-1\n", unread),
        ("tests/lamp.bats", b"# FR-900-AC-1\n", unread),
        ("tests/lamp.robot", b"[Tags]  FR-900-AC-1\n", unread),
        ("tests/lamp.feature", b"@FR-900-AC-1\nFeature: x\n", unread),
        ("tests/lamp.swift", b"// FR-900-AC-1\n", unread),
    ];
    for (path, contents, reason) in cases {
        let (report, human) = beside(&project(""), path, contents);
        assert_eq!(report["selection_complete"], false, "{path} {report}");
        assert_eq!(
            report["not_analysed"],
            serde_json::json!([{"path": path, "reason": reason}]),
            "{path}"
        );
        assert!(
            human.contains(&format!("Not analysed {path}: {reason}\n")),
            "{human}"
        );
    }

    let others: [(&str, &[u8]); 3] = [
        ("tests/old.sh", b"# \xe9 FR-900-AC-10\n"),
        ("tests/rows.yaml", b"id: FR-900-AC-1\n"),
        (
            "go.mod",
            b"module example.com/plant\n\n// The driver is pinned for FR-900-AC-1.\n",
        ),
    ];
    for (path, contents) in others {
        let (report, _) = beside(&project(""), path, contents);
        assert_eq!(report["selection_complete"], true, "{path} {report}");
        assert!(not_analysed(&report).is_empty(), "{path} {report}");
    }
}

#[test]
#[trace("FR-049-AC-25")]
fn it_impact_selects_the_tests_that_run_a_changed_fixture() {
    let dir = project_of_every_language();
    let source = "class TestLamp:\n    def setup_method(self):\n        self.n = V\n\n    \
                  def test_level(self):\n        assert self.n\n\ndef test_other():\n    pass\n";
    let path = "tests/test_lamp.py";
    write(dir.path(), path, &source.replace('V', "1"));
    commit(dir.path());
    write(dir.path(), path, &source.replace('V', "2"));
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(shared_test_code(&report), ["TestLamp.test_level"]);
    // Another class can run the fixture, which is no error of a tag.
    assert_eq!(report["selection_complete"], false, "{report}");
    let findings = report["findings"].as_array().expect("findings");
    assert!(!findings.is_empty(), "{report}");
    for finding in findings {
        assert_eq!(finding["kind"], "shared_test_code_changed", "{report}");
        assert_eq!(finding["symbol"], "TestLamp", "{report}");
    }
    assert_eq!(report["tag_check"]["entries"], serde_json::json!([]));
    let human = human_check(dir.path());
    let line = "Shared test code changed: tests/test_lamp.py#TestLamp: \
                run the whole suite, tests that are not selected could use it\n";
    assert_eq!(human.matches(line).count(), 1, "{human}");
    assert!(human.contains("Tag check: no findings\n"), "{human}");
}

/// The tests that the report selects because shared test code changed.
fn shared_test_code(report: &Value) -> Vec<&str> {
    report["selected_tests"]
        .as_array()
        .expect("selected_tests")
        .iter()
        .filter(|test| test["reasons"][0]["kind"] == "shared_test_code")
        .map(|test| test["name"].as_str().expect("name"))
        .collect()
}

#[test]
#[trace("FR-049-AC-25")]
fn it_impact_is_complete_for_a_hook_of_a_block_that_shows_all_its_tests() {
    let dir = project_of_every_language();
    let source = "describe(\"lamp\", () => {\n  beforeEach(() => reset(V));\n\n  \
                  it(\"has a level\", () => {});\n});\n";
    let path = "tests/lamp.test.ts";
    write(dir.path(), path, &source.replace('V', "1"));
    commit(dir.path());
    write(dir.path(), path, &source.replace('V', "2"));
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(0), "{report}");
    assert_eq!(shared_test_code(&report), ["has a level"], "{report}");
    assert_eq!(report["selection_complete"], true, "{report}");
    assert!(!human_check(dir.path()).contains("run the whole suite"));
}

#[test]
#[trace("FR-049-AC-3", "FR-049-AC-25")]
fn it_impact_shows_an_unmapped_line_inside_a_namespace() {
    let dir = project_of_every_language();
    let source = "namespace lamp {\nconstexpr int kLevel = V;\n// implements: FR-900-AC-1\n\
                  int level() { return kLevel; }\n}\n";
    let path = "src/lamp.cpp";
    write(dir.path(), path, &source.replace('V', "1"));
    commit(dir.path());
    write(dir.path(), path, &source.replace('V', "2"));
    commit(dir.path());

    let (_, report) = gate(dir.path());

    assert_eq!(report["selection_complete"], false, "{report}");
    let line = serde_json::json!({"start": 2, "end": 2});
    assert_eq!(
        report["unmapped_changes"],
        serde_json::json!([
            {"path": path, "side": "base", "lines": line},
            {"path": path, "side": "head", "lines": line},
        ])
    );
    let human = human_check(dir.path());
    assert!(
        human.contains("Unmapped src/lamp.cpp Head lines 2-2\n"),
        "{human}"
    );
}

#[test]
#[trace("FR-049-AC-20", "FR-049-AC-26")]
fn it_impact_gate_fails_when_a_deletion_leaves_a_file_it_cannot_read_in_full() {
    let dir = project_of_every_language();
    let path = "tests/lamp.cpp";
    write(dir.path(), path, GOOGLE_TEST);
    commit(dir.path());
    let without_include = GOOGLE_TEST.replacen("#include <gtest/gtest.h>\n", "", 1);
    write(dir.path(), path, &without_include);
    commit(dir.path());

    let (code, report) = gate(dir.path());

    assert_eq!(code, Some(1), "{report}");
    assert_eq!(statuses(&report, path), ["analyzed", "partly_analyzed"]);
    let gaps = not_checked(&report);
    assert_eq!(gaps.len(), 1, "{report}");
    assert_eq!(gaps[0].0, path, "{report}");
    assert!(!human_check(dir.path()).contains("no findings"));
}

// FR-049-AC-27: a tracked specification document is read although an ignore
// rule matches it, and one that is not read is listed and fails the tag gate.
#[cfg(unix)]
#[test]
#[trace("FR-049-AC-27")]
fn what_the_head_specification_leaves_unread_is_listed_and_fails_the_gate() {
    let repo = repository(false);
    let root = repo.dir.path();
    let touch = |value: &str| {
        write(
            root,
            "src/lib.rs",
            &format!(
                "#[implements(\"FR-900-AC-1\")]\npub fn target() {{ let _value = {value}; }}\n"
            ),
        );
    };
    write(root, ".gitignore", "/spec/FR-900.md\n");
    touch("3");
    commit(root);
    let (code, report) = gate(root);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], true, "{report}");
    assert_eq!(report["unread_documents"], Value::Null, "{report}");

    write(root, "notes.md", "---\nid: FR-901\n---\n");
    std::os::unix::fs::symlink("../notes.md", root.join("spec/link.md")).unwrap();
    touch("4");
    commit(root);
    let (code, report) = gate(root);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["selection_complete"], false, "{report}");
    assert_eq!(
        report["unread_documents"][0]["path"], "spec/link.md",
        "{report}"
    );

    let human = quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD", "--repo"])
        .arg(root)
        .output()
        .expect("run quire impact");
    let stdout = String::from_utf8_lossy(&human.stdout);
    assert!(stdout.contains("Not read spec/link.md:"), "{stdout}");
}

// FR-049-AC-27: a commit with no `spec` entry has nothing unread, and one
// whose `spec` leads nowhere names it.
#[cfg(unix)]
#[test]
#[trace("FR-049-AC-27")]
fn a_repository_with_no_spec_folder_has_nothing_unread() {
    let dir = TempDir::new().expect("temporary repository");
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Impact test"]);
    git(
        root,
        &["config", "user.email", "impact-test@example.invalid"],
    );
    write(root, "manifest.yaml", module_manifest());
    write(root, "README.md", "one\n");
    commit(root);
    write(root, "README.md", "two\n");
    commit(root);
    let (code, report) = gate(root);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["selection_complete"], true, "{report}");
    assert_eq!(report["unread_documents"], Value::Null, "{report}");

    std::os::unix::fs::symlink("nowhere", root.join("spec")).unwrap();
    commit(root);
    let (code, report) = gate(root);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["unread_documents"][0]["path"], "spec", "{report}");
}

#[test]
#[trace("FR-049-AC-9")]
fn it_impact_analyses_changed_javascript_mts_and_cts_files() {
    for name in ["n.js", "n.jsx", "n.mjs", "n.cjs", "n.mts", "n.cts"] {
        let dir = project("");
        commit(dir.path());
        let path = format!("src/{name}");
        write(dir.path(), &path, "export function lamp() { return 1; }\n");
        commit(dir.path());

        let (_, report) = gate(dir.path());

        assert!(report["not_analysed"].is_array(), "{name} {report}");
        assert!(not_analysed(&report).is_empty(), "{name} {report}");
    }
}

#[test]
#[trace("FR-049-AC-18")]
fn it_impact_lists_a_java_file_it_cannot_read_in_full() {
    let dir = project_of_every_language();
    let root = dir.path();
    write(root, "tests/lamp.java", JAVA_TEST);
    commit(root);
    write(root, "tests/lamp.java", &JAVA_TEST.replace("{ }\n}", "{\n"));
    commit(root);

    let (_, report) = gate(root);

    assert_eq!(report["selection_complete"], false, "{report}");
    let listed = report["not_analysed"].as_array().expect("not_analysed");
    assert!(
        listed
            .iter()
            .any(|entry| entry["path"] == "tests/lamp.java"),
        "{report}"
    );
}
