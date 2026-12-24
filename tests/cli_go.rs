//! Go sources through the built binary (FR-017, FR-049, upstream quire-rs
//! FR-051 and FR-099), over one repository with two Go modules.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: go
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  obligations:
  - name: acceptance-criterion
    target: acceptance-criterion
    statement_column: Criteria
    method_column: Verification
  trace_tags:
    markers:
    - name: go-trace-call
      language: go
      syntax: go_call
      pattern: '\Aixtrace\.Verifies\([\p{L}_][\p{L}\p{N}_]*, ("FR-[0-9]+-AC-[0-9]+")\)\z'
      template: 'ixtrace.Verifies(t, {ids})'
    implements:
    - name: go-implements-directive
      language: go
      syntax: comment
      pattern: '\A//ix:implements[ \t]+(FR-[0-9]+-AC-[0-9]+)\z'
      template: '//ix:implements {ids}'
"#;

const REQUIREMENT: &str = "---\nid: FR-900\ntype: FR\n---\n# Plant\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-900-AC-1 | The level is read. | Test |\n\
    | FR-900-AC-2 | The pump starts. | Test |\n\
    | FR-900-AC-3 | The gauge is read. | Test |\n";

const PUMP: &str = "package pump\n\n//ix:implements FR-900-AC-1\n\
    func Level() int { return 1 }\n\nfunc Raw() int { return 1 }\n";

const APP: &str = "package app\n\nimport \"example.com/plant/pump\"\n\n\
    //ix:implements FR-900-AC-2\nfunc Start() int { return pump.Raw() }\n";

const GAUGE: &str = "package gauge\n\n//ix:implements FR-900-AC-3\nfunc Read() int { return 1 }\n";

/// The mark helper, which each module holds so that `go test` needs no download.
const IXTRACE: &str =
    "package ixtrace\n\nimport \"testing\"\n\nfunc Verifies(t testing.TB, ids ...string) {\n\tt.Helper()\n}\n";

fn test_file(package: &str, module: &str, name: &str, id: &str, call: &str) -> String {
    format!(
        "package {package}\n\nimport (\n\t\"testing\"\n\n\t\"{module}/ixtrace\"\n)\n\n\
         func {name}(t *testing.T) {{\n\tixtrace.Verifies(t, \"{id}\")\n\t_ = {call}\n}}\n"
    )
}

fn write(root: &Path, path: &str, content: &str) {
    let target = root.join(path);
    fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
    fs::write(target, content).expect("write");
}

/// The module, the requirement, the module at the root and the one in `tools/`.
fn plant() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let level = test_file(
        "pump",
        "example.com/plant",
        "TestLevel",
        "FR-900-AC-1",
        "Level()",
    );
    let linux = test_file(
        "pump",
        "example.com/plant",
        "TestLevelOnLinux",
        "FR-900-AC-1",
        "Level()",
    );
    let start = test_file(
        "app",
        "example.com/plant",
        "TestStart",
        "FR-900-AC-2",
        "Start()",
    );
    let read = test_file(
        "gauge",
        "example.com/tools",
        "TestRead",
        "FR-900-AC-3",
        "Read()",
    );
    for (path, content) in [
        ("manifest.yaml", MANIFEST),
        ("spec/FR-900.md", REQUIREMENT),
        ("go.mod", "module example.com/plant\n\ngo 1.25\n"),
        ("ixtrace/ixtrace.go", IXTRACE),
        ("pump/pump.go", PUMP),
        ("pump/pump_test.go", &level),
        ("pump/pump_linux_test.go", &linux),
        ("app/app.go", APP),
        ("app/app_test.go", &start),
        ("tools/go.mod", "module example.com/tools\n\ngo 1.25\n"),
        ("tools/ixtrace/ixtrace.go", IXTRACE),
        ("tools/gauge/gauge.go", GAUGE),
        ("tools/gauge/gauge_test.go", &read),
    ] {
        write(dir.path(), path, content);
    }
    dir
}

fn commit(root: &Path) {
    for args in [
        &["add", "-A"][..],
        &[
            "-c",
            "user.name=Go test",
            "-c",
            "user.email=go-test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "c",
        ],
    ] {
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}");
    }
}

fn impact(root: &Path, extra: &[&str]) -> std::process::Output {
    quire()
        .args(["impact", "--base", "HEAD~1", "--head", "HEAD"])
        .args(["--caller-depth", "2", "--check-tags", "--repo"])
        .arg(root)
        .args(extra)
        .output()
        .expect("run quire impact")
}

/// Runs each filter at the repository root, as the report says to.
fn run_go_test(root: &Path, selected: &[(&str, String)]) {
    if Command::new("go").arg("version").output().is_err() {
        eprintln!("skipped: no `go` on PATH, so the filters are not run");
        return;
    }
    for (name, filter) in selected {
        let out = Command::new("sh")
            .arg("-c")
            .arg(format!("go test {filter} -count=1 -v"))
            .current_dir(root)
            .env("GOWORK", "off")
            .env("GOTOOLCHAIN", "local")
            .env("GOFLAGS", "")
            .output()
            .expect("run go test");
        let text = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{filter}: {text}{err}");
        assert!(
            text.contains(&format!("--- PASS: {name} ")),
            "{filter}: {text}{err}"
        );
        assert_eq!(text.matches("=== RUN").count(), 1, "{filter}: {text}");
    }
}

#[trace("FR-049-AC-18", "FR-049-AC-19", "FR-049-AC-28", "FR-049-AC-29")]
#[test]
fn impact_selects_go_tests_of_two_modules_with_filters_that_run() {
    let dir = plant();
    let root = dir.path();
    let git = Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .arg(root)
        .status()
        .expect("run git");
    assert!(git.success());
    commit(root);
    for (path, content) in [
        ("pump/pump.go", PUMP.replace("return 1", "return 2")),
        (
            "tools/gauge/gauge.go",
            GAUGE.replace("return 1", "return 2"),
        ),
    ] {
        write(root, path, &content);
    }
    commit(root);

    let out = impact(root, &["--format", "json"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    let not_analysed = report["not_analysed"].as_array().expect("not_analysed");
    assert!(not_analysed.is_empty(), "{report}");
    let rows: Vec<(&str, &str, Option<&str>, Option<&str>)> = report["selected_tests"]
        .as_array()
        .expect("selected_tests")
        .iter()
        .map(|test| {
            (
                test["name"].as_str().expect("name"),
                test["filter_kind"].as_str().expect("filter_kind"),
                test["filter"].as_str(),
                test["not_runnable"].as_str(),
            )
        })
        .collect();
    let level = "-C . ./pump -run '^TestLevel$'";
    // `TestStart` is reached only through the call from `app` into `pump`.
    let start = "-C . ./app -run '^TestStart$'";
    let read = "-C tools ./gauge -run '^TestRead$'";
    assert_eq!(
        rows,
        [
            ("TestStart", "go_test", Some(start), None),
            (
                "TestLevelOnLinux",
                "inexpressible",
                None,
                Some("its file name needs linux")
            ),
            ("TestLevel", "go_test", Some(level), None),
            ("TestRead", "go_test", Some(read), None),
        ],
        "{report}"
    );

    let out = impact(root, &[]);
    let human = String::from_utf8_lossy(&out.stdout);
    for line in [
        format!("Selected test pump/pump_test.go#TestLevel (go test {level})"),
        "Selected test pump/pump_linux_test.go#TestLevelOnLinux \
         (not runnable as given: its file name needs linux)"
            .to_owned(),
    ] {
        assert!(human.contains(&line), "{line}: {human}");
    }

    run_go_test(
        root,
        &[
            ("TestLevel", level.to_owned()),
            ("TestStart", start.to_owned()),
            ("TestRead", read.to_owned()),
        ],
    );

    write(
        root,
        "tools/gauge/gauge.go",
        &GAUGE.replace("FR-900-AC-3", "FR-999-AC-1"),
    );
    commit(root);
    let out = impact(root, &["--fail-on-tag-findings", "--format", "json"]);
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(out.status.code(), Some(1), "{report}");
    let tags = report["tag_check"].to_string();
    assert!(tags.contains("FR-999-AC-1"), "{report}");
}

#[trace("FR-017-AC-35")]
#[test]
fn go_marks_are_counted_and_an_unread_go_file_is_named() {
    let dir = plant();
    let root = dir.path();
    write(root, "tool.rs", "fn main() {}\n");
    let root_text = root.to_string_lossy().into_owned();
    let strict = || {
        quire()
            .args(["coverage", "--strict"])
            .args(["--scope", &root_text, "--module", &root_text])
            .output()
            .expect("run")
    };
    let clean = strict();
    assert_eq!(clean.status.code(), Some(0), "{clean:?}");
    // The missing braces make the file one that is not read whole.
    write(
        root,
        "pump/broken_test.go",
        "package pump\n\nfunc TestBroken(t *testing.T) {\n",
    );
    assert_eq!(strict().status.code(), Some(1));
    let run = |args: &[&str]| {
        let out = quire()
            .args(args)
            .args(["--scope", &root_text, "--module", &root_text])
            .output()
            .expect("run");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{args:?}: {err}");
        (String::from_utf8_lossy(&out.stdout).into_owned(), err)
    };
    let json = |args: &[&str]| -> Value { serde_json::from_str(&run(args).0).expect("json") };

    let (out, err) = run(&["coverage", "--json"]);
    assert!(err.contains("not read: pump/broken_test.go: "), "{err}");
    let report: Value = serde_json::from_str(&out).expect("json");
    let go = report["binding_census"]
        .as_array()
        .expect("binding_census")
        .iter()
        .find(|record| record["language"] == "go")
        .unwrap_or_else(|| panic!("no go census record: {report}"));
    assert_eq!(go["bound"], 4, "{report}");

    let claims = json(&["trace", "--id", "FR-900-AC-1", "--json"])["claims"].clone();
    for (relation, symbol) in [("verifies", "TestLevel"), ("implements", "Level")] {
        let found = claims[relation].as_array().expect(relation);
        assert!(
            found
                .iter()
                .any(|claim| claim["symbol"] == symbol && claim["language"] == "go"),
            "{claims}"
        );
    }

    let (matrix, _) = run(&["matrix"]);
    assert!(matrix.contains("pump_test.go"), "{matrix}");

    let table = json(&["symbols", "--language", "go", "--json"]);
    let symbols = table["symbols"].as_array().expect("symbols");
    assert!(
        symbols.iter().any(|symbol| symbol["symbol"] == "TestLevel"),
        "{table}"
    );
    assert!(
        symbols.iter().all(|symbol| symbol["language"] == "go"),
        "{table}"
    );
}
