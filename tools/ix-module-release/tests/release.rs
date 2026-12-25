//! The module artifacts of a release.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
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

/// Package one binary for each of two platforms and return the index. The content
/// of each binary is the name of its platform.
fn release(module: &Path, version: &str, out: &Path) -> CatalogIndex {
    let pairs = ["linux/x86_64", "macos/aarch64"].map(|platform| {
        let binary = out.with_file_name(platform.replace('/', "-"));
        fs::write(&binary, platform).expect("write binary");
        format!("{platform}={}", binary.display())
    });
    let index = package(module, version, out, &pairs).expect("package");
    assert_eq!(index, out.join(INDEX_FILENAME));
    CatalogIndex::read_file(&index).expect("index")
}

/// The mode and content of every file in a package.
fn members(package: &Path) -> BTreeMap<String, (u32, String)> {
    let mut archive = tar::Archive::new(File::open(package).expect("package"));
    archive
        .entries()
        .expect("members")
        .map(|member| member.expect("member"))
        .filter(|member| member.header().entry_type().is_file())
        .map(|mut member| {
            let path = member.path().expect("path").display().to_string();
            let mode = member.header().mode().expect("mode");
            let mut content = String::new();
            member.read_to_string(&mut content).expect("content");
            (path, (mode, content))
        })
        .collect()
}

#[trace("FR-054-AC-2")]
#[test]
fn the_index_lists_every_platform_of_the_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("out");
    let index = release(Path::new(MODULE), "1.2.3", &out);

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
}

#[trace("FR-054-AC-2")]
#[test]
fn each_package_holds_the_binary_of_its_platform() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("out");
    release(Path::new(MODULE), "1.2.3", &out);
    let cases = fs::read_to_string(Path::new(MODULE).join("ix-module-test.toml")).expect("cases");

    for (package, platform) in [
        ("quire-1.2.3-linux-x86_64.tar", "linux/x86_64"),
        ("quire-1.2.3-macos-aarch64.tar", "macos/aarch64"),
    ] {
        let members = members(&out.join(package));
        let names: Vec<_> = members.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["bin/quire", "ix-module-test.toml", "ix-module.toml"]
        );
        let (mode, binary) = &members["bin/quire"];
        assert_eq!(
            binary, platform,
            "{package} holds the binary of its platform"
        );
        assert_eq!(mode & 0o111, 0o111, "{package} keeps the binary executable");
        let manifest = ModuleManifest::parse(&members["ix-module.toml"].1).expect("manifest");
        assert_eq!(manifest.version.to_string(), "1.2.3");
        assert_eq!(members["ix-module-test.toml"].1, cases);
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

    let index = release(&module, "1.2.3", &dir.path().join("out"));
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
    let index = release(Path::new(MODULE), "1.2.3", &dir.path().join("out"));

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
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_replaces_an_earlier_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let earlier = release(Path::new(MODULE), "1.2.3", &dir.path().join("earlier"));
    let later = release(Path::new(MODULE), "1.3.0", &dir.path().join("later"));
    let listed = propose(SOURCE_LIST, &earlier).expect("first proposal");

    let proposed = propose(&listed, &later).expect("second proposal");

    let list: serde_json::Value = serde_json::from_str(&proposed).expect("JSON");
    assert_eq!(list["plugins"][0]["ix"]["published"]["version"], "1.3.0");
    assert_eq!(
        proposed,
        propose(SOURCE_LIST, &later).expect("only proposal"),
        "nothing of the earlier release stays"
    );
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_needs_the_module_listed_exactly_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release(Path::new(MODULE), "1.2.3", &dir.path().join("out"));
    let unlisted = SOURCE_LIST.replace("\"quire\"", "\"other\"");
    let twice = SOURCE_LIST.replace(r#""module": "starter""#, r#""module": "quire""#);
    for (list, count) in [(unlisted, 0), (twice, 2)] {
        let error = propose(&list, &index).expect_err("not listed once");
        let expected = format!("`quire` {count} times");
        assert!(error.to_string().contains(&expected), "{error}");
    }
}
