//! The report the release owner prepares at a release candidate.

use std::fs;
use std::path::{Path, PathBuf};

use ix_trace_rs::trace;
use quire_qualify::release_report::{run_with, Ran};
use quire_qualify::{Error, Result};
use tempfile::TempDir;

const MATRIX: &str = r#"{"coverage_matrix":{"errors":[],"entries":[{"id":"FR-001","criteria":[
  {"id":"FR-001-AC-1","status":"tagged","binders":[{"qualified_name":"ran"}]},
  {"id":"FR-001-AC-2","status":"untagged","binders":[]},
  {"id":"FR-001-AC-3","status":"tagged","binders":[{"qualified_name":"skipped_by_name"}]},
  {"id":"FR-001-AC-4","status":"method-without-symbol","binders":[]},
  {"id":"FR-001-AC-5","status":"tagged","binders":[{"qualified_name":"tests::twice"}]},
  {"id":"FR-001-AC-6","status":"retired","binders":[]}]}]}}"#;

const SOURCE: &str = "#[test]\nfn ran() {}\n#[test]\nfn skipped_by_name() {}\n\
                      mod tests {\n    #[test]\n    fn twice() {}\n}\n";

/// `twice` has a second test of its name, which printed no line.
const PRINTED: &str = "test ran ... ok\ntest tests::twice ... ok\ntest a::b ... FAILED\n\
                       test result: ok. 3 passed; 0 failed\n";

fn repository() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"p\"\nversion = \"1.2.3\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("defects.md"), "- PLAT-1: a known defect\n").unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::create_dir(dir.path().join("tests")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), SOURCE).unwrap();
    fs::write(
        dir.path().join("tests/other.rs"),
        "#[test]\nfn twice() {}\n",
    )
    .unwrap();
    dir
}

/// What the programs a report starts print. `after` holds what `git` says once
/// the tests have run.
#[derive(Clone, Copy)]
struct Programs {
    changes: &'static str,
    after: (&'static str, &'static str),
    matrix: &'static str,
    tests_pass: bool,
}

const CLEAN: Programs = Programs {
    changes: "",
    after: ("", "0123abc\n"),
    matrix: MATRIX,
    tests_pass: true,
};

fn run(root: &Path, defects: &str, programs: Programs) -> Result<PathBuf> {
    let mut tested = false;
    run_with(root, &root.join(defects), &mut |program, arguments| {
        let command = format!("{program} {}", arguments.join(" "));
        let (stdout, success) = match command.as_str() {
            "git status --porcelain --untracked-files=all" if tested => (programs.after.0, true),
            "git status --porcelain --untracked-files=all" => (programs.changes, true),
            "git rev-parse HEAD" if tested => (programs.after.1, true),
            "git rev-parse HEAD" => ("0123abc\n", true),
            "quire --version" => ("quire 9.9.9 (engine 8.8.8)\n", true),
            "quire matrix --scope . --format json" => (programs.matrix, true),
            "quoin --version" => ("quoin/7.7.7\n", true),
            "make test" => {
                tested = true;
                (PRINTED, programs.tests_pass)
            }
            other => panic!("unexpected command {other:?}"),
        };
        Ok(Ran {
            stdout: stdout.to_owned(),
            stderr: String::new(),
            success,
        })
    })
}

#[trace("FR-025-AC-9")]
#[test]
fn a_report_holds_every_required_part() {
    let dir = repository();
    let path = run(dir.path(), "defects.md", CLEAN).expect("report");
    assert_eq!(path, dir.path().join("releases/1.2.3/release-report.md"));
    let report = fs::read_to_string(path).unwrap();
    let host = format!(
        "- Host: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    for part in [
        "# quire-cli 1.2.3 release report",
        "- Commit: `0123abc`",
        host.as_str(),
        "- `make test`: passed",
        "- Quire: quire 9.9.9 (engine 8.8.8)",
        "- Quoin: quoin/7.7.7",
        "test result: ok. 3 passed; 0 failed",
        "| method-without-symbol | 1 |",
        "| tagged | 3 |",
        "| untagged | 1 |",
        // A skipped test, a method with no symbol and a name that only one of
        // its two tests passed under cover nothing.
        "in this run.\n\n- FR-001-AC-2 (untagged)\n- FR-001-AC-3 (tagged)\n\
         - FR-001-AC-4 (method-without-symbol)\n- FR-001-AC-5 (tagged)\n\n",
        "## Known defects\n\n- PLAT-1: a known defect\n",
    ] {
        assert!(report.contains(part), "missing {part:?} in\n{report}");
    }

    // The report of a version is written once.
    let again = run(dir.path(), "defects.md", CLEAN);
    assert!(
        matches!(again, Err(Error::ReportExists { .. })),
        "{again:?}"
    );
}

#[trace("FR-025-AC-9")]
#[test]
fn a_report_is_refused_or_written_as_failed() {
    let dir = repository();
    let root = dir.path();
    let refused = |programs| run(root, "defects.md", programs).expect_err("refused");

    let dirty = refused(Programs {
        changes: " M src/main.rs\n",
        ..CLEAN
    });
    assert!(matches!(dirty, Error::DirtyWorktree { .. }), "{dirty:?}");
    let edited = refused(Programs {
        after: (" M src/main.rs\n", "0123abc\n"),
        ..CLEAN
    });
    assert!(matches!(edited, Error::DirtyWorktree { .. }), "{edited:?}");
    let moved = refused(Programs {
        after: ("", "4567def\n"),
        ..CLEAN
    });
    assert!(matches!(moved, Error::CommitMoved { .. }), "{moved:?}");
    for matrix in [
        r#"{"coverage_matrix":{"entries":[],"errors":[]}}"#,
        r#"{"coverage_matrix":{"errors":["unread"],"entries":[{"criteria":[
            {"id":"FR-001-AC-1","status":"untagged"}]}]}}"#,
    ] {
        let unusable = refused(Programs { matrix, ..CLEAN });
        assert!(
            matches!(unusable, Error::MatrixUnusable { .. }),
            "{unusable:?}"
        );
    }

    let missing = run(root, "no.md", CLEAN);
    assert!(matches!(missing, Err(Error::Read { .. })), "{missing:?}");
    fs::write(root.join("empty.md"), " \n").unwrap();
    let empty = run(root, "empty.md", CLEAN);
    assert!(
        matches!(empty, Err(Error::DefectsEmpty { .. })),
        "{empty:?}"
    );
    assert!(!root.join("releases").exists());

    let failed = refused(Programs {
        tests_pass: false,
        ..CLEAN
    });
    assert!(
        matches!(failed, Error::ReleaseTestsFailed { .. }),
        "{failed:?}"
    );
    let report = fs::read_to_string(root.join("releases/1.2.3/release-report.md")).unwrap();
    assert!(report.contains("- `make test`: failed"), "{report}");
    assert!(report.contains("test a::b ... FAILED"), "{report}");
}
