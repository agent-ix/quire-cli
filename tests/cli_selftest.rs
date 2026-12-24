//! Process-boundary tests for `quire selftest` (FR-047).
//!
//! The runner executables a release ships are this suite's own test targets.
//! These tests stand in shell scripts for them, so the command's selection,
//! refusal, isolation and record behaviour is asserted without a release build.

mod common;

#[cfg(not(selftest_runner))]
#[path = "../build_selftest.rs"]
mod build_selftest;

#[cfg(not(selftest_runner))]
#[path = "../build_documents.rs"]
mod build_documents;

use common::quire;
use ix_trace_rs::trace;

const LIST: &str = include_str!("../selftest-tests.txt");

/// `(target, test)` for every configured line, in configuration order.
fn configured() -> Vec<(&'static str, &'static str)> {
    LIST.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_once(' ').expect("`<target> <test>`"))
        .collect()
}

#[trace("FR-047-AC-1")]
#[test]
fn list_prints_the_configured_normal_suite_tests() {
    let home = tempfile::tempdir().expect("empty HOME");
    let output = quire()
        .env("HOME", home.path())
        .args(["selftest", "--list"])
        .output()
        .expect("selftest list starts");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listed = String::from_utf8(output.stdout).expect("case list is UTF-8");
    let expected = configured()
        .into_iter()
        .map(|(_, id)| format!("{id}\n"))
        .collect::<String>();
    assert_eq!(listed, expected);
}

#[trace("FR-047-AC-3")]
#[test]
fn unknown_case_is_rejected_before_a_result_file_is_created() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let result_path = dir.path().join("run.json");
    let output = quire()
        .args(["selftest", "--run", "--case", "missing-case-id", "--out"])
        .arg(&result_path)
        .output()
        .expect("selftest process starts");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("missing-case-id"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "a refusal prints no output");
    assert!(!result_path.exists(), "no record for a refused selection");
}

/// Runner stand-ins need a Unix shell, and only Linux runs self-tests.
#[cfg(all(target_os = "linux", not(selftest_runner)))]
mod runners {
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Output;

    use ix_trace_rs::trace;
    use serde_json::Value;
    use tempfile::TempDir;

    use super::{configured, quire};

    const PASS: &str = "echo 'test result: ok. 1 passed; 0 failed; 0 ignored'";

    struct Install {
        dir: TempDir,
    }

    impl Install {
        fn empty() -> Self {
            Self {
                dir: tempfile::tempdir().expect("temporary directory"),
            }
        }

        /// A runner per configured target. Each lists its configured tests and
        /// runs `body` for the one selected, with its id in `$2`.
        fn with_body(body: &str) -> Self {
            let install = Self::empty();
            let mut targets: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for (target, id) in configured() {
                targets.entry(target).or_default().push(id);
            }
            for (target, ids) in targets {
                install.runner(target, &ids, body);
            }
            install
        }

        fn runner(&self, target: &str, ids: &[&str], body: &str) {
            let directory = self.runner_directory();
            fs::create_dir_all(&directory).expect("runner directory");
            let listing = ids
                .iter()
                .map(|id| format!("echo '{id}: test'\n"))
                .collect::<String>();
            let path = directory.join(target);
            fs::write(
                &path,
                format!("#!/bin/sh\nif [ \"$1\" = --list ]; then\n{listing}exit 0\nfi\n{body}\n"),
            )
            .expect("write runner");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod runner");
        }

        fn runner_directory(&self) -> PathBuf {
            self.dir
                .path()
                .join("cache/quire/selftest")
                .join(format!("v{}", env!("CARGO_PKG_VERSION")))
                .join(env!("QUIRE_TARGET"))
        }

        fn path(&self) -> &Path {
            self.dir.path()
        }

        /// `quire selftest --run <args>` from a directory outside any checkout.
        fn run(&self, args: &[&str]) -> Output {
            let home = self.path().join("home");
            fs::create_dir_all(&home).expect("HOME");
            quire()
                .current_dir(self.path())
                .env("HOME", home)
                .env("QUIRE_SELFTEST_CACHE_DIR", self.path().join("cache"))
                .args(["selftest", "--run"])
                .args(args)
                .output()
                .expect("selftest process starts")
        }

        fn record(&self) -> Value {
            let bytes = fs::read(self.path().join("run.json")).expect("run record");
            serde_json::from_slice(&bytes).expect("record is JSON")
        }
    }

    fn stderr(output: &Output) -> String {
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    fn results(record: &Value) -> Vec<(&str, &str)> {
        record["results"]
            .as_array()
            .expect("results")
            .iter()
            .map(|case| {
                (
                    case["id"].as_str().expect("id"),
                    case["status"].as_str().expect("status"),
                )
            })
            .collect()
    }

    #[trace("FR-047-AC-4", "FR-047-AC-5", "FR-047-AC-8", "FR-047-AC-13")]
    #[test]
    fn run_drives_every_configured_runner_against_this_binary_from_an_empty_home() {
        // The stand-in reports what the command gave it.
        let install = Install::with_body(&format!(
            "echo \"binary=$QUIRE_SELFTEST_BINARY home=$(ls -A \"$HOME\" | wc -l) \
             cwd=$(ls -A . | wc -l) ceiling=$([ \"$GIT_CEILING_DIRECTORIES\" = \"$(dirname \"$PWD\")\" ] && echo parent)\" >&2\n{PASS}"
        ));
        let output = install.run(&["--out", "run.json"]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(output.stdout.is_empty(), "record leaked to stdout");

        let record = install.record();
        assert_eq!(record["tool"], "quire-cli");
        assert_eq!(record["suite"], "SELFTEST");
        assert!(record["toolVersion"]
            .as_str()
            .is_some_and(|v| v.contains(env!("CARGO_PKG_VERSION"))));
        let expected = configured()
            .into_iter()
            .map(|(_, id)| (id, "pass"))
            .collect::<Vec<_>>();
        assert_eq!(results(&record), expected);

        let first = &record["results"][0];
        assert_eq!(first["criteria"], serde_json::json!(["FR-047-AC-1"]));
        let seen = first["stderr"].as_str().expect("stderr");
        let binary = fs::canonicalize(super::common::quire_binary()).expect("binary");
        assert!(
            seen.contains(&format!(
                "binary={} home=0 cwd=0 ceiling=parent",
                binary.display()
            )),
            "{seen}"
        );
    }

    #[trace("FR-047-AC-3")]
    #[test]
    fn named_cases_run_once_each_in_configuration_order() {
        let install = Install::with_body(PASS);
        let ids = configured();
        let (first, second) = (ids[0].1, ids[3].1);
        let output = install.run(&[
            "--case", second, "--case", first, "--case", second, "--out", "run.json",
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(
            results(&install.record()),
            [(first, "pass"), (second, "pass")]
        );
    }

    #[trace("FR-047-AC-2")]
    #[test]
    fn a_missing_runner_stops_the_run_before_any_test() {
        let install = Install::empty();
        let output = install.run(&["--out", "run.json"]);
        assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
        let message = stderr(&output);
        let asset = format!(
            "quire-selftest-runner-v{}-{}.tar.gz",
            env!("CARGO_PKG_VERSION"),
            env!("QUIRE_TARGET")
        );
        assert!(message.contains(&asset), "{message}");
        assert!(
            message.contains(&install.runner_directory().display().to_string()),
            "{message}"
        );
        assert!(!install.path().join("run.json").exists());
    }

    #[trace("FR-047-AC-2")]
    #[test]
    fn a_runner_without_the_configured_test_stops_the_run_before_any_test() {
        let install = Install::with_body(PASS);
        let (target, id) = configured()[0];
        install.runner(target, &["some_other_test"], PASS);
        let output = install.run(&["--out", "run.json"]);
        assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
        assert!(stderr(&output).contains(id), "{}", stderr(&output));
        assert!(!install.path().join("run.json").exists());
    }

    #[trace("FR-047-AC-6")]
    #[test]
    fn a_failing_or_silent_test_is_recorded_and_the_rest_still_run() {
        let ids = configured();
        let (failing, silent) = (ids[0].1, ids[1].1);
        let install = Install::with_body(&format!(
            "case \"$2\" in\n\
             {failing}) echo 'test result: FAILED. 0 passed; 1 failed; 0 ignored'; exit 101 ;;\n\
             {silent}) exit 0 ;;\n\
             *) {PASS} ;;\nesac"
        ));
        let output = install.run(&["--out", "run.json"]);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        let record = install.record();
        let results = results(&record);
        assert_eq!(results.len(), ids.len());
        assert_eq!(results[0], (failing, "fail"));
        assert_eq!(results[1], (silent, "error"));
        assert!(results[2..].iter().all(|(_, status)| *status == "pass"));
        assert!(record["results"][0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("1 failed")));
    }

    #[trace("FR-047-AC-15")]
    #[test]
    fn the_record_lists_every_shipped_test_also_when_a_case_selects_one() {
        let ids = configured()
            .into_iter()
            .map(|(_, id)| id)
            .collect::<Vec<_>>();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "an id is listed twice");

        let install = Install::with_body(PASS);
        for selection in [&[][..], &["--case", ids[1]][..]] {
            let mut args = vec!["--out", "run.json"];
            args.extend_from_slice(selection);
            let output = install.run(&args);
            assert!(output.status.success(), "{}", stderr(&output));

            let record = install.record();
            assert_eq!(record["schemaVersion"], 1);
            assert_eq!(record["expectedTests"], serde_json::json!(ids), "{args:?}");
            let ran = if selection.is_empty() {
                ids.clone()
            } else {
                vec![ids[1]]
            };
            let ran = ran.into_iter().map(|id| (id, "pass")).collect::<Vec<_>>();
            assert_eq!(results(&record), ran);
        }
    }

    #[trace("FR-047-AC-8")]
    #[test]
    fn without_a_destination_no_test_starts() {
        let install = Install::with_body("touch \"$0.ran\"");
        let output = install.run(&[]);
        assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
        assert!(stderr(&output).contains("--out"), "{}", stderr(&output));
        let ran = fs::read_dir(install.runner_directory())
            .expect("runners")
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "ran"));
        assert!(!ran, "a test started with nowhere to retain its record");
    }

    #[trace("FR-047-AC-8")]
    #[test]
    fn an_evidence_store_retains_the_record_and_echoes_it() {
        let install = Install::with_body(PASS);
        fs::create_dir_all(install.path().join("spec/evidence")).expect("evidence store");
        let output = install.run(&[]);
        assert!(output.status.success(), "{}", stderr(&output));
        let runs = install.path().join("spec/evidence/runs/SELFTEST");
        let retained = fs::read_dir(runs)
            .expect("runs directory")
            .next()
            .expect("one record")
            .expect("entry");
        assert_eq!(
            fs::read(retained.path()).expect("record"),
            output.stdout,
            "stdout carries the retained bytes"
        );
    }

    #[trace("FR-047-AC-8")]
    #[test]
    fn explicit_retained_locations_publish_only_the_file_name() {
        for absolute in [false, true] {
            let install = Install::with_body(PASS);
            let nested = install.path().join("local-output/run.json");
            let destination = if absolute {
                nested.to_str().expect("UTF-8 destination")
            } else {
                "local-output/run.json"
            };
            let output = install.run(&["--case", configured()[0].1, "--out", destination]);
            assert!(output.status.success(), "{}", stderr(&output));
            assert!(output.stdout.is_empty());
            let bytes = fs::read(nested).expect("requested output exists");
            let record: Value = serde_json::from_slice(&bytes).expect("run record");
            assert_eq!(record["retainedLocation"], "run.json");
        }
    }

    #[trace("FR-047-AC-8")]
    #[test]
    fn evidence_store_retained_locations_publish_only_the_canonical_file_name() {
        for copy_output in [false, true] {
            let install = Install::with_body(PASS);
            fs::create_dir_all(install.path().join("spec/evidence")).expect("evidence store");
            let mut args = vec!["--case", configured()[0].1];
            if copy_output {
                args.extend(["--out", "local-output/copy.json"]);
            }
            let output = install.run(&args);
            assert!(output.status.success(), "{}", stderr(&output));
            let runs = install.path().join("spec/evidence/runs/SELFTEST");
            let retained = fs::read_dir(runs)
                .expect("runs directory")
                .next()
                .expect("one record")
                .expect("entry");
            let bytes = fs::read(retained.path()).expect("canonical record");
            let record: Value = serde_json::from_slice(&bytes).expect("run record");
            assert_eq!(
                record["retainedLocation"],
                retained.file_name().to_str().expect("UTF-8 file name")
            );
            if copy_output {
                assert!(output.stdout.is_empty());
                assert_eq!(
                    fs::read(install.path().join("local-output/copy.json")).expect("output copy"),
                    bytes
                );
            } else {
                assert_eq!(output.stdout, bytes);
            }
        }
    }

    #[trace("FR-047-AC-13")]
    #[test]
    fn the_record_carries_exact_intended_use_and_accepted_rating_documents() {
        let install = Install::with_body(PASS);
        let output = install.run(&["--out", "run.json"]);
        assert!(output.status.success(), "{}", stderr(&output));
        let record = install.record();
        assert_eq!(record["tool"], "quire-cli");
        let inputs = &record["validationInputs"];
        assert_eq!(inputs["provided"], true);
        assert!(
            inputs.get("producerVersion").is_none(),
            "validation inputs carry no producerVersion field"
        );
        let documents = inputs["documents"]
            .as_array()
            .expect("validation documents");
        let expected = [
            (
                "FRR-001-high-process-risk.md",
                include_str!("../spec/validation/FRR-001-high-process-risk.md"),
            ),
            (
                "FRR-002-not-high-process-risk.md",
                include_str!("../spec/validation/FRR-002-not-high-process-risk.md"),
            ),
            (
                "IU-001-intended-use.md",
                include_str!("../spec/validation/IU-001-intended-use.md"),
            ),
        ];
        assert_eq!(documents.len(), expected.len());
        for (document, (path, raw)) in documents.iter().zip(expected) {
            assert_eq!(
                document["path"],
                format!("quire-cli/spec/validation/{path}")
            );
            assert_eq!(document["raw"], raw, "authored record {path} was changed");
        }
    }

    #[trace("FR-047-AC-14")]
    #[test]
    fn the_record_version_has_no_surrounding_whitespace() {
        let install = Install::with_body(PASS);
        let output = install.run(&["--out", "run.json"]);
        assert!(output.status.success(), "{}", stderr(&output));
        let record = install.record();
        let version = record["toolVersion"].as_str().expect("version string");
        assert_eq!(version, version.trim());
        assert_eq!(record["anomalySet"]["producerVersion"], version);
    }

    #[trace("FR-047-AC-9")]
    #[test]
    fn the_record_carries_the_embedded_anomaly_documents() {
        let install = Install::with_body(PASS);
        let output = install.run(&["--out", "run.json"]);
        assert!(output.status.success(), "{}", stderr(&output));
        let record = install.record();
        let set = &record["anomalySet"];
        assert_eq!(set["provided"], true);
        assert_eq!(set["producerVersion"], record["toolVersion"]);
        let documents = set["documents"].as_array().expect("document array");
        assert!(documents.iter().any(|document| {
            document["path"] == "quire-cli/spec/anomalies/AN-001-dispatch-only-verification.md"
                && document["raw"]
                    == include_str!("../spec/anomalies/AN-001-dispatch-only-verification.md")
        }));
        for (name, expected_raw) in [
            (
                "AN-002-semantic-huge-exponent-validator-panic.md",
                include_str!("../spec/anomalies/AN-002-semantic-huge-exponent-validator-panic.md"),
            ),
            (
                "AN-003-real-converter-checks-have-no-ci-lane.md",
                include_str!("../spec/anomalies/AN-003-real-converter-checks-have-no-ci-lane.md"),
            ),
            (
                "AN-004-real-tool-target-requires-build-wrapper.md",
                include_str!("../spec/anomalies/AN-004-real-tool-target-requires-build-wrapper.md"),
            ),
            (
                "AN-005-engine-qualification-trace-gaps.md",
                include_str!("../spec/anomalies/AN-005-engine-qualification-trace-gaps.md"),
            ),
            (
                "AN-006-engine-tag-attestation-fails.md",
                include_str!("../spec/anomalies/AN-006-engine-tag-attestation-fails.md"),
            ),
        ] {
            let path = format!("quire-cli/spec/anomalies/{name}");
            let document = documents
                .iter()
                .find(|document| document["path"] == path)
                .unwrap_or_else(|| panic!("missing source record {path}"));
            let raw = document["raw"].as_str().expect("raw anomaly text");
            assert_eq!(raw, expected_raw);
            let frontmatter: Value =
                yaml_serde::from_str(raw.split("---").nth(1).expect("frontmatter"))
                    .expect("anomaly frontmatter");
            assert_eq!(frontmatter["status"], "identified");
            assert_eq!(frontmatter["safety_impact"], "unassessed");
            assert!(frontmatter.get("severity").is_none());
            assert!(frontmatter.get("resolution").is_none());
        }
        for source in quire_rs::selftest::embedded_anomaly_documents() {
            let path = format!("quire-rs/{}", source.path);
            assert!(
                documents
                    .iter()
                    .any(|document| document["path"] == path && document["raw"] == source.content),
                "missing source record {path}"
            );
        }
    }

    /// The rows of the kit's function table.
    const FUNCTIONS: [&str; 8] = [
        "Self-test and version",
        "Parse",
        "Lookup",
        "Edit and fix",
        "Validation",
        "OKF bundle validation",
        "Coverage and matrix",
        "Symbols and trace",
    ];

    fn row(function: &str, result: &str) -> String {
        format!("| {function} | {result} |")
    }

    #[trace("FR-053-AC-1")]
    #[test]
    fn a_run_with_every_test_passing_writes_a_kit_with_each_function_passed() {
        let install = Install::with_body(PASS);
        let output = install.run(&["--out", "run.json", "--kit", "kit.md"]);
        assert!(output.status.success(), "{output:?}");
        let kit = fs::read_to_string(install.dir.path().join("kit.md")).expect("kit");
        let record = install.record("run.json");
        let version = env!("CARGO_PKG_VERSION");
        assert!(
            kit.starts_with(&format!("# Quire CLI {version} (engine ")),
            "{kit}"
        );
        for function in FUNCTIONS {
            assert!(kit.contains(&row(function, "pass")), "{function}: {kit}");
        }
        for (_, test) in configured() {
            assert!(kit.contains(&format!("| `{test}` |")), "{test} is absent");
        }
        assert!(kit.contains(record["timestamp"].as_str().expect("timestamp")));
        assert!(kit.contains("| Run record | run.json |"));
        assert!(kit.contains("`selftest-tests.txt` at the release tag"));
        assert_eq!(
            ix_cli_kit::evidence_kit::wording_findings(&kit),
            Vec::<String>::new()
        );
    }

    #[trace("FR-053-AC-2")]
    #[test]
    fn a_failed_test_marks_only_its_function_as_failed() {
        let failing = "it_002_parse_emits_quire_document_json";
        let install = Install::with_body(&format!(
            "if [ \"$2\" = {failing} ]; then echo 'test result: FAILED. 0 passed; 1 failed;'; \
             exit 101; fi\n{PASS}"
        ));
        let output = install.run(&["--out", "run.json", "--kit", "kit.md"]);
        assert!(!output.status.success(), "{output:?}");
        let kit = fs::read_to_string(install.dir.path().join("kit.md")).expect("kit");
        for function in FUNCTIONS {
            let result = if function == "Parse" { "fail" } else { "pass" };
            assert!(kit.contains(&row(function, result)), "{function}: {kit}");
        }
    }

    #[trace("FR-053-AC-3")]
    #[test]
    fn a_kit_path_that_is_taken_refuses_the_run_and_keeps_the_file() {
        let marker = tempfile::tempdir().expect("temporary directory");
        let started = marker.path().join("started");
        let install = Install::with_body(&format!("touch '{}'", started.display()));
        let kept = install.dir.path().join("kept.md");
        fs::write(&kept, "kept").expect("file");
        for kit in ["kept.md", "run.json"] {
            let output = install.run(&["--out", "run.json", "--kit", kit]);
            assert_eq!(output.status.code(), Some(3), "{kit}: {output:?}");
            assert!(String::from_utf8_lossy(&output.stderr).contains("name a new file"));
            assert!(!install.dir.path().join("run.json").exists(), "{kit}");
            assert!(!started.exists(), "{kit}: a test started");
        }
        assert_eq!(fs::read_to_string(&kept).expect("file"), "kept");
    }

    #[trace("FR-053-AC-4")]
    #[test]
    fn a_kit_that_cannot_be_written_fails_the_command_and_the_record_stays() {
        let install = Install::with_body(PASS);
        fs::write(install.dir.path().join("file"), "").expect("file");
        let output = install.run(&["--out", "run.json", "--kit", "file/kit.md"]);
        assert!(!output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("writing the tool evidence kit"),
            "{output:?}"
        );
        assert!(install.dir.path().join("run.json").is_file());
    }
}

#[cfg(not(selftest_runner))]
mod configuration {
    use ix_trace_rs::trace;

    use super::build_selftest::{listed_tests, ListedTest};

    const SOURCE: &str = "fn helper() {}\n\n\
        // A comment; with a semicolon.\n\
        #[trace(\"FR-001-AC-1\", \"FR-002-AC-2\")]\n#[test]\nfn traced() {}\n\
        #[test]\nfn untraced() {}\n\
        #[trace(\"FR-001\")]\n#[test]\nfn requirement_only() {}\n\
        #[trace(\"FR-001-AC-1\")]\n#[cfg(not(selftest_runner))]\n#[test]\nfn kept_out() {}\n\
        #[trace(\"FR-001-AC-1\")]\n#[ignore]\n#[test]\nfn ignored() {}\n";

    fn read(list: &str) -> Result<Vec<ListedTest>, String> {
        listed_tests(list, |_| Ok(SOURCE.to_owned()))
    }

    #[trace("FR-047-AC-10")]
    #[test]
    fn a_listed_test_takes_its_criteria_from_its_trace_attribute() {
        let tests = read("# comment\n\ncli_x traced\n").expect("list");
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].criteria, ["FR-001-AC-1", "FR-002-AC-2"]);
    }

    #[trace("FR-047-AC-10")]
    #[test]
    fn an_unusable_list_is_refused() {
        for (list, why) in [
            ("cli_x absent\n", "no traced test absent"),
            ("cli_x untraced\n", "no traced test untraced"),
            ("cli_x requirement_only\n", "not an acceptance criterion"),
            ("cli_x traced\ncli_y traced\n", "listed twice"),
            ("traced\n", "is not `<target> <test>`"),
            ("# nothing\n", "names no test"),
            ("cli_x kept_out\n", "no runner would run"),
            ("cli_x ignored\n", "no runner would run"),
        ] {
            let error = read(list).expect_err(list);
            assert!(error.contains(why), "{list:?}: {error}");
        }
    }

    /// Every criterion the shipped record can name is a row of a spec table.
    #[trace("FR-047-AC-10")]
    #[test]
    fn every_listed_criterion_is_defined_in_the_spec() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut spec = String::new();
        for directory in ["spec/functional", "spec/non-functional"] {
            for entry in std::fs::read_dir(root.join(directory)).expect("spec directory") {
                let path = entry.expect("spec entry").path();
                if path.is_file() {
                    spec.push_str(&std::fs::read_to_string(path).expect("spec document"));
                }
            }
        }
        let tests = listed_tests(super::LIST, |target| {
            std::fs::read_to_string(root.join(format!("tests/{target}.rs")))
                .map_err(|error| error.to_string())
        })
        .expect("configured list");
        for test in tests {
            for criterion in test.criteria {
                assert!(
                    spec.contains(&format!("\n| {criterion} |")),
                    "{} traces {criterion}, which no spec table defines",
                    test.id
                );
            }
        }
    }
}

#[cfg(not(selftest_runner))]
#[trace("FR-047-AC-13")]
#[test]
fn validation_embedding_preserves_nested_documents_and_path_order() {
    let root = tempfile::tempdir().expect("repository fixture");
    let directory = root.path().join("spec/validation");
    std::fs::create_dir_all(directory.join("nested")).expect("nested inputs");
    std::fs::write(directory.join("z.md"), "last\n").unwrap();
    std::fs::write(directory.join("nested/IU.md"), "nested \"use\"\n").unwrap();
    std::fs::write(directory.join("a.md"), "first\n").unwrap();
    std::fs::write(directory.join("index.md"), "index\n").unwrap();
    std::fs::write(directory.join("ignored.json"), "{}").unwrap();
    let output = root.path().join("embedded.rs");
    build_documents::embed_documents(root.path(), "spec/validation", None, "DOCUMENTS", &output)
        .unwrap();
    let generated = std::fs::read_to_string(output).unwrap();
    assert_eq!(
        generated,
        concat!(
            "const DOCUMENTS: &[(&str, &str)] = &[\n",
            "    (\"spec/validation/a.md\", \"first\\n\"),\n",
            "    (\"spec/validation/index.md\", \"index\\n\"),\n",
            "    (\"spec/validation/nested/IU.md\", \"nested \\\"use\\\"\\n\"),\n",
            "    (\"spec/validation/z.md\", \"last\\n\"),\n",
            "];\n",
        )
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-5")]
#[test]
fn a_list_that_drops_tests_fails_the_self_test_check() {
    common::fault_check::require_failure(
        "list_prints_the_configured_normal_suite_tests",
        r#"left: "list_prints_the_configured_normal_suite_tests\nunknown_case_is_rejected_before_a_result_file_is_created\n""#,
        r#"[ "$1 $2" = "selftest --list" ] || exec "$REAL" "$@"
"$REAL" "$@" | head -n 2"#,
    );
}

#[cfg(unix)]
#[trace("FR-053-AC-6")]
#[test]
fn every_shipped_test_fails_against_a_silent_program() {
    common::fault_check::require_silent_programs_fail("cli_selftest");
}
