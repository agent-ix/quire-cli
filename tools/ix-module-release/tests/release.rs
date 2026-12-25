//! The module artifacts of a release.

use std::fs;
use std::path::Path;

use ix_marketplace::{CatalogIndex, INDEX_FILENAME};
use ix_module::manifest::{DispatchMode, ModuleManifest};
use ix_module_release::{package, propose};
use ix_trace_rs::trace;

const MODULE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../module");

#[trace("FR-054-AC-1")]
#[test]
fn the_manifest_claims_quire_and_passes_everything_through() {
    let source = fs::read_to_string(Path::new(MODULE).join("ix-module.toml")).expect("manifest");
    let manifest = ModuleManifest::parse(&source).expect("module manifest");
    let [command] = manifest.commands.as_slice() else {
        panic!("one command");
    };
    let [route] = command.routes.as_slice() else {
        panic!("one route");
    };
    assert_eq!(command.root, "quire");
    assert!(route.path.is_empty());
    assert_eq!(route.executable.entrypoint, "bin/quire");
    assert_eq!(route.executable.mode, DispatchMode::Passthrough);
}

/// Package `binary` for two platforms and return the index.
fn release(module: &Path, out: &Path) -> CatalogIndex {
    let binary = out.with_file_name("binary");
    fs::write(&binary, b"binary").expect("write binary");
    let pairs = ["linux/x86_64", "macos/aarch64"]
        .map(|platform| format!("{platform}={}", binary.display()));
    let index = package(module, "1.2.3", out, &pairs).expect("package");
    assert_eq!(index, out.join(INDEX_FILENAME));
    CatalogIndex::read_file(&index).expect("index")
}

#[trace("FR-054-AC-2")]
#[test]
fn the_index_lists_every_platform_of_the_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("out");
    let index = release(Path::new(MODULE), &out);

    let [entry] = index.entries() else {
        panic!("one entry");
    };
    assert_eq!(entry.name().as_str(), "quire");
    assert_eq!(entry.version().to_string(), "1.2.3");
    let release = entry.release().expect("release");
    assert!(release.dependencies.is_empty(), "quire needs no module");
    let listed: Vec<_> = release
        .artifacts
        .iter()
        .map(|artifact| {
            let location = artifact.location.as_ref().expect("location").as_str();
            assert!(out.join(location).is_file(), "{location} is written");
            (artifact.platform.as_str(), location)
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("linux/x86_64", "quire-1.2.3-linux-x86_64.tar"),
            ("macos/aarch64", "quire-1.2.3-macos-aarch64.tar"),
        ]
    );
    let package = fs::read(out.join("quire-1.2.3-linux-x86_64.tar")).expect("package");
    let text = String::from_utf8_lossy(&package);
    for expected in ["bin/quire", "ix-module-test.toml", "version = \"1.2.3\""] {
        assert!(text.contains(expected), "the package holds {expected}");
    }
}

#[trace("FR-054-AC-2")]
#[test]
fn the_index_carries_the_requirements_of_the_module() {
    let dir = tempfile::tempdir().expect("tempdir");
    let module = dir.path().join("module");
    fs::create_dir(&module).expect("module directory");
    for file in ["ix-module.toml", "ix-module-test.toml"] {
        fs::copy(Path::new(MODULE).join(file), module.join(file)).expect("copy");
    }
    fs::write(
        module.join("dependencies.json"),
        r#"[{"module": "agent-ix/flow", "version": ">=0.1.0"}]"#,
    )
    .expect("requirements");

    let index = release(&module, &dir.path().join("out"));
    let release = index.entries()[0].release().expect("release");
    let [requirement] = release.dependencies.as_slice() else {
        panic!("one requirement");
    };
    assert_eq!(requirement.module.to_string(), "agent-ix/flow");
    assert_eq!(requirement.version.to_string(), ">=0.1.0");
    assert_eq!(release.artifacts.len(), 2, "the packages stay listed");
}

const SOURCE_LIST: &str = r#"{
  "name": "agent-ix",
  "plugins": [
    {
      "name": "quire-cli",
      "ix": {
        "module": "quire"
      },
      "group": "Markdown"
    },
    {
      "name": "dev-team"
    }
  ],
  "modules": [
    {
      "name": "starter",
      "ix": {
        "module": "starter"
      }
    }
  ]
}
"#;

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_records_the_release_and_keeps_the_rest_of_the_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release(Path::new(MODULE), &dir.path().join("out"));

    let proposed = propose(SOURCE_LIST, &index).expect("proposal");

    let mut list: serde_json::Value = serde_json::from_str(&proposed).expect("JSON");
    let ix = list["plugins"][0]["ix"].as_object_mut().expect("ix");
    let published = ix.shift_remove("published").expect("published");
    assert_eq!(published["version"], "1.2.3");
    assert_eq!(
        published["release"]["artifacts"][1]["platform"],
        "macos/aarch64"
    );
    let rest = format!("{}\n", serde_json::to_string_pretty(&list).expect("JSON"));
    assert_eq!(rest, SOURCE_LIST, "nothing else changes");
    assert_eq!(
        propose(&proposed, &index).expect("second proposal"),
        proposed,
        "a proposal replaces the one before it"
    );
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_for_a_module_the_list_does_not_name_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release(Path::new(MODULE), &dir.path().join("out"));
    let list = SOURCE_LIST.replace("\"quire\"", "\"other\"");
    let error = propose(&list, &index).expect_err("unlisted module");
    assert!(error.to_string().contains("`quire` 0 times"), "{error}");
}
