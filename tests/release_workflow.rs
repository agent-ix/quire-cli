use std::collections::BTreeMap;

use ix_trace_rs::trace;
use yaml_serde::Value;

const MANUAL_RELEASE_WORKFLOW: &str = include_str!("../.github/workflows/release.yml");
const TAG_ATTESTATION_WORKFLOW: &str = include_str!("../.github/workflows/tag-attestation.yml");

fn parse_workflow(source: &str) -> Value {
    yaml_serde::from_str(source).expect("workflow must be valid YAML")
}

fn required<'a>(value: &'a Value, key: &str) -> &'a Value {
    value
        .get(key)
        .unwrap_or_else(|| panic!("workflow is missing `{key}`"))
}

fn required_str<'a>(value: &'a Value, key: &str) -> &'a str {
    required(value, key)
        .as_str()
        .unwrap_or_else(|| panic!("workflow field `{key}` must be a string"))
}

#[trace("FR-022-AC-5")]
#[test]
fn manual_publish_workflow_stays_independent_of_tag_attestation() {
    let manual = parse_workflow(MANUAL_RELEASE_WORKFLOW);
    let triggers = required(&manual, "on")
        .as_mapping()
        .expect("manual release triggers must be a mapping");

    assert_eq!(triggers.len(), 1, "manual release must have one trigger");
    let dispatch = triggers
        .get("workflow_dispatch")
        .expect("manual release must remain workflow_dispatch-only");
    assert!(
        triggers.get("push").is_none(),
        "manual release must not publish on tag push"
    );

    let publish_input = required(required(dispatch, "inputs"), "publish");
    assert_eq!(required_str(publish_input, "type"), "boolean");
    assert_eq!(
        required(publish_input, "default"),
        &Value::Bool(false),
        "manual dispatch must default to a dry run"
    );

    let package_steps = required(required(required(&manual, "jobs"), "package"), "steps")
        .as_sequence()
        .expect("package steps must be a sequence");
    let create_release = package_steps
        .iter()
        .find(|step| step.get("name").and_then(Value::as_str) == Some("Create GitHub Release"))
        .expect("manual workflow must create the GitHub Release");
    assert_eq!(
        required_str(create_release, "if"),
        "inputs.publish",
        "GitHub Release creation must be gated by the manual publish input"
    );

    let publish_npm = package_steps
        .iter()
        .find(|step| {
            step.get("name").and_then(Value::as_str)
                == Some("Package and publish the npm distribution")
        })
        .expect("manual workflow must invoke the shared npm publisher");
    assert!(
        required_str(publish_npm, "uses").ends_with("publish-native-npm@main"),
        "manual workflow must keep using the shared npm publisher"
    );
    assert_eq!(
        required(required(publish_npm, "with"), "publish"),
        &Value::String("${{ inputs.publish }}".to_owned()),
        "npm publication must receive the manual publish input"
    );

    let tag_attestation = parse_workflow(TAG_ATTESTATION_WORKFLOW);
    let tag_triggers = required(&tag_attestation, "on");
    assert_eq!(
        tag_triggers.as_mapping().map(|triggers| triggers.len()),
        Some(1),
        "tag-attestation must have only its independent push trigger"
    );
    let tag_push = required(tag_triggers, "push");
    let tags = required(tag_push, "tags")
        .as_sequence()
        .expect("tag-attestation push tags must be a sequence");
    assert!(
        tags.iter().any(|tag| tag.as_str() == Some("v*")),
        "tag-attestation must run on v* tag pushes"
    );
    assert!(
        required(&tag_attestation, "on")
            .get("workflow_run")
            .is_none(),
        "tag-attestation must not wait for the manual release workflow"
    );
    let attest_job = required(required(&tag_attestation, "jobs"), "attest");
    assert_eq!(
        required_str(attest_job, "uses"),
        "agent-ix/engineering-assurance/.github/workflows/release-attestation.yml@v0.9.0",
        "tag-attestation must invoke the Engineering Assurance reusable workflow"
    );
}

#[trace("FR-022-AC-8")]
#[test]
fn tag_attestation_fails_closed_without_retained_release_evidence() {
    let workflow = parse_workflow(TAG_ATTESTATION_WORKFLOW);
    let jobs = required(&workflow, "jobs");
    let build_steps = required(required(jobs, "build"), "steps")
        .as_sequence()
        .expect("build steps must be a sequence");
    let fail_closed = build_steps
        .iter()
        .find(|step| {
            step.get("name").and_then(Value::as_str)
                == Some("Fail closed without retained evidence")
        })
        .expect("tag-attestation must fail closed when retained evidence is absent");
    let command = required_str(fail_closed, "run");
    assert!(
        command.contains("no retained release evidence store") && command.contains("exit 1"),
        "the no-evidence path must fail the build job: {command}"
    );

    let attest = required(jobs, "attest");
    assert_eq!(
        required(attest, "needs"),
        &Value::String("build".to_owned()),
        "attestation must depend on the fail-closed build job"
    );
    let condition = attest.get("if").and_then(Value::as_str);
    assert!(
        condition.is_none() || condition == Some("success()"),
        "attestation must retain the default success gate or use exactly success(), got {condition:?}"
    );
}

#[trace("FR-047-AC-11")]
#[test]
fn release_builds_and_publishes_the_self_test_runners() {
    let workflow = parse_workflow(MANUAL_RELEASE_WORKFLOW);
    let jobs = required(&workflow, "jobs");
    let steps = |job: &str| {
        required(required(jobs, job), "steps")
            .as_sequence()
            .expect("steps must be a sequence")
    };
    let position = |job: &str, name: &str| {
        steps(job)
            .iter()
            .position(|step| step.get("name").and_then(Value::as_str) == Some(name))
            .unwrap_or_else(|| panic!("{job} has no step `{name}`"))
    };

    let checkout = required(required(&steps("build")[0], "with"), "sparse-checkout");
    assert!(
        checkout
            .as_str()
            .is_some_and(|paths| paths.lines().any(|p| p == "tests")),
        "the build needs the test sources: {checkout:?}"
    );

    let package = position("build", "Package the self-test runners");
    assert!(
        position("build", "Stage binary") < package,
        "building the tests rebuilds the release binary, so stage it first"
    );
    let package = &steps("build")[package];
    assert_eq!(required_str(package, "if"), "matrix.musl");
    assert_eq!(
        required_str(required(package, "env"), "QUIRE_SELFTEST_RUNNER_BUILD"),
        "1"
    );
    let script = required_str(package, "run");
    assert!(script.contains("selftest-tests.txt"), "{script}");
    assert!(
        script.contains("quire-selftest-runner-v${VERSION}-${TARGET}.tar.gz"),
        "{script}"
    );

    let permissions = required(required(jobs, "build"), "permissions")
        .as_mapping()
        .expect("build permissions must be a mapping");
    assert_eq!(permissions.len(), 1, "{permissions:?}");
    assert_eq!(
        required_str(required(required(jobs, "build"), "permissions"), "contents"),
        "read",
        "the build job publishes nothing"
    );

    let download = position("package", "Download the self-test runners");
    assert!(
        download < position("package", "Build release tarballs + checksums"),
        "runners must be in release/ before it is checksummed and published"
    );
    assert_eq!(
        required_str(required(&steps("package")[download], "with"), "path"),
        "release"
    );
}

#[trace("FR-053-AC-7")]
#[test]
fn release_writes_the_evidence_kit_from_the_shipped_binary() {
    let workflow = parse_workflow(MANUAL_RELEASE_WORKFLOW);
    let steps = required(required(required(&workflow, "jobs"), "build"), "steps")
        .as_sequence()
        .expect("steps must be a sequence");
    let position = |name: &str| {
        steps
            .iter()
            .position(|step| step.get("name").and_then(Value::as_str) == Some(name))
            .unwrap_or_else(|| panic!("build has no step `{name}`"))
    };

    let kit = position("Write the tool evidence kit");
    assert!(
        position("Package the self-test runners") < kit,
        "the kit needs the packaged runners"
    );
    assert!(
        kit < position("Upload self-test runner artifact"),
        "the kit must be written before the release files are uploaded"
    );
    let kit = &steps[kit];
    assert_eq!(required_str(kit, "if"), "matrix.musl");
    let script = required_str(kit, "run");
    for part in [
        "BIN=\"$GITHUB_WORKSPACE/dist/${TARGET}/quire\"",
        "OUT=\"$GITHUB_WORKSPACE/selftest-dist\"",
        "tar -xzf \"$OUT/quire-selftest-runner-v${VERSION}-${TARGET}.tar.gz\"",
        "cd \"$RUNNER_TEMP/kit\"",
        "\"$BIN\" selftest --run",
        "--out \"$OUT/quire-selftest-record-v${VERSION}-${TARGET}.json\"",
        "--kit \"$OUT/quire-evidence-kit-v${VERSION}-${TARGET}.md\"",
    ] {
        assert!(script.contains(part), "missing `{part}`: {script}");
    }
}

#[trace("FR-054-AC-5")]
#[test]
fn release_packages_the_ix_module_from_the_released_binaries() {
    let workflow = parse_workflow(MANUAL_RELEASE_WORKFLOW);
    let steps = required(required(required(&workflow, "jobs"), "package"), "steps")
        .as_sequence()
        .expect("steps must be a sequence");
    let position = |name: &str| {
        steps
            .iter()
            .position(|step| step.get("name").and_then(Value::as_str) == Some(name))
            .unwrap_or_else(|| panic!("package has no step `{name}`"))
    };
    let package = position("Build the ix module packages");
    assert!(
        package < position("Build release tarballs + checksums"),
        "the packages must be in release/ before it is checksummed"
    );

    let step = &steps[package];
    assert!(step.get("if").is_none(), "every release has the module");
    assert_eq!(
        required(step, "continue-on-error"),
        &Value::Bool(true),
        "a failed package must not stop the release of quire"
    );
    assert_eq!(
        required_str(required(step, "env"), "VERSION"),
        "${{ steps.ver.outputs.version }}"
    );
    let script = required_str(step, "run").replace("\\\n", " ");
    let words: Vec<&str> = script.split_whitespace().collect();
    assert!(
        words.contains(&"tools/ix-module-release/Cargo.toml") && words.contains(&"package"),
        "{script}"
    );
    for option in [["--version", "\"$VERSION\""], ["--out", "ix-module"]] {
        assert!(words.windows(2).any(|pair| pair == option), "{option:?}");
    }

    assert!(
        script.trim_end().ends_with("mv ix-module/* release/"),
        "only a complete set of packages reaches the release: {script}"
    );

    let packaged: BTreeMap<&str, &str> = words
        .iter()
        .filter_map(|word| word.split_once('='))
        .collect();
    let platforms: Vec<String> = include_str!("../module/ix-module.toml")
        .lines()
        .find_map(|line| line.strip_prefix("platforms = "))
        .map(|list| serde_json::from_str(list).expect("platforms"))
        .expect("the manifest lists its platforms on one line");
    assert_eq!(packaged.len(), platforms.len(), "{packaged:?}");
    for platform in &platforms {
        let target = match platform.as_str() {
            "linux/x86_64" => "x86_64-unknown-linux-musl",
            "linux/aarch64" => "aarch64-unknown-linux-musl",
            "macos/x86_64" => "x86_64-apple-darwin",
            "macos/aarch64" => "aarch64-apple-darwin",
            other => panic!("no release target for {other}"),
        };
        assert_eq!(
            packaged.get(platform.as_str()).copied(),
            Some(format!("artifacts/{target}/quire").as_str()),
            "{platform}"
        );
    }
}
