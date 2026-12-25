//! Explicit relation modules load declared module dependencies and semantic imports.
mod common;

use ix_trace_rs::trace;
use serde_json::Value;
use std::fs;
use tempfile::TempDir;

fn provider_manifest(
    name: &str,
    version: &str,
    package: &str,
    edge: &str,
    imports: &str,
) -> String {
    format!(
        "name: {name}\nversion: {version}\nartifact_types: []\nsemantic:\n  contract_version: 1.0.0\n  package: {package}\n  exports: []\n  imports: {{{imports}}}\n  targets: [json-schema, markdown]\n  mappings: []\n  compatibility_posture: additive\n  legacy_forms: warning\nedge_types:\n  {edge}: {{description: '{edge} edge', category: traceability}}\n"
    )
}

fn write_module(root: &std::path::Path, name: &str, manifest: &str) {
    let module = root.join(name);
    fs::create_dir_all(&module).expect("module directory");
    fs::write(module.join("manifest.yaml"), manifest).expect("module manifest");
}

fn run_with_installed(
    home: &std::path::Path,
    installed: &std::path::Path,
    args: &[&std::ffi::OsStr],
) -> std::process::Output {
    common::quire()
        .args(args)
        .env("IX_HOME", home.join("ix-home"))
        .env("IX_FILAMENT_MODULES_PATH", installed)
        .env_remove("IX_SCHEMA_PATH")
        .output()
        .expect("run quire")
}

#[trace("FR-030-AC-27", "FR-030-AC-30")]
#[test]
fn explicit_security_module_loads_mixed_transitive_dependency_providers() {
    let temp = TempDir::new().expect("temporary directory");
    let modules = temp.path().join("modules");
    let installed = temp.path().join("installed");
    let scope = temp.path().join("repo");
    fs::create_dir_all(&installed).expect("installed module root");
    fs::create_dir_all(scope.join("spec")).expect("document root");

    let security = modules.join("security");
    fs::create_dir_all(&security).expect("security module root");
    fs::write(
        security.join("manifest.yaml"),
        r#"name: spec-objects-security
version: 0.2.0
artifact_types:
  - name: SecurityItem
semantic:
  contract_version: 1.0.0
  package: agent-ix/spec-objects-security
  exports: []
  imports:
    agent-ix/spec-artifacts-process: 0.3.0
  targets: [json-schema, markdown]
  mappings: []
  compatibility_posture: additive
  legacy_forms: warning
traceability:
  required_relations:
    - name: uses-process-edge
      from: SecurityItem
      edges: [process_edge]
      to: [SecurityItem]
      direction: outgoing
      check: process-edge
    - name: uses-architecture-edge
      from: SecurityItem
      edges: [architecture_edge]
      to: [SecurityItem]
      direction: outgoing
      check: architecture-edge
    - name: uses-iso-edge
      from: SecurityItem
      edges: [iso_edge]
      to: [SecurityItem]
      direction: outgoing
      check: iso-edge
    - name: uses-transitive-edge
      from: SecurityItem
      edges: [transitive_edge]
      to: [SecurityItem]
      direction: outgoing
      check: transitive-edge
    - name: uses-semantic-import-edge
      from: SecurityItem
      edges: [semantic_import_edge]
      to: [SecurityItem]
      direction: outgoing
      check: semantic-import-edge
"#,
    )
    .expect("security manifest");
    fs::write(
        security.join("manifest.yaml"),
        format!(
            "{}\ndepends_on:\n  - name: spec-artifacts-process\n    version_range: ^0.3.0\n  - name: spec-objects-architecture\n    version_range: ^0.5.0\n  - name: spec-artifacts-iso\n    version_range: ^0.3.0\n",
            fs::read_to_string(security.join("manifest.yaml")).expect("security manifest")
        ),
    )
    .expect("security dependencies");

    let process_manifest = format!(
        "{}\ndepends_on:\n  - name: process-common\n    version_range: ^1.0.0\n",
        provider_manifest(
            "spec-artifacts-process",
            "0.3.0",
            "agent-ix/spec-artifacts-process",
            "process_edge",
            "",
        )
    );
    write_module(&installed, "process", &process_manifest);
    write_module(
        &installed,
        "architecture",
        &provider_manifest(
            "spec-objects-architecture",
            "0.5.0",
            "agent-ix/spec-objects-architecture",
            "architecture_edge",
            "",
        ),
    );
    write_module(
        &installed,
        "iso",
        &provider_manifest(
            "spec-artifacts-iso",
            "0.3.0",
            "agent-ix/spec-artifacts-iso",
            "iso_edge",
            "",
        ),
    );
    write_module(
        &installed,
        "semantic-import",
        &provider_manifest(
            "semantic-import-provider",
            "1.0.0",
            "example/import-provider",
            "semantic_import_edge",
            "",
        ),
    );

    let mut wrong_version = provider_manifest(
        "spec-artifacts-process",
        "0.4.0",
        "agent-ix/spec-artifacts-process",
        "wrong_process_edge",
        "",
    );
    wrong_version.push_str(
        "traceability:\n  required_relations:\n  - name: wrong-version-provider-relation\n    from: SecurityItem\n    edges: [wrong_process_edge]\n    to: [SecurityItem]\n    direction: outgoing\n    check: wrong-version-provider\n",
    );
    write_module(&installed, "00-process-wrong-version", &wrong_version);
    write_module(
        &installed,
        "process-common",
        &provider_manifest(
            "process-common",
            "1.0.0",
            "agent-ix/process-common",
            "transitive_edge",
            "example/import-provider: 1.0.0",
        ),
    );
    let mut unrelated = provider_manifest(
        "unrelated-module",
        "1.0.0",
        "agent-ix/unrelated-module",
        "unrelated_edge",
        "",
    );
    unrelated.push_str(
        "traceability:\n  required_relations:\n  - name: unrelated-provider-relation\n    from: SecurityItem\n    edges: [unrelated_edge]\n    to: [SecurityItem]\n    direction: outgoing\n    check: unrelated-provider\n",
    );
    write_module(&installed, "zzz-unrelated", &unrelated);

    let mut command = common::quire();
    let output = command
        .args([
            "relations",
            "--scope",
            scope.to_str().expect("scope path"),
            "--module",
            security.to_str().expect("security path"),
            "--json",
        ])
        .env("IX_HOME", temp.path().join("ix-home"))
        .env("IX_FILAMENT_MODULES_PATH", &installed)
        .env_remove("IX_SCHEMA_PATH")
        .output()
        .expect("run quire relations");
    assert!(
        output.status.success(),
        "status: {:?}\nstderr: {}\nstdout: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON relation report");
    let names: Vec<&str> = report["relations"]
        .as_array()
        .expect("relation sections")
        .iter()
        .map(|section| section["name"].as_str().expect("relation name"))
        .collect();
    assert_eq!(
        names,
        [
            "uses-process-edge",
            "uses-architecture-edge",
            "uses-iso-edge",
            "uses-transitive-edge",
            "uses-semantic-import-edge"
        ]
    );
    assert!(!names.contains(&"unrelated-provider-relation"));
    assert!(!names.contains(&"wrong-version-provider-relation"));
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("semantic.import-unresolved"),
        "all declared module dependency providers loaded: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[trace("FR-030-AC-30")]
#[test]
fn explicit_relation_module_names_a_missing_declared_dependency() {
    let temp = TempDir::new().expect("temporary directory");
    let modules = temp.path().join("modules");
    let installed = temp.path().join("installed");
    let scope = temp.path().join("repo");
    fs::create_dir_all(&installed).expect("installed module root");
    fs::create_dir_all(scope.join("spec")).expect("document root");
    let parent = modules.join("parent");
    fs::create_dir_all(&parent).expect("parent module root");
    fs::write(
        parent.join("manifest.yaml"),
        "name: parent-module\nversion: 1.0.0\ndepends_on:\n  - name: absent-provider\n    version_range: ^2.1.0\nsemantic:\n  package: example/parent\n  imports: {}\n",
    )
    .expect("parent manifest");
    write_module(
        &installed,
        "absent-provider-wrong-version",
        &provider_manifest(
            "absent-provider",
            "3.0.0",
            "example/absent-provider",
            "irrelevant_edge",
            "",
        ),
    );

    let mut command = common::quire();
    let output = command
        .args([
            "relations",
            "--scope",
            scope.to_str().expect("scope path"),
            "--module",
            parent.to_str().expect("parent path"),
            "--json",
        ])
        .env("IX_HOME", temp.path().join("ix-home"))
        .env("IX_FILAMENT_MODULES_PATH", &installed)
        .env_remove("IX_SCHEMA_PATH")
        .output()
        .expect("run quire relations");
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("parent-module"), "{stderr}");
    assert!(stderr.contains("absent-provider"), "{stderr}");
    assert!(stderr.contains("^2.1.0"), "{stderr}");
    assert!(stderr.contains("--module <path>"), "{stderr}");
}

#[trace("FR-004-AC-32")]
#[test]
fn validate_refuses_an_unmet_module_dependency() {
    let temp = TempDir::new().expect("temporary directory");
    let document = temp.path().join("repo").join("note.md");
    fs::create_dir_all(temp.path().join("repo")).expect("document root");
    fs::write(&document, "---\nid: NOTE-1\ntype: Note\n---\n# Note\n").expect("document");
    let dependent = "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\ndepends_on:\n  - name: provider\n    version_range: ^2.1.0\n";
    let independent = "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\n";

    // (case, the dependent manifest, the installed provider version, exit code)
    let cases = [
        ("satisfied", dependent, Some("2.1.3"), 0),
        ("missing", dependent, None, 3),
        ("wrong-version", dependent, Some("3.0.0"), 3),
        ("no-depends-on", independent, None, 0),
    ];
    for (case, manifest, provider, expected) in cases {
        let installed = temp.path().join(case);
        write_module(&installed, "dependent", manifest);
        if let Some(version) = provider {
            write_module(
                &installed,
                "provider",
                &format!("name: provider\nversion: {version}\nartifact_types: []\n"),
            );
        }
        let module = installed.join("dependent");
        // Named by `--module`, as the scope itself, and discovered among the
        // installed modules.
        for (mode, flag, value) in [
            ("explicit", "--module", Some(&module)),
            ("module scope", "--scope", Some(&module)),
            ("installed", "--module", None),
        ] {
            let mut command = common::quire();
            command
                .arg("validate")
                .arg(&document)
                .env("IX_HOME", temp.path().join("ix-home"))
                .env("IX_FILAMENT_MODULES_PATH", &installed)
                .env_remove("IX_SCHEMA_PATH");
            if let Some(value) = value {
                command.arg(flag).arg(value);
            }
            let output = command.output().expect("run quire validate");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                output.status.code(),
                Some(expected),
                "{case}, {mode}: {stderr}"
            );
            if expected == 3 {
                assert!(output.stdout.is_empty(), "{case}, {mode}");
                assert!(
                    stderr.contains("dependent depends on provider (^2.1.0)"),
                    "{case}, {mode}: {stderr}"
                );
                assert!(stderr.contains("--module <path>"), "{case}, {mode}");
            }
        }
    }
}

#[trace("FR-004-AC-32", "FR-030-AC-30")]
#[test]
fn only_the_first_module_of_a_name_is_judged() {
    let temp = TempDir::new().expect("temporary directory");
    let repo = temp.path().join("repo");
    fs::create_dir_all(repo.join("spec")).expect("document root");
    let document = repo.join("note.md");
    fs::write(&document, "---\nid: NOTE-1\ntype: Note\n---\n# Note\n").expect("document");
    let dependent = "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\ndepends_on:\n  - name: provider\n    version_range: ^2.1.0\nedge_types:\n  covers: {description: covers, category: traceability}\ntraceability:\n  required_relations:\n    - name: note-covers\n      from: Note\n      edges: [covers]\n      to: [Note]\n      direction: outgoing\n      check: note-covers\n";
    let provider = |version: &str| format!("name: provider\nversion: {version}\n");
    let stale = "name: dependent\nversion: 0.9.0\ndepends_on:\n  - name: absent\n    version_range: ^1.0.0\n";

    // Directory names give the search order inside the one installed root.
    let shadowed_new = temp.path().join("shadowed-new");
    write_module(&shadowed_new, "a-provider", &provider("2.0.0"));
    write_module(&shadowed_new, "b-provider", &provider("2.1.3"));
    let shadowed_old = temp.path().join("shadowed-old");
    write_module(&shadowed_old, "a-provider", &provider("2.1.3"));
    write_module(&shadowed_old, "b-provider", &provider("2.0.0"));
    write_module(&shadowed_old, "z-stale-dependent", stale);

    for (installed, expected) in [(&shadowed_new, 3), (&shadowed_old, 0)] {
        write_module(installed, "dependent", dependent);
        let module = installed.join("dependent");
        for args in [
            vec!["validate".as_ref(), document.as_os_str()],
            vec![
                "validate".as_ref(),
                document.as_os_str(),
                "--module".as_ref(),
                module.as_os_str(),
            ],
            vec![
                "relations".as_ref(),
                "--scope".as_ref(),
                repo.as_os_str(),
                "--module".as_ref(),
                module.as_os_str(),
            ],
        ] {
            let output = run_with_installed(temp.path(), installed, &args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(expected), "{args:?}: {stderr}");
            if expected == 3 {
                assert!(stderr.contains("the copy in use is '2.0.0'"), "{stderr}");
            }
        }
    }

    // An explicit out-of-range copy is the one in use, whatever is installed.
    let explicit = temp.path().join("explicit");
    write_module(&explicit, "old-provider", &provider("2.0.0"));
    let output = run_with_installed(
        temp.path(),
        &shadowed_old,
        &[
            "validate".as_ref(),
            document.as_os_str(),
            "--module".as_ref(),
            shadowed_old.join("dependent").as_os_str(),
            "--module".as_ref(),
            explicit.join("old-provider").as_os_str(),
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("the copy in use is '2.0.0'"), "{stderr}");
}

#[trace("FR-004-AC-32")]
#[test]
fn a_provider_that_meets_a_dependency_adds_no_types_to_validate() {
    let temp = TempDir::new().expect("temporary directory");
    let document = temp.path().join("extra.md");
    fs::write(&document, "---\nid: EXTRA-1\ntype: Extra\n---\n# Extra\n").expect("document");
    let installed = temp.path().join("installed");
    write_module(
        &installed,
        "provider",
        "name: provider\nversion: 2.1.0\nartifact_types:\n  - name: Extra\n",
    );
    let modules = temp.path().join("modules");
    write_module(
        &modules,
        "dependent",
        "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\ndepends_on:\n  - name: provider\n    version_range: ^2.1.0\n",
    );
    let module = modules.join("dependent");

    for flag in ["--module", "--scope"] {
        let output = run_with_installed(
            temp.path(),
            &installed,
            &[
                "validate".as_ref(),
                document.as_os_str(),
                flag.as_ref(),
                module.as_os_str(),
            ],
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{flag}: {stderr}");
        assert!(stderr.contains("unknown type 'Extra'"), "{stderr}");
    }
}

#[trace("FR-004-AC-26", "FR-004-AC-32")]
#[test]
fn validate_reports_why_a_dependency_module_did_not_load() {
    let temp = TempDir::new().expect("temporary directory");
    let document = temp.path().join("note.md");
    fs::write(&document, "---\nid: NOTE-1\ntype: Note\n---\n# Note\n").expect("document");
    let modules = temp.path().join("modules");
    write_module(
        &modules,
        "dependent",
        "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\ndepends_on:\n  - name: provider\n    version_range: ^2.1.0\n",
    );
    write_module(&modules, "provider", "name: [\n");
    let provider_manifest = modules.join("provider").join("manifest.yaml");

    let output = run_with_installed(
        temp.path(),
        &temp.path().join("none-installed"),
        &[
            "validate".as_ref(),
            document.as_os_str(),
            "--module".as_ref(),
            modules.join("dependent").as_os_str(),
            "--module".as_ref(),
            modules.join("provider").as_os_str(),
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("module load failed"), "{stderr}");
    assert!(
        stderr.contains(&provider_manifest.display().to_string()),
        "{stderr}"
    );
}

#[trace("FR-004-AC-32")]
#[test]
fn validate_refuses_a_malformed_depends_on_entry() {
    let temp = TempDir::new().expect("temporary directory");
    let document = temp.path().join("note.md");
    fs::write(&document, "---\nid: NOTE-1\ntype: Note\n---\n# Note\n").expect("document");
    let installed = temp.path().join("installed");
    write_module(
        &installed,
        "provider",
        "name: provider\nversion: 2.1.0\nartifact_types: []\n",
    );
    let modules = temp.path().join("modules");
    // The first entry is met; the second has no version_range.
    write_module(
        &modules,
        "dependent",
        "name: dependent\nversion: 1.0.0\nartifact_types:\n  - name: Note\ndepends_on:\n  - name: provider\n    version_range: ^2.1.0\n  - name: other\n",
    );

    let output = run_with_installed(
        temp.path(),
        &installed,
        &[
            "validate".as_ref(),
            document.as_os_str(),
            "--module".as_ref(),
            modules.join("dependent").as_os_str(),
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(output.stdout.is_empty(), "{stderr}");
    assert!(
        stderr.contains("dependent has a depends_on that is not a list"),
        "{stderr}"
    );
}
