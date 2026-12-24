//! The report the release owner prepares at a release candidate.

use std::fs;

use ix_trace_rs::trace;
use quire_qualify::release_report::{run_with, Ran};
use quire_qualify::{Error, Result};
use tempfile::TempDir;

const MATRIX: &str = r#"{"coverage_matrix":{"entries":[{"id":"FR-001","criteria":[
  {"id":"FR-001-AC-1","status":"tagged"},
  {"id":"FR-001-AC-2","status":"untagged"},
  {"id":"FR-001-AC-3","status":"tagged-by-ignored-test"},
  {"id":"FR-001-AC-4","status":"method-without-symbol"}]}]}}"#;

fn repository() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"p\"\nversion = \"1.2.3\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("defects.md"), "- PLAT-1: a known defect\n").unwrap();
    dir
}

/// The programs a report starts, with what each prints.
fn programs(changes: &'static str, tests_pass: bool) -> impl FnMut(&str, &[&str]) -> Result<Ran> {
    move |program, arguments| {
        let (stdout, success) = match (program, arguments[0]) {
            ("git", "status") => (changes, true),
            ("git", "rev-parse") => ("0123abc\n", true),
            ("quire", "--version") => ("quire 9.9.9 (engine 8.8.8)\n", true),
            ("quire", "matrix") => (MATRIX, true),
            ("quoin", "--version") => ("quoin/7.7.7\n", true),
            ("make", "test") => (
                "test a::b ... FAILED\ntest result: ok. 3 passed; 0 failed\n",
                tests_pass,
            ),
            other => panic!("unexpected program {other:?}"),
        };
        Ok(Ran {
            stdout: stdout.to_owned(),
            stderr: String::new(),
            success,
        })
    }
}

#[trace("FR-025-AC-9")]
#[test]
fn a_report_holds_every_required_part() {
    let dir = repository();
    let path = run_with(
        dir.path(),
        &dir.path().join("defects.md"),
        &mut programs("", true),
    )
    .expect("report");
    assert_eq!(path, dir.path().join("releases/1.2.3/release-report.md"));
    let report = fs::read_to_string(path).unwrap();
    for part in [
        "# quire-cli 1.2.3 release report",
        "- Commit: `0123abc`",
        "- `make test`: passed",
        "- Quire: quire 9.9.9 (engine 8.8.8)",
        "- Quoin: quoin/7.7.7",
        "test result: ok. 3 passed; 0 failed",
        "| method-without-symbol | 1 |",
        "| tagged | 1 |",
        "| untagged | 1 |",
        "## Uncovered requirements\n\n- FR-001-AC-2 (untagged)\n\
         - FR-001-AC-3 (tagged-by-ignored-test)\n\n",
        "## Known defects\n\n- PLAT-1: a known defect\n",
    ] {
        assert!(report.contains(part), "missing {part:?} in\n{report}");
    }

    // The report of a version is written once.
    let again = run_with(
        dir.path(),
        &dir.path().join("defects.md"),
        &mut programs("", true),
    );
    assert!(
        matches!(again, Err(Error::ReportExists { .. })),
        "{again:?}"
    );
}

#[trace("FR-025-AC-9")]
#[test]
fn a_report_is_refused_or_written_as_failed() {
    let dir = repository();
    let defects = dir.path().join("defects.md");

    let dirty = run_with(
        dir.path(),
        &defects,
        &mut programs(" M src/main.rs\n", true),
    );
    assert!(
        matches!(dirty, Err(Error::DirtyWorktree { .. })),
        "{dirty:?}"
    );

    let missing = run_with(
        dir.path(),
        &dir.path().join("no.md"),
        &mut programs("", true),
    );
    assert!(matches!(missing, Err(Error::Read { .. })), "{missing:?}");

    fs::write(dir.path().join("empty.md"), " \n").unwrap();
    let empty = run_with(
        dir.path(),
        &dir.path().join("empty.md"),
        &mut programs("", true),
    );
    assert!(
        matches!(empty, Err(Error::DefectsEmpty { .. })),
        "{empty:?}"
    );
    assert!(!dir.path().join("releases").exists());

    let failed = run_with(dir.path(), &defects, &mut programs("", false));
    assert!(
        matches!(failed, Err(Error::ReleaseTestsFailed { .. })),
        "{failed:?}"
    );
    let report = fs::read_to_string(dir.path().join("releases/1.2.3/release-report.md")).unwrap();
    assert!(report.contains("- `make test`: failed"), "{report}");
    assert!(report.contains("test a::b ... FAILED"), "{report}");
}
