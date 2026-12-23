//! The recorded run of the real-converter export tests.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use ix_trace_rs::trace;
use quire_qualify::real_tools::{outcome, select, LiveTest, Outcome};
use quire_qualify::Error;
use tempfile::TempDir;

const SOURCE: &str = r#"
#[trace("FR-002-AC-1", "FR-001-AC-1")]
#[test]
#[ignore = "needs a tool"]
fn ignored_one() {}

#[trace("FR-003-AC-1")]
#[test]
fn named_one() {}

#[trace("FR-004-AC-1")]
#[test]
fn portable() {}

#[trace("FR-005-AC-1")]
fn helper() {}
"#;

fn live(name: &str, trace_ids: &[&str], ignored: bool) -> LiveTest {
    LiveTest {
        target: "t".to_owned(),
        name: name.to_owned(),
        trace_ids: trace_ids.iter().map(|id| (*id).to_owned()).collect(),
        ignored,
    }
}

#[trace("FR-025-AC-7")]
#[test]
fn every_ignored_and_every_named_test_is_selected_with_its_ids() {
    assert_eq!(
        select("t", SOURCE, &["named_one"]).unwrap(),
        [
            live("ignored_one", &["FR-001-AC-1", "FR-002-AC-1"], true),
            live("named_one", &["FR-003-AC-1"], false),
        ]
    );
}

#[trace("FR-025-AC-7")]
#[test]
fn a_selected_test_without_an_id_and_a_missing_named_test_are_refused() {
    let untraced = "#[test]\n#[ignore]\nfn bare() {}\n";
    assert!(matches!(
        select("t", untraced, &[]),
        Err(Error::UntracedLiveTest { test }) if test == "t::bare"
    ));
    // `ignored_one` exists, but as an ignored test its run is another one.
    assert!(matches!(
        select("t", SOURCE, &["gone", "ignored_one"]),
        Err(Error::MissingLiveTests { tests }) if tests == ["t::gone", "t::ignored_one"]
    ));
}

#[trace("FR-025-AC-8")]
#[test]
fn only_an_ok_line_of_the_test_itself_is_a_pass() {
    let output = "running 4 tests\ntest one ... ok\ntest two ... FAILED\n\
                  test three_more ... ok\ntest four ... ignored, needs a tool\n";
    assert_eq!(outcome(output, "one"), Outcome::Pass);
    assert_eq!(outcome(output, "two"), Outcome::Failed);
    for name in ["three", "four", "five"] {
        assert!(
            matches!(outcome(output, name), Outcome::NotExecuted(_)),
            "{name}"
        );
    }
}

/// A repository whose three export targets hold only their named tests.
fn repository() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("tests")).unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"quire-cli\"\nversion = \"1.2.3\"\n",
    )
    .unwrap();
    for (target, name) in [
        (
            "cli_export",
            "real_exports_give_equal_text_and_structure_across_directories_and_zones",
        ),
        (
            "nfr010_mmdr_network",
            "real_mmdr_completes_without_opening_network_sockets_for_each_guaranteed_type",
        ),
        (
            "tc_fr035_pdf_diagram_width",
            "real_pdf_scales_a_wide_diagram_to_the_text_area_and_keeps_a_narrow_one",
        ),
    ] {
        fs::write(
            dir.path().join(format!("tests/{target}.rs")),
            format!("#[trace(\"FR-001-AC-1\")]\n#[test]\nfn {name}() {{}}\n"),
        )
        .unwrap();
    }
    dir
}

/// Writes each of `tools` into `bin` as a script that exits 0 and prints its
/// arguments.
fn stand_ins(bin: &Path, tools: &[&str]) {
    fs::create_dir(bin).unwrap();
    for tool in tools {
        let path = bin.join(tool);
        fs::write(&path, "#!/bin/sh\necho \"$@\"\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Runs the command with `tools` as the only programs on `PATH`, each a
/// stand-in.
fn run(root: &Path, tools: &[&str]) -> Output {
    let bin = root.join("bin");
    stand_ins(&bin, tools);
    Command::new(env!("CARGO_BIN_EXE_quire-qualify"))
        .args(["real-tools", "--root"])
        .arg(root)
        .env("PATH", &bin)
        .env_remove("CARGO")
        .env_remove("QUOIN")
        .output()
        .unwrap()
}

const TOOLS: [&str; 14] = [
    "bwrap",
    "cargo",
    "engineering-assurance",
    "git",
    "mmdr",
    "pandoc",
    "pdfimages",
    "pdfinfo",
    "pdftotext",
    "python3",
    "quoin",
    "strace",
    "typst",
    "unzip",
];

#[trace("FR-025-AC-8")]
#[test]
fn a_run_without_result_lines_is_recorded_and_fails() {
    let dir = repository();
    let output = run(dir.path(), &TOOLS);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stdout}{stderr}");
    assert!(stderr.contains("failed: 3, total: 3"), "{stderr}");
    // `cargo` ran each named test, and `quoin` got the run.
    assert!(
        stdout.contains("test --locked --test nfr010_mmdr_network -- --exact real_mmdr"),
        "{stdout}"
    );
    assert!(
        stdout
            .contains("evidence record --suite SUITE-004 --tool quire-cli test-export-real 1.2.3"),
        "{stdout}"
    );
}

#[trace("FR-025-AC-8")]
#[test]
fn a_missing_tool_runs_no_test_and_is_recorded() {
    let dir = repository();
    let present: Vec<&str> = TOOLS.into_iter().filter(|tool| *tool != "typst").collect();
    let output = run(dir.path(), &present);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success(), "{stdout}");
    assert!(!stdout.contains("test --locked"), "a test ran: {stdout}");
    assert!(
        stdout.contains("evidence record --suite SUITE-004"),
        "{stdout}"
    );
}

/// Every test prints `ok`; `cargo` then ends with `code`.
fn run_with_passing_tests(code: i32) -> Output {
    let dir = repository();
    let cargo = dir.path().join("cargo.sh");
    // `test --locked --test <target> -- --exact <name>`: the name is `$7`.
    fs::write(
        &cargo,
        format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo stand-in; exit 0; }}\necho \"test $7 ... ok\"\nexit {code}\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let bin = dir.path().join("bin");
    stand_ins(&bin, &TOOLS);
    Command::new(env!("CARGO_BIN_EXE_quire-qualify"))
        .args(["real-tools", "--root"])
        .arg(dir.path())
        .env("PATH", &bin)
        .env("CARGO", &cargo)
        .env_remove("QUOIN")
        .output()
        .unwrap()
}

#[trace("FR-025-AC-8")]
#[test]
fn a_cargo_that_exits_nonzero_fails_a_run_of_passing_lines() {
    let passed = run_with_passing_tests(0);
    let stderr = String::from_utf8_lossy(&passed.stderr);
    assert!(passed.status.success(), "{stderr}");
    let failed = run_with_passing_tests(101);
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(!failed.status.success(), "{stderr}");
    assert!(stderr.contains("CargoFailed"), "{stderr}");
}
