//! FR-005 and FR-007: which path arguments accept `..`, and which exit code an
//! unreadable input, a finding and a failed output give, command by command.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ix_trace_rs::trace;
use tempfile::TempDir;

use common::{quire, validate_module};

/// A requirement the validation module accepts.
const FR: &str = include_str!("fixtures/validate-mod/docs/valid-fr.md");

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A directory `work/sub` to run in, with documents one level above it.
struct Work {
    dir: TempDir,
}

impl Work {
    fn new() -> Self {
        let dir = TempDir::new().expect("tempdir");
        fs::create_dir_all(dir.path().join("work/sub")).expect("directory");
        fs::create_dir_all(dir.path().join("work/spec")).expect("directory");
        fs::write(dir.path().join("work/d.md"), FR).expect("document");
        let sample = fixtures().join("extract-mod/sample.md");
        fs::copy(sample, dir.path().join("work/sample.md")).expect("sample");
        fs::write(dir.path().join("work/spec/FR-001.md"), FR).expect("document");
        fs::write(dir.path().join("work/c.md"), "\nNEW\n\n").expect("content");
        fs::write(dir.path().join("work/bad.md"), [0xff, 0xfe]).expect("bytes");
        Self { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("work/sub")
    }

    /// The exit code and stderr of `quire <args>`, with `{m}` the validation
    /// module, `{f}` the fixtures and `{w}` the directory above the one run in.
    fn run(&self, args: &str, stdout: Option<fs::File>) -> (Option<i32>, String) {
        let above = self.dir.path().join("work");
        let mut command = quire();
        command
            .current_dir(self.path())
            .args(args.split(' ').map(|arg| {
                arg.replace("{m}", &validate_module().display().to_string())
                    .replace("{f}", &fixtures().display().to_string())
                    .replace("{w}", &above.display().to_string())
            }));
        if let Some(stdout) = stdout {
            command.stdout(Stdio::from(stdout));
        }
        let output = command.output().expect("run quire");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}

#[trace("FR-005-AC-7", "FR-018-AC-5")]
#[test]
fn every_document_argument_and_content_accept_a_parent_directory() {
    let work = Work::new();
    for args in [
        "parse ../d.md",
        "lookup ../d.md --heading Description",
        "edit ../d.md --heading Description --content ../c.md",
        "extract ../sample.md --module {f}/extract-mod",
        "validate ../d.md --module {m}",
        "lint ../d.md --module {f}/lint-mod",
        "properties ../d.md --module {m}",
    ] {
        let (code, stderr) = work.run(args, None);
        assert_eq!(code, Some(0), "{args}: {stderr}");
    }
    // A bundle directory is read too, whatever it then finds in it.
    let (code, stderr) = work.run("validate --okf ../spec --module {m}", None);
    assert_ne!(code, Some(2), "{stderr}");
    assert!(!stderr.contains("PathTraversal"), "{stderr}");
}

#[trace("FR-005-AC-8")]
#[test]
fn every_module_and_out_argument_refuses_a_parent_directory() {
    let work = Work::new();
    for args in [
        "validate ../d.md --module ../m",
        "lint ../d.md --module ../m",
        "schema FR --module ../m",
        "extract ../d.md --module ../m",
        "properties ../d.md --module ../m",
        "coverage --scope {w} --module ../m",
        "matrix --scope {w} --module ../m",
        "symbols --scope {w} --module ../m",
        "relations --scope {w} --module ../m",
        "trace --id FR-001-AC-1 --scope {w} --module ../m",
        "assurance --module ../m --expect-module a@1.0.0",
        "clauses evaluate --module ../m --authority a --set s --version 1",
        "publish-check --module ../m",
        "edit ../d.md --heading Description --content ../c.md --out ../o.md",
        "selftest --run --out ../run.json",
    ] {
        let (code, stderr) = work.run(args, None);
        assert_eq!(code, Some(2), "{args}: {stderr}");
        assert!(stderr.contains("PathTraversal"), "{args}: {stderr}");
    }
    let (code, stderr) = work.run("selftest --run --out run.json --kit ../kit.md", None);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("PathTraversal"), "{stderr}");
    assert!(stderr.contains("--kit"), "{stderr}");
    assert!(!stderr.contains("--out"), "{stderr}");
    assert_eq!(fs::read_dir(work.path()).expect("directory").count(), 0);
}

#[trace("FR-007-AC-10")]
#[test]
fn an_input_that_cannot_be_read_as_text_exits_three_in_every_command() {
    let work = Work::new();
    for args in [
        "parse ../bad.md",
        "parse ..",
        "lookup ../bad.md --heading Description",
        "edit ../bad.md --heading Description --content ../c.md",
        "edit ../d.md --heading Description --content ../bad.md",
        "extract ../bad.md --module {f}/extract-mod",
        "validate ../bad.md --module {m}",
        "lint ../bad.md --module {f}/lint-mod",
        "properties ../bad.md --module {m}",
        "check-lock {w}/bad.md",
        "matrix --repo acme/kb={w}/d.md/x --module {f}/assurance/module",
    ] {
        let (code, stderr) = work.run(args, None);
        assert_eq!(code, Some(3), "{args}: {stderr}");
    }
}

#[cfg(unix)]
#[trace("FR-007-AC-10")]
#[test]
fn a_symbolic_link_loop_or_too_long_name_exits_three_in_every_command() {
    let work = Work::new();
    let above = work.dir.path().join("work");
    std::os::unix::fs::symlink("loop", above.join("loop")).expect("loop");
    let long = format!("{}.md", "n".repeat(300));
    for input in ["../loop", &format!("../{long}")] {
        for args in [
            "parse {i}",
            "lookup {i} --heading Description",
            "edit {i} --heading Description --content ../c.md",
            "edit ../d.md --heading Description --content {i}",
            "extract {i} --module {f}/extract-mod",
            "validate {i} --module {m}",
            "validate --okf {i} --module {m}",
            "lint {i} --module {f}/lint-mod",
            "properties {i} --module {m}",
            "check-lock {i}",
        ] {
            // `check-lock` refuses `..`, so it gets the same file from above.
            let args = if args.starts_with("check-lock") {
                args.replace("{i}", &input.replace("..", "{w}"))
            } else {
                args.replace("{i}", input)
            };
            let (code, stderr) = work.run(&args, None);
            assert_eq!(code, Some(3), "{args}: {stderr}");
        }
    }
}

const GAP_MODULE: &str = r"name: m
artifact_types:
- name: TestMatrix
traceability:
  trace_targets:
  - name: case
    archetype: TestMatrix
    section: Cases
    id_column: ID
  document_references:
  - name: traces-to
    archetype: TestMatrix
    section: Cases
    column: Traces To
    row_id_column: ID
    pattern: '(TC-\d+)'
    targets: [case]
  status:
    column: Status
    complete: [done]
";
const GAP_MATRIX: &str = "---\nid: TM-001\ntype: TestMatrix\n---\n## Cases\n\n\
    | ID | Traces To | Status |\n|----|-----------|--------|\n| TC-001 | TC-001 | done |\n";

#[trace("FR-007-AC-11")]
#[test]
fn a_finding_exits_one_in_every_command_that_reports_it() {
    let work = Work::new();
    let above = work.dir.path().join("work");
    fs::write(above.join("untyped.md"), "# no type\n").expect("document");
    fs::write(
        above.join("spec/FR-002.md"),
        "---\nid: FR-002\ntype: FR\n---\nSee FR-001 here.\n",
    )
    .expect("document");
    // A matrix row claiming `done` with no test behind it.
    fs::create_dir_all(above.join("gap/spec")).expect("directory");
    fs::create_dir_all(above.join("gap/m")).expect("directory");
    fs::write(above.join("gap/m/manifest.yaml"), GAP_MODULE).expect("module");
    fs::write(above.join("gap/spec/tests.md"), GAP_MATRIX).expect("matrix");
    for args in [
        "coverage --scope {w}/gap --module {w}/gap/m --strict",
        "matrix --scope {w} --module {f}/assurance/module --strict",
        "properties ../untyped.md --module {m}",
        "fix --scope {w}",
    ] {
        let (code, stderr) = work.run(args, None);
        assert_eq!(code, Some(1), "{args}: {stderr}");
    }
}

#[cfg(target_os = "linux")]
#[trace("FR-007-AC-8")]
#[test]
fn a_failed_output_write_exits_four_in_every_command_that_prints() {
    let work = Work::new();
    for args in [
        "parse ../d.md",
        "lookup ../d.md --heading Description",
        "edit ../d.md --heading Description --content ../c.md",
        "edit ../d.md --heading Description --content ../c.md --out /dev/full",
        "extract {f}/extract-mod/sample.md --module {f}/extract-mod",
        "properties ../d.md --module {m} --json",
        "schema FR --module {m}",
        "coverage --scope {w} --module {f}/assurance/module",
        "matrix --scope {w} --module {f}/assurance/module",
        "symbols --scope {f}/assurance/scope --json",
        "assurance --scope {f}/assurance/scope --module {f}/assurance/module --expect-module assurance-fixture@1.2.3 --expect-schema assurance-fixture/FR --expect-schema assurance-fixture/NFR --expect-schema assurance-fixture/StR",
        "selftest --list",
    ] {
        let full = fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("/dev/full");
        let (code, stderr) = work.run(args, Some(full));
        assert_eq!(code, Some(4), "{args}: {stderr}");
    }
}
