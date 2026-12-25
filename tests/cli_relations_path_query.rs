//! FR-050 process-boundary tests over real committed corpora.

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ix_trace_rs::trace;
use quire_rs::corpus::walk::{load_documents, load_repo, RepoLoad};
use quire_rs::path_query::{
    query_paths, PathQueryCorpus, PathQueryError, PathQueryModules, PathQueryReport,
    PathQueryRequest,
};
use quire_rs::{CorpusMember, Diagnostic, Registry, Spec};
use serde_json::{json, Value};
use tempfile::{tempdir, TempDir};

const MANIFEST: &str = r#"
name: paths-fixture
manifest_version: 1.0.0
version: 1.0.0
semantic:
  package: test/paths
  contract_version: 1.0.0
  exports: [node]
  targets: [json-schema, markdown]
  mappings: [relationships]
edge_types:
  reads: {description: Read a dataset, category: structural}
object_types:
- name: node
  allowed_links: {reads: [node]}
  data_schema: {schema: node.json}
traceability:
  path_families:
    'test/paths:reads':
      verb: reads
      from_types: [node]
      to_types: [node]
      declarations: [frontmatter]
      edge_fields: {}
  path_policies:
  - id: test/read-policy
    version: '1'
    families:
      'test/paths:reads': {directions: [forward], minimum_confidence: declared}
"#;

const SEED: &str = "---\nid: READER\ntype: node\ntitle: Reader\n---\n";
const TARGET: &str = "---\nid: DATASET\ntype: node\ntitle: Dataset\n---\n";
const SOURCE: &str = concat!(
    "---\r\nid: READER\r\ntype: node\r\ntitle: Réader\r\nrelationships:\r\n",
    "  - type: reads\r\n    target: ix://test/destination/DATASET\r\n",
    "  - type: reads\r\n    target: ix://test/destination/MISSING\r\n",
    "  - type: reads\r\n    target: ix://test/destination/DATASET\r\n",
    "---\r\n"
);

fn write(dir: &Path, path: &str, contents: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn git(dir: &Path, args: &[&str], input: Option<&str>) -> String {
    let mut command = Command::new("git");
    command
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn init(dir: &Path, format: &str) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "--object-format", format], None);
}

fn commit(dir: &Path, parent: Option<&str>) -> String {
    git(dir, &["add", "--force", "--all"], None);
    let tree = git(dir, &["write-tree"], None);
    let parent = parent.map_or_else(String::new, |parent| format!("parent {parent}\n"));
    // Build a deterministic fixture object without changing Git identity.
    let body = format!(
        "tree {tree}\n{parent}author Fixture <fixture@example.invalid> 1700000000 +0000\n\
         committer Fixture <fixture@example.invalid> 1700000000 +0000\n\nfixture\n"
    );
    let id = git(
        dir,
        &["hash-object", "-t", "commit", "-w", "--stdin"],
        Some(&body),
    );
    git(dir, &["update-ref", "HEAD", &id], None);
    id
}

struct Rig {
    temp: TempDir,
    module: PathBuf,
    source: PathBuf,
    destination: PathBuf,
    source_revision: String,
    destination_revision: String,
}

impl Rig {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let module = temp.path().join("module");
        write(&module, "manifest.yaml", MANIFEST);
        write(
            &module,
            "node.json",
            r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"relations":{"type":"array"}}}"#,
        );
        let source = temp.path().join("source");
        init(&source, "sha1");
        write(&source, "spec/source.md", SOURCE);
        let source_revision = commit(&source, None);
        let destination = temp.path().join("destination");
        init(&destination, "sha256");
        write(&destination, "spec/dest.md", TARGET);
        write(&destination, "spec/collision.md", SEED);
        let destination_revision = commit(&destination, None);
        Self {
            temp,
            module,
            source,
            destination,
            source_revision,
            destination_revision,
        }
    }

    fn request(&self) -> Value {
        json!({
            "schema": "quire.path-query/v1",
            "policy": {"id": "test/read-policy", "version": "1"},
            "members": [
                {"repo": "Test/Source", "revision": self.source_revision, "coverage": "complete"},
                {"repo": "test/destination", "revision": self.destination_revision, "coverage": "complete"},
            ],
            "scope": "TenantA", "as_of": "2026-04-01T09:00:00Z",
            "seeds": ["ix://test/source/READER"],
            "steps": [{
                "name": "reads-record", "family": "test/paths:reads", "direction": "forward",
                "from_types": ["node"], "to_types": ["node"], "repeat": {"min":1,"max":1}, "where": []
            }],
            "limits": {"max_depth": 8, "max_paths": 10, "max_work": 40}
        })
    }

    fn run(&self, request: &Value, options: &[&str]) -> Output {
        self.invoke(&request.to_string(), false, false, options)
    }

    fn invoke(&self, bytes: &str, stdin: bool, reverse: bool, options: &[&str]) -> Output {
        let mut cmd = common::quire();
        let mut mappings = [
            mapping("TEST/source", &self.source),
            mapping("test/Destination", &self.destination),
        ];
        if reverse {
            mappings.reverse();
        }
        cmd.env("PATH", self.temp.path())
            .args(["relations", "--path-query"]);
        if stdin {
            cmd.arg("-").stdin(Stdio::piped());
        } else {
            write(self.temp.path(), "request.json", bytes);
            cmd.arg(self.temp.path().join("request.json"));
        }
        cmd.arg("--module").arg(&self.module);
        for mapping in mappings {
            cmd.arg("--repo").arg(mapping);
        }
        cmd.args(options)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        if stdin {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(bytes.as_bytes())
                .unwrap();
        }
        child.wait_with_output().unwrap()
    }

    fn direct(&self, body: &Value) -> Result<PathQueryReport, PathQueryError> {
        let make_load = |files: &[(&str, &str)]| {
            load_documents(
                files
                    .iter()
                    .map(|(name, text)| (PathBuf::from(name), text.to_string()))
                    .collect(),
            )
        };
        self.direct_over(
            body,
            make_load(&[("spec/source.md", SOURCE)]),
            make_load(&[("spec/dest.md", TARGET), ("spec/collision.md", SEED)]),
        )
    }

    fn direct_over(
        &self,
        body: &Value,
        source: RepoLoad,
        destination: RepoLoad,
    ) -> Result<PathQueryReport, PathQueryError> {
        let request = PathQueryRequest::from_json(body.to_string().as_bytes())?;
        let registry = Registry::load_module_set(&[&self.module]).unwrap();
        assert!(registry.failures().is_empty(), "{:?}", registry.failures());
        let spec = Spec::from_members(vec![
            CorpusMember {
                identity: Some("test/source".to_owned()),
                load: source,
            },
            CorpusMember {
                identity: Some("test/destination".to_owned()),
                load: destination,
            },
        ])
        .unwrap();
        let corpus = PathQueryCorpus::from_spec(&spec, &registry, request.members()).unwrap();
        let modules = PathQueryModules::from_registry(&registry);
        query_paths(Some(&corpus), &modules, &request)
    }

    fn with_evidence(&self) -> Value {
        let mut request = self.request();
        let first = self.direct(&request).unwrap().paths.remove(0);
        request["evidence"] = json!({
            "required_kinds": ["authority"],
            "records": [{
                "kind": "authority", "producer": "filament", "record_id": "decision-42",
                "record_revision": "review-2", "state": "current", "outcome": "deny", "premises": null,
                "binding": {
                    "root": first.root, "hops": first.hops, "scope": request["scope"], "as_of": request["as_of"],
                    "members": [
                        {"repo":"test/destination", "revision":self.destination_revision},
                        {"repo":"test/source", "revision":self.source_revision},
                    ],
                    "policy": request["policy"]
                }
            }]
        });
        request
    }
}

fn mapping(identity: &str, path: &Path) -> String {
    format!("{identity}={}", path.display())
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn report(output: &Output, code: i32) -> Value {
    assert_eq!(output.status.code(), Some(code), "{}", stderr(output));
    assert!(output.stderr.is_empty(), "{}", stderr(output));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn failure(output: &Output, code: i32) -> String {
    assert_eq!(output.status.code(), Some(code), "{}", stderr(output));
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    assert!(!output.stderr.is_empty());
    stderr(output)
}

#[test]
#[trace("FR-050-AC-1", "FR-006-AC-2", "FR-006-AC-6")]
fn canonical_report_matches_direct_engine_across_streams_and_checkout_changes() {
    let rig = Rig::new();
    let request = rig.with_evidence();
    let direct = rig.direct(&request).unwrap();
    assert_eq!(direct.paths.len(), 2);
    assert_eq!(direct.paths[0].evidence[0].outcome, "deny");
    assert!(direct
        .gaps
        .iter()
        .any(|gap| gap.code.as_str() == "dangling_target"));
    let expected = format!("{}\n", serde_json::to_string(&direct).unwrap()).into_bytes();
    let bytes = format!(" \n\t{request}\r\n");
    let file = rig.invoke(&bytes, false, false, &["--json"]);
    assert_eq!(report(&file, 0), serde_json::to_value(&direct).unwrap());
    assert_eq!(file.stdout, expected);
    let mut denial_only = request.clone();
    denial_only["steps"] = json!([]);
    denial_only["evidence"]["records"][0]["binding"]["hops"] = json!([]);
    let denied = report(&rig.run(&denial_only, &["--json", "--strict"]), 0);
    assert_eq!(denied["status"], "complete");
    assert_eq!(denied["paths"][0]["evidence"][0]["outcome"], "deny");
    let stdin = rig.invoke(&bytes, true, false, &["--json"]);
    assert_eq!(report(&stdin, 0), serde_json::to_value(&direct).unwrap());
    assert_eq!(stdin.stdout, expected);
    let pretty = rig.run(&request, &["--json", "--pretty"]);
    assert_eq!(report(&pretty, 0), serde_json::to_value(&direct).unwrap());
    assert_eq!(
        pretty.stdout,
        format!("{}\n", serde_json::to_string_pretty(&direct).unwrap()).into_bytes()
    );
    write(&rig.source, "spec/source.md", SEED);
    write(&rig.source, "spec/untracked.md", SOURCE);
    write(&rig.source, ".gitignore", "spec/\n");
    let repeat = rig.invoke(&bytes, false, true, &["--json"]);
    assert_eq!(report(&repeat, 0), serde_json::to_value(&direct).unwrap());
    assert_eq!(repeat.stdout, expected);
    failure(
        &rig.invoke(&format!("{bytes}{{}}"), true, false, &["--json"]),
        3,
    );
}

#[test]
#[trace("FR-050-AC-2", "FR-050-AC-3")]
fn human_coordinates_and_strict_exit_follow_the_full_report() {
    let rig = Rig::new();
    let mut request = rig.with_evidence();
    let uncapped = rig.run(&request, &[]);
    assert!(uncapped.status.success(), "{}", stderr(&uncapped));
    let uncapped = String::from_utf8(uncapped.stdout).unwrap();
    assert!(
        uncapped.lines().any(|line| {
            line.starts_with("Gap dangling_target repo=test/source step=reads-record")
                && line.contains("spec/source.md bytes ")
                && line.ends_with("reference=ix://test/destination/MISSING")
        }),
        "{uncapped}"
    );
    request["limits"]["max_paths"] = json!(1);
    request["members"][1]["coverage"] = json!("partial");
    let direct = rig.direct(&request).unwrap();
    let ordinary = rig.run(&request, &["--json"]);
    let strict = rig.run(&request, &["--json", "--strict"]);
    assert_eq!(report(&ordinary, 0)["truncation"], json!(["max_paths"]));
    assert_eq!(report(&strict, 1), serde_json::to_value(&direct).unwrap());
    assert_eq!(strict.stdout, ordinary.stdout);
    let human = rig.run(&request, &[]);
    assert!(human.status.success(), "{}", stderr(&human));
    assert!(human.stderr.is_empty());
    let human = String::from_utf8(human.stdout).unwrap();
    let [start, end] = direct.paths[0].hops[0].occurrence.span;
    let member = format!("Member test/source@{} (complete)", rig.source_revision);
    let span = format!(
        "via test/source@{} spec/source.md bytes {start}..{end}",
        rig.source_revision
    );
    let ordered = [
        "Policy test/read-policy@1",
        "Scope TenantA",
        "As of 2026-04-01T09:00:00Z",
        member.as_str(),
        "Limits max_depth=8 max_paths=1 max_work=40",
        "Result partial (paths=1)",
        "Path ix://test/source/READER",
        "reads-record forward -> ix://test/destination/DATASET",
        span.as_str(),
        "Evidence authority filament decision-42@review-2 outcome=deny",
        "Gap partial_source repo=test/destination",
        "Truncation max_paths",
    ];
    let mut remaining = human.as_str();
    for item in ordered {
        remaining = remaining
            .split_once(item)
            .unwrap_or_else(|| panic!("'{item}' missing in {human}"))
            .1;
    }
    assert!(!human.contains(&rig.temp.path().display().to_string()));

    // A readable seed without outgoing relationships yields zero matches.
    request["seeds"] = json!(["ix://test/destination/DATASET"]);
    request["members"][1]["coverage"] = json!("complete");
    let complete = rig.run(&request, &[]);
    let complete_strict = rig.run(&request, &["--strict"]);
    assert!(complete.status.success());
    assert!(complete_strict.status.success());
    assert_eq!(complete_strict.stdout, complete.stdout);
    let complete = String::from_utf8(complete.stdout).unwrap();
    assert!(complete.contains("Scope TenantA\n"));
    assert!(complete.contains("Result complete (paths=0)"));
    request["scope"] = json!("tenanta");
    request["members"][0]["coverage"] = json!("partial");
    let partial = rig.run(&request, &[]);
    let partial_strict = rig.run(&request, &["--strict"]);
    assert!(partial.status.success());
    assert_eq!(partial_strict.status.code(), Some(1));
    assert_eq!(partial_strict.stdout, partial.stdout);
    let partial = String::from_utf8(partial.stdout).unwrap();
    assert!(partial.contains("Scope tenanta\n"));
    assert!(partial.contains("Result partial (paths=0)"));
}

#[test]
#[trace("FR-050-AC-4", "FR-006-AC-1", "FR-006-AC-3", "NFR-005-AC-2")]
fn fatal_diagnostics_preserve_engine_codes_subjects_and_candidates() {
    let rig = Rig::new();
    failure(&rig.invoke("[", true, false, &["--json"]), 3);
    for (field, value, expected) in [
        ("schema", json!("quire.path-query/v2"), "invalid_request"),
        (
            "policy",
            json!({"id":"test/read-policy", "version":"2"}),
            "unknown_policy",
        ),
        ("seeds", json!(["READER"]), "ambiguous_seed"),
    ] {
        let mut request = rig.request();
        request[field] = value;
        let direct = rig.direct(&request).unwrap_err();
        let human = failure(&rig.run(&request, &["--json"]), 3);
        assert!(human.starts_with(expected), "{human}");
        let expected_diagnostic = Diagnostic::from(direct).to_json();
        let diagnostic = failure(
            &rig.run(&request, &["--json", "--diagnostics-format=json"]),
            3,
        );
        assert_eq!(
            serde_json::from_str::<Value>(&diagnostic).unwrap(),
            expected_diagnostic
        );
        if expected == "ambiguous_seed" {
            assert_eq!(
                human,
                "ambiguous_seed: READER (ix://test/destination/READER, ix://test/source/READER)\n"
            );
        }
    }
    let mut request = rig.request();
    request["steps"][0]["family"] = json!("test/paths:unknown");
    assert!(failure(&rig.run(&request, &["--json"]), 3).starts_with("invalid_step:"));
    request["steps"][0]["family"] = json!("test/paths:reads");
    request["steps"][0]["direction"] = json!("reverse");
    assert!(failure(&rig.run(&request, &["--json"]), 2).starts_with("policy_refusal:"));

    let mut request = rig.request();
    request["members"][0]["revision"] = json!(rig.source_revision.to_uppercase());
    assert!(failure(&rig.run(&request, &["--json"]), 3).contains("full lowercase"));
    let duplicate = mapping("test/source", &rig.source);
    assert!(
        failure(&rig.run(&rig.request(), &["--repo", &duplicate]), 3).contains("duplicate --repo")
    );
    let escaped = mapping("test/extra", &rig.source.join(".."));
    assert!(failure(&rig.run(&rig.request(), &["--repo", &escaped]), 2).contains("PathTraversal"));
    let extra = mapping("test/extra", &rig.source);
    assert!(failure(&rig.run(&rig.request(), &["--repo", &extra]), 3).contains("outside"));
    request = rig.request();
    request["members"][0]["coverage"] = json!("unavailable");
    assert!(failure(&rig.run(&request, &["--json"]), 3).contains("no --repo mapping"));
}

#[test]
#[trace("FR-050-AC-4", "FR-050-AC-6")]
fn member_mapping_is_required_only_for_available_members() {
    let rig = Rig::new();
    let mut request = rig.request();
    let run_unmapped = |request: &Value, module: Option<&Path>| {
        let name = "unmapped.json";
        write(rig.temp.path(), name, &request.to_string());
        let mut command = common::quire();
        command.args(["relations", "--json", "--path-query"]);
        command.arg(rig.temp.path().join(name));
        if let Some(module) = module {
            command.arg("--module").arg(module);
        }
        command.output().unwrap()
    };
    assert!(failure(&run_unmapped(&request, None), 3).contains("--module"));
    assert!(
        failure(&run_unmapped(&request, Some(&rig.module)), 3).contains("missing --repo mapping")
    );
    request["members"][0]["coverage"] = json!("unavailable");
    request["members"][1]["coverage"] = json!("unavailable");
    // A deliberately unavailable member has no local object format to check.
    request["members"][0]["revision"] = json!("producer-revision");
    let value = report(&run_unmapped(&request, Some(&rig.module)), 0);
    assert_eq!(value["paths"], json!([]));
    assert_eq!(value["status"], "partial");
    assert_eq!(
        value["gaps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|gap| (&gap["code"], &gap["repo"]))
            .collect::<Vec<_>>(),
        [
            (&json!("missing_member"), &json!("test/destination")),
            (&json!("missing_member"), &json!("test/source"))
        ]
    );
}

#[test]
#[trace("FR-030-AC-30")]
fn path_queries_keep_explicit_dependency_modules_ahead_of_installed_copies() {
    let rig = Rig::new();
    write(
        &rig.module,
        "manifest.yaml",
        &format!("{MANIFEST}\ndepends_on:\n- name: paths-provider\n  version_range: ^1.0.0\n"),
    );
    let explicit = rig.temp.path().join("explicit");
    let installed = rig.temp.path().join("installed");
    let provider = r#"
name: paths-provider
manifest_version: 1.0.0
version: 1.0.0
artifact_types: []
semantic:
  package: test/provider
  contract_version: 1.0.0
  exports: []
  targets: [json-schema, markdown]
  mappings: []
"#;
    write(&explicit, "manifest.yaml", provider);
    write(&installed, "provider/manifest.yaml", provider);
    let mut request = rig.request();
    for member in request["members"].as_array_mut().unwrap() {
        member["coverage"] = json!("unavailable");
    }
    write(rig.temp.path(), "request.json", &request.to_string());
    let output = common::quire()
        .env("IX_HOME", rig.temp.path().join("ix-home"))
        .env("IX_FILAMENT_MODULES_PATH", &installed)
        .env_remove("IX_SCHEMA_PATH")
        .args(["relations", "--json", "--path-query"])
        .arg(rig.temp.path().join("request.json"))
        .arg("--module")
        .arg(&rig.module)
        .arg("--module")
        .arg(explicit)
        .output()
        .unwrap();
    assert_eq!(report(&output, 0)["schema"], "quire.path-report/v1");
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-4")]
fn explicit_module_refuses_a_symlink_outside_the_module_root() {
    let rig = Rig::new();
    let schema = rig.module.join("node.json");
    let external = rig.temp.path().join("external.json");
    fs::rename(&schema, &external).unwrap();
    std::os::unix::fs::symlink(external, schema).unwrap();
    let error = failure(&rig.run(&rig.request(), &["--json"]), 2);
    assert!(
        error.contains("PathTraversal") && error.contains("node.json"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
#[trace("FR-005-AC-4", "FR-050-AC-4")]
fn explicit_module_refuses_an_unreferenced_nested_escaping_symlink() {
    let rig = Rig::new();
    let request = rig.request();
    let nested = rig.module.join("notes/nested");
    fs::create_dir_all(&nested).unwrap();
    // An internal directory link leads back to a directory already in scope.
    std::os::unix::fs::symlink(&rig.module, nested.join("module")).unwrap();
    report(&rig.run(&request, &["--json"]), 0);

    write(rig.temp.path(), "outside/example.json", "{}");
    std::os::unix::fs::symlink(rig.temp.path().join("outside"), nested.join("external")).unwrap();
    let error = failure(&rig.run(&request, &["--json"]), 2);
    assert!(
        error.contains("PathTraversal") && error.contains("notes/nested/external"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-4", "FR-006-AC-1")]
fn an_unreadable_declared_module_schema_exits_two() {
    use std::os::unix::fs::PermissionsExt;

    let rig = Rig::new();
    let schema = rig.module.join("node.json");
    let permissions = fs::metadata(&schema).unwrap().permissions();
    let request = rig.request();
    let readable = rig.run(&request, &["--json"]);
    report(&readable, 0);

    fs::set_permissions(&schema, fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(
        fs::File::open(&schema).unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let refused = rig.run(&request, &["--json"]);
    fs::set_permissions(&schema, permissions).unwrap();
    assert!(failure(&refused, 2).contains("node.json"));

    write(&rig.module, "unused.json", "{}");
    fs::set_permissions(
        rig.module.join("unused.json"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let unused = rig.run(&request, &["--json"]);
    report(&unused, 0);
    assert_eq!(unused.stdout, readable.stdout);
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-4", "FR-006-AC-1")]
fn unreadable_module_local_schema_refs_exit_two_at_each_depth() {
    use std::os::unix::fs::PermissionsExt;

    let rig = Rig::new();
    let base = "https://schemas.agent-ix.org/test/paths/1.0.0";
    let dialect = "https://json-schema.org/draft/2020-12/schema";
    for (name, schema) in [
        (
            "node.json",
            json!({
                "$schema": dialect, "$id": format!("{base}/node.json"), "type": "object",
                "properties": {"relations": {"$ref": format!("{base}/sibling.json#/$defs/relations")}}
            }),
        ),
        (
            "sibling.json",
            json!({
                "$schema": dialect, "$id": format!("{base}/sibling.json"),
                "$defs": {"relations": {"$ref": format!("{base}/nested/leaf.json")}}
            }),
        ),
        (
            "nested/leaf.json",
            json!({
                "$schema": dialect, "$id": format!("{base}/nested/leaf.json"), "type": "array"
            }),
        ),
    ] {
        write(&rig.module, name, &schema.to_string());
    }
    let request = rig.request();
    let readable = rig.run(&request, &["--json"]);
    report(&readable, 0);
    for name in ["sibling.json", "nested/leaf.json"] {
        let path = rig.module.join(name);
        let permissions = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(
            fs::File::open(&path).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        let refused = rig.run(&request, &["--json"]);
        fs::set_permissions(path, permissions).unwrap();
        assert!(failure(&refused, 2).contains(name), "{name}");
    }

    let unused = rig.module.join("nested/unused.json");
    write(&rig.module, "nested/unused.json", "{}");
    fs::set_permissions(unused, fs::Permissions::from_mode(0o000)).unwrap();
    let still_readable = rig.run(&request, &["--json"]);
    report(&still_readable, 0);
    assert_eq!(still_readable.stdout, readable.stdout);

    write(
        &rig.module,
        "nested/leaf.json",
        &json!({
            "$schema": dialect, "$id": format!("{base}/nested/leaf.json"),
            "$ref": format!("{base}/sibling.json#/$defs/relations")
        })
        .to_string(),
    );
    let cyclic = rig.run(&request, &["--json"]);
    assert!(failure(&cyclic, 3).contains("semantic.schema-ref-cycle"));
}

#[test]
#[trace("FR-050-AC-5")]
fn conflicts_name_path_query_and_the_other_mode() {
    let rig = Rig::new();
    let request = rig.request();
    for (flag, value) in [
        ("--scope", Some(".")),
        ("--relation", Some("reads")),
        ("--design", None),
        ("--flow", None),
        ("--health-data-flows", None),
        ("--pretty", None),
    ] {
        let mut args = vec![flag];
        args.extend(value);
        let error = failure(&rig.run(&request, &args), 3);
        assert!(
            error.contains("--path-query") && error.contains(flag),
            "{error}"
        );
    }
    let mut cmd = common::quire();
    let output = cmd
        .args(["relations", "--path-query", "-", "--path-query", "-"])
        .output()
        .unwrap();
    assert!(failure(&output, 3).contains("--path-query"));
}

#[test]
#[trace("FR-050-AC-6")]
fn selected_commit_controls_paths_and_worktree_is_untouched() {
    let rig = Rig::new();
    fs::remove_file(rig.source.join("spec/source.md")).unwrap();
    write(&rig.source, "spec/tracked-but-ignored.md", SOURCE);
    write(&rig.source, ".gitignore", "/spec/tracked-but-ignored.md\n");
    write(&rig.source, "spec/.hidden.md", SOURCE);
    write(&rig.source, "spec/{{template}}/source.md", SOURCE);
    let next = commit(&rig.source, Some(&rig.source_revision));
    let mut request = rig.request();
    let porcelain = git(&rig.source, &["status", "--porcelain"], None);
    let head = fs::read(rig.source.join(".git/HEAD")).unwrap();
    let index = fs::read(rig.source.join(".git/index")).unwrap();
    assert_eq!(
        report(&rig.run(&request, &["--json"]), 0)["paths"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    request["members"][0]["revision"] = json!(next);
    let next_report = report(&rig.run(&request, &["--json"]), 0);
    // The hidden and the template documents are outside the corpus; the ignore
    // rule does not apply to the tracked one.
    assert_eq!(
        witness_documents(&next_report),
        ["spec/tracked-but-ignored.md", "spec/tracked-but-ignored.md"]
    );
    assert_eq!(head, fs::read(rig.source.join(".git/HEAD")).unwrap());
    assert_eq!(index, fs::read(rig.source.join(".git/index")).unwrap());
    assert_eq!(
        porcelain,
        git(&rig.source, &["status", "--porcelain"], None)
    );
}

/// The document that holds the reference of each path.
fn witness_documents(report: &Value) -> Vec<&str> {
    report["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|witness| witness["hops"][0]["occurrence"]["path"].as_str().unwrap())
        .collect()
}

/// One reference and nothing that is dangling, so a strict run over it passes.
const WHOLE: &str = "---\nid: READER\ntype: node\ntitle: Reader\nrelationships:\n  \
                     - type: reads\n    target: ix://test/destination/DATASET\n---\n";

/// The request that pins the source member as its work tree now stands.
fn pinned_now(rig: &Rig) -> Value {
    let pin = commit(&rig.source, Some(&rig.source_revision));
    let mut request = rig.request();
    request["members"][0]["revision"] = json!(pin);
    request
}

/// Requires a strict run to fail on a report that names `path` as not read.
fn assert_names_unread(rig: &Rig, request: &Value, path: &str) {
    let value = report(&rig.run(request, &["--json", "--strict"]), 1);
    assert_eq!(value["status"], "partial", "{value}");
    assert_eq!(value["members"][1]["coverage"], "partial", "{value}");
    assert!(
        value["gaps"].as_array().unwrap().iter().any(|gap| {
            gap["code"] == "partial_source"
                && gap["repo"] == "test/source"
                && gap["reference"] == path
        }),
        "{path} is not named: {value}"
    );
}

/// Requires a strict run to pass with the one path that `document` holds.
fn assert_reads(rig: &Rig, request: &Value, document: &str) {
    let value = report(&rig.run(request, &["--json", "--strict"]), 0);
    assert_eq!(value["status"], "complete", "{value}");
    assert_eq!(witness_documents(&value), [document], "{value}");
}

#[cfg(unix)]
fn link(target: &str, path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(target, path).unwrap();
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-7")]
fn a_linked_document_is_named_and_the_query_is_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    write(&rig.source, "shared/source.md", WHOLE);
    link("../shared/source.md", &rig.source.join("spec/link.md"));
    assert_names_unread(&rig, &pinned_now(&rig), "spec/link.md");
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-7")]
fn a_linked_directory_is_named_and_the_query_is_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    write(&rig.source, "shared/source.md", WHOLE);
    link("../shared", &rig.source.join("spec/folder"));
    assert_names_unread(&rig, &pinned_now(&rig), "spec/folder");
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-7")]
fn a_link_that_leads_nowhere_in_the_commit_is_named() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    link(
        "/outside/the/commit.md",
        &rig.source.join("spec/absolute.md"),
    );
    link("loop", &rig.source.join("spec/loop"));
    let request = pinned_now(&rig);
    assert_names_unread(&rig, &request, "spec/absolute.md");
    assert_names_unread(&rig, &request, "spec/loop");
}

// A dot in the name of a linked directory does not make it a file.
#[cfg(unix)]
#[test]
#[trace("FR-050-AC-7")]
fn a_linked_directory_outside_the_commit_is_named_with_a_dot_in_its_name() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    write(rig.temp.path(), "shared.v1/source.md", WHOLE);
    link("../../shared.v1", &rig.source.join("spec/shared.v1"));
    assert_names_unread(&rig, &pinned_now(&rig), "spec/shared.v1");
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-7")]
fn a_link_to_what_is_read_under_its_own_name_is_not_named() {
    let rig = Rig::new();
    write(&rig.source, "spec/a/source.md", WHOLE);
    fs::remove_file(rig.source.join("spec/source.md")).unwrap();
    link("a/source.md", &rig.source.join("spec/alias.md"));
    link("a", &rig.source.join("spec/alias-folder"));
    link("alias-folder/source.md", &rig.source.join("spec/chain.md"));
    // A link to a file of another type hides no document.
    link("../shared/logo.png", &rig.source.join("spec/logo.png"));
    write(&rig.source, "shared/logo.png", "png");
    assert_reads(&rig, &pinned_now(&rig), "spec/a/source.md");
}

#[test]
#[trace("FR-050-AC-8")]
fn a_submodule_is_named_and_the_query_is_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    let submodule = rig.source.join("spec/vendor");
    init(&submodule, "sha1");
    write(&submodule, "source.md", WHOLE);
    commit(&submodule, None);
    assert_names_unread(&rig, &pinned_now(&rig), "spec/vendor");
}

#[test]
#[trace("FR-050-AC-9")]
fn a_tracked_document_under_an_ignore_rule_is_read() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", WHOLE);
    write(&rig.source, ".gitignore", "/spec/source.md\n");
    assert_reads(&rig, &pinned_now(&rig), "spec/source.md");
    write(&rig.source, ".gitignore", "/spec/\n");
    assert_reads(&rig, &pinned_now(&rig), "spec/source.md");
}

#[test]
#[trace("FR-050-AC-9")]
fn a_document_with_an_upper_case_extension_is_read() {
    let rig = Rig::new();
    fs::remove_file(rig.source.join("spec/source.md")).unwrap();
    write(&rig.source, "spec/upper.MD", WHOLE);
    assert_reads(&rig, &pinned_now(&rig), "spec/upper.MD");
}

#[test]
#[trace("FR-050-AC-10")]
fn an_unclosed_frontmatter_block_is_named_and_the_query_is_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", SEED);
    let unclosed = WHOLE.strip_suffix("---\n").unwrap();
    write(&rig.source, "spec/unclosed.md", unclosed);
    assert_names_unread(&rig, &pinned_now(&rig), "spec/unclosed.md");
}

#[test]
#[trace("FR-050-AC-11")]
fn a_lost_page_is_named_and_the_query_is_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", WHOLE);
    write(&rig.source, "spec/README.md", "# Notes\n");
    assert_reads(&rig, &pinned_now(&rig), "spec/source.md");
    let pages = [
        ("spec/sensor.md", "# SENSOR-1\n"),
        ("spec/FR-002.md", "# FR-002\n"),
        ("spec/ISO-9001.md", "# ISO-9001\n"),
    ];
    for (path, text) in pages {
        write(&rig.source, path, text);
    }
    let request = pinned_now(&rig);
    for (path, _) in pages {
        assert_names_unread(&rig, &request, path);
    }
}

/// Requires the record `spec/grant.md` to be read while it is whole, and to be
/// named once `damaged` is all that is left of it.
fn assert_damaged_record_is_named(damaged: &str) {
    let rig = Rig::new();
    write(&rig.source, "spec/source.md", WHOLE);
    write(
        &rig.source,
        "spec/grant.md",
        "---\nid: GRANT\ntype: node\ntitle: Grant\n---\n# Approved grant\n",
    );
    assert_reads(&rig, &pinned_now(&rig), "spec/source.md");
    write(&rig.source, "spec/grant.md", damaged);
    assert_names_unread(&rig, &pinned_now(&rig), "spec/grant.md");
}

#[test]
#[trace("FR-050-AC-12")]
fn an_empty_record_is_named_and_the_query_is_partial() {
    assert_damaged_record_is_named("");
}

#[test]
#[trace("FR-050-AC-12")]
fn a_white_space_record_is_named_and_the_query_is_partial() {
    assert_damaged_record_is_named("\n\n");
}

#[test]
#[trace("FR-050-AC-12")]
fn a_record_without_its_frontmatter_is_named_and_the_query_is_partial() {
    assert_damaged_record_is_named("# Approved grant\nsome prose\n");
}

#[test]
#[trace("FR-050-AC-6")]
fn tracked_whitelists_include_the_same_hidden_documents_as_the_ordinary_walk() {
    let rig = Rig::new();
    fs::rename(
        rig.source.join("spec/source.md"),
        rig.source.join("spec/.hidden-source.md"),
    )
    .unwrap();
    write(
        &rig.source,
        "spec/.hidden-directory/.included.md",
        &SOURCE.replace("READER", "HIDDEN"),
    );
    write(&rig.source, "spec/.excluded.md", SOURCE);
    write(
        &rig.source,
        "spec/.gitignore",
        ".hidden-source.md\n!.hidden-directory/\n!.hidden-directory/.included.md\n",
    );
    write(&rig.source, "spec/.ignore", "!.hidden-source.md\n");
    let revision = commit(&rig.source, Some(&rig.source_revision));
    let mut request = rig.request();
    request["members"][0]["revision"] = json!(revision);
    request["seeds"] = json!(["ix://test/source/READER", "ix://test/source/HIDDEN"]);

    let from_ordinary_walk = |root: &Path| {
        let load = load_repo(&root.join("spec"));
        // Reuse the ordinary walk's membership and supply repository-relative
        // coordinates so the report can be compared byte for byte.
        load_documents(
            load.documents
                .iter()
                .map(|doc| {
                    (
                        doc.path.strip_prefix(root).unwrap().to_path_buf(),
                        doc.raw().to_owned(),
                    )
                })
                .collect(),
        )
    };
    let expected = rig
        .direct_over(
            &request,
            from_ordinary_walk(&rig.source),
            from_ordinary_walk(&rig.destination),
        )
        .unwrap();
    let mut paths: Vec<_> = expected
        .paths
        .iter()
        .map(|witness| witness.hops[0].occurrence.path.as_str())
        .collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "spec/.hidden-directory/.included.md",
            "spec/.hidden-directory/.included.md",
            "spec/.hidden-source.md",
            "spec/.hidden-source.md",
        ]
    );
    let pinned = rig.run(&request, &["--json"]);
    report(&pinned, 0);
    assert_eq!(
        pinned.stdout,
        format!("{}\n", serde_json::to_string(&expected).unwrap()).into_bytes()
    );
}

fn loose_object(dir: &Path, id: &str) -> PathBuf {
    let (prefix, rest) = id.split_at(2);
    dir.join(".git/objects").join(prefix).join(rest)
}

#[test]
#[trace("FR-050-AC-6")]
fn unreadable_objects_distinguish_member_loss_from_partial_coverage() {
    let rig = Rig::new();
    write(&rig.source, "spec/subdir/child.md", TARGET);
    write(
        &rig.source,
        "spec/losable.md",
        &TARGET.replace("DATASET", "ANOTHER"),
    );
    let pin = commit(&rig.source, Some(&rig.source_revision));
    let mut request = rig.request();
    request["members"][0]["revision"] = json!(pin);
    let resolve = |suffix: &str| git(&rig.source, &["rev-parse", &format!("{pin}{suffix}")], None);
    for (id, gap, coverage) in [
        (pin.clone(), "missing_member", "unavailable"),
        (resolve("^{tree}"), "missing_member", "unavailable"),
        (resolve(":spec"), "missing_member", "unavailable"),
        (resolve(":spec/subdir"), "partial_source", "partial"),
        (resolve(":spec/losable.md"), "partial_source", "partial"),
    ] {
        let path = loose_object(&rig.source, &id);
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        let value = report(&rig.run(&request, &["--json", "--strict"]), 1);
        fs::write(path, bytes).unwrap();
        assert_eq!(value["members"][1]["coverage"], coverage);
        assert!(value["gaps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["code"] == gap && item["repo"] == "test/source"));
        assert_eq!(
            value["paths"].as_array().unwrap().len(),
            if coverage == "partial" { 2 } else { 0 }
        );
    }
    let blob = resolve(":spec/losable.md");
    request["members"][0]["revision"] = json!(blob);
    assert!(failure(&rig.run(&request, &["--json"]), 3).contains("does not name a commit"));

    fs::remove_dir_all(rig.source.join("spec")).unwrap();
    let absent = commit(&rig.source, Some(&pin));
    request["members"][0]["revision"] = json!(absent);
    assert!(failure(&rig.run(&request, &["--json"]), 3).contains("spec/ document tree"));
    write(&rig.source, "spec", "this is a blob");
    let wrong_type = commit(&rig.source, Some(&absent));
    request["members"][0]["revision"] = json!(wrong_type);
    assert!(failure(&rig.run(&request, &["--json"]), 3).contains("spec/ document tree"));
}

/// Runs `request` under `--strict` and requires a report that says the source
/// member was only partly read.
fn assert_partial_source(rig: &Rig, request: &Value) {
    let value = report(&rig.run(request, &["--json", "--strict"]), 1);
    assert_eq!(value["members"][1]["coverage"], "partial", "{value}");
    assert!(
        value["gaps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|gap| gap["code"] == "partial_source" && gap["repo"] == "test/source"),
        "{value}"
    );
}

#[test]
#[trace("FR-050-AC-6")]
fn a_lost_or_damaged_tracked_object_makes_the_source_partial() {
    let rig = Rig::new();
    write(&rig.source, "spec/.gitignore", "unused\n");
    write(
        &rig.source,
        "spec/losable.md",
        &TARGET.replace("DATASET", "ANOTHER"),
    );
    let pin = commit(&rig.source, Some(&rig.source_revision));
    let mut request = rig.request();
    request["members"][0]["revision"] = json!(pin);
    report(&rig.run(&request, &["--json", "--strict"]), 1);
    let object = |path: &str| {
        let id = git(&rig.source, &["rev-parse", &format!("{pin}:{path}")], None);
        loose_object(&rig.source, &id)
    };

    // The ignore file that decides which documents are read is gone.
    let ignore = object("spec/.gitignore");
    let bytes = fs::read(&ignore).unwrap();
    fs::remove_file(&ignore).unwrap();
    assert_partial_source(&rig, &request);
    fs::write(&ignore, bytes).unwrap();

    // A document object that holds another object's content.
    let losable = object("spec/losable.md");
    let bytes = fs::read(object("spec/source.md")).unwrap();
    fs::remove_file(&losable).unwrap();
    fs::write(&losable, bytes).unwrap();
    assert_partial_source(&rig, &request);
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-6")]
fn a_tracked_name_that_is_not_utf8_makes_the_source_partial() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let rig = Rig::new();
    let blob = git(&rig.source, &["hash-object", "-w", "--stdin"], Some(TARGET));
    let mut entry = format!("100644,{blob},spec/lost-").into_bytes();
    entry.extend_from_slice(b"\xff.md");
    git(&rig.source, &["add", "--all"], None);
    let status = Command::new("git")
        .current_dir(&rig.source)
        .args(["update-index", "--add", "--cacheinfo"])
        .arg(OsString::from_vec(entry))
        .status()
        .unwrap();
    assert!(status.success());
    let tree = git(&rig.source, &["write-tree"], None);
    let pin = git(
        &rig.source,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            &tree,
            "-m",
            "fixture",
        ],
        None,
    );
    let mut request = rig.request();
    request["members"][0]["revision"] = json!(pin);
    assert_partial_source(&rig, &request);
}

/// A module that a `depends_on` brings in from the module path is held to the
/// same rules as one named with `--module`.
fn run_with_installed_provider(rig: &Rig, installed: &Path) -> Output {
    write(rig.temp.path(), "request.json", &rig.request().to_string());
    let mut command = common::quire();
    command
        .env("IX_HOME", rig.temp.path().join("ix-home"))
        .env("IX_FILAMENT_MODULES_PATH", installed)
        .env_remove("IX_SCHEMA_PATH")
        .args(["relations", "--json", "--path-query"])
        .arg(rig.temp.path().join("request.json"))
        .arg("--module")
        .arg(&rig.module)
        .args(["--repo", &mapping("test/source", &rig.source)])
        .args(["--repo", &mapping("test/destination", &rig.destination)]);
    command.output().unwrap()
}

#[cfg(unix)]
#[test]
#[trace("FR-050-AC-4", "FR-005-AC-4")]
fn a_declared_provider_module_is_checked_like_a_named_one() {
    use std::os::unix::fs::PermissionsExt;

    let rig = Rig::new();
    write(
        &rig.module,
        "manifest.yaml",
        &format!("{MANIFEST}\ndepends_on:\n- name: paths-provider\n  version_range: ^1.0.0\n"),
    );
    let installed = rig.temp.path().join("installed");
    let provider = installed.join("provider");
    write(
        &provider,
        "manifest.yaml",
        "name: paths-provider\nmanifest_version: 1.0.0\nversion: 1.0.0\n\
         artifact_types:\n- name: Extra\n  frontmatter_schema_ref: extra.json\n\
         semantic:\n  package: test/provider\n  contract_version: 1.0.0\n  exports: []\n  \
         targets: [json-schema, markdown]\n  mappings: []\n",
    );
    write(&provider, "extra.json", r#"{"type":"object"}"#);
    report(&run_with_installed_provider(&rig, &installed), 0);

    let schema = provider.join("extra.json");
    fs::set_permissions(&schema, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = run_with_installed_provider(&rig, &installed);
    fs::set_permissions(&schema, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(failure(&refused, 2).contains("extra.json"));

    write(rig.temp.path(), "outside/example.json", "{}");
    std::os::unix::fs::symlink(rig.temp.path().join("outside"), provider.join("external")).unwrap();
    let error = failure(&run_with_installed_provider(&rig, &installed), 2);
    assert!(
        error.contains("PathTraversal") && error.contains("external"),
        "{error}"
    );
}
