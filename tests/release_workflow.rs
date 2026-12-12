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
        "tag-attestation must have only its independent manual trigger"
    );
    required(tag_triggers, "workflow_dispatch");

    let jobs = required(&tag_attestation, "jobs");
    let preflight = required(required(jobs, "validate-tag"), "steps")
        .as_sequence()
        .expect("tag preflight steps");
    assert_eq!(preflight.len(), 2);
    assert!(
        preflight.iter().all(|step| step.get("uses").is_none()),
        "tag preflight does not invoke actions or check out code"
    );
    let refuse_non_tag = &preflight[0];
    assert_eq!(
        required_str(refuse_non_tag, "if"),
        "github.ref_type != 'tag'"
    );
    assert_eq!(
        required_str(refuse_non_tag, "run"),
        "echo \"::error::dispatch tag attestation on a release tag\" >&2\nexit 1\n"
    );
    let guard = &preflight[1];
    let environment = required(guard, "env");
    assert_eq!(
        environment.as_mapping().map(|mapping| mapping.len()),
        Some(1)
    );
    assert_eq!(
        required_str(environment, "RELEASE_TAG"),
        "${{ github.ref_name }}"
    );
    assert!(
        required_str(guard, "run")
            .contains(r#"[[ ! "$RELEASE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]"#,)
    );
    assert!(required_str(guard, "run").contains("exit 1"));
    assert_eq!(
        required_str(required(jobs, "build-targets"), "needs"),
        "validate-tag"
    );
    assert_eq!(
        required_str(required(jobs, "build"), "needs"),
        "build-targets"
    );
    for name in ["build-targets", "build"] {
        let checkout = &required(required(jobs, name), "steps")[0];
        assert_eq!(required_str(checkout, "uses"), "actions/checkout@v7");
        assert_eq!(
            required_str(required(checkout, "with"), "ref"),
            "${{ github.sha }}"
        );
        assert_eq!(
            required(required(checkout, "with"), "persist-credentials"),
            &Value::Bool(false)
        );
    }
    let attest_job = required(jobs, "attest");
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
