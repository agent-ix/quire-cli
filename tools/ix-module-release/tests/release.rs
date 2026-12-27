//! The module artifacts of a release.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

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
    let index = package(module, version, out, &pairs, &[]).expect("package");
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

#[trace("FR-054-AC-8")]
#[test]
fn a_package_holds_the_programs_beside_its_binary() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut pairs = Vec::new();
    for platform in ["linux/x86_64", "macos/aarch64"] {
        let built = dir.path().join(platform);
        fs::create_dir_all(&built).expect("build directory");
        fs::write(built.join("quire"), platform).expect("binary");
        fs::write(built.join("launcher"), format!("launcher {platform}")).expect("launcher");
        pairs.push(format!("{platform}={}", built.join("quire").display()));
    }
    let out = dir.path().join("out");
    let packaged = |beside: &str| {
        package(
            Path::new(MODULE),
            "1.2.3",
            &out,
            &pairs,
            &[beside.to_owned()],
        )
    };

    packaged("launcher").expect("package");
    for (file, platform) in [
        ("quire-1.2.3-linux-x86_64.tar", "linux/x86_64"),
        ("quire-1.2.3-macos-aarch64.tar", "macos/aarch64"),
    ] {
        let members = members(&out.join(file));
        let (mode, content) = &members["bin/launcher"];
        assert_eq!(content, &format!("launcher {platform}"));
        assert_eq!(mode & 0o111, 0o111, "{file} keeps the launcher executable");
        assert_eq!(members["bin/quire"].1, platform);
    }

    for (beside, cause) in [
        ("absent", "absent"),
        ("quire", "is the entrypoint"),
        ("../quire", "is not a file name"),
        ("..", "is not a file name"),
    ] {
        let error = packaged(beside).expect_err(beside);
        assert!(format!("{error:#}").contains(cause), "{beside}: {error:#}");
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

#[trace("FR-054-AC-9")]
#[test]
fn only_the_flow_module_packages_the_reserved_flow_command() {
    let source = fs::read_to_string(Path::new(MODULE).join("ix-module.toml")).expect("manifest");
    let dir = tempfile::tempdir().expect("tempdir");
    let binary = dir.path().join("binary");
    fs::write(&binary, "binary").expect("binary");
    let pairs = [format!("linux/x86_64={}", binary.display())];
    let packaged = |name: &str, root: &str| {
        let module = dir.path().join(format!("{name}-{root}"));
        fs::create_dir(&module).expect("module directory");
        let manifest = source
            .replace("agent-ix/quire", &format!("agent-ix/{name}"))
            .replace("root = \"quire\"", &format!("root = \"{root}\""));
        fs::write(module.join("ix-module.toml"), manifest).expect("manifest");
        for file in ["ix-module-test.toml", "dependencies.json"] {
            fs::copy(Path::new(MODULE).join(file), module.join(file)).expect("copy");
        }
        package(&module, "1.2.3", &module.join("out"), &pairs, &[])
    };

    packaged("flow", "flow").expect("the flow module");
    for (name, root) in [("quire", "flow"), ("flow", "login")] {
        let error = packaged(name, root).expect_err(root);
        let refusal = format!("command path {root} is reserved by the host");
        assert!(format!("{error:#}").contains(&refusal), "{error:#}");
    }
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

/// An `agent-plugins` checkout that holds the source list.
fn catalog(root: &Path, source_list: &str) -> PathBuf {
    let checkout = root.join("agent-plugins");
    fs::create_dir_all(&checkout).expect("checkout");
    let path = checkout.join("catalog.json");
    fs::write(&path, source_list).expect("source list");
    path
}

/// Package a release into `out` and return its index file.
fn release_index(out: &Path, version: &str) -> PathBuf {
    release(Path::new(MODULE), version, out);
    out.join(INDEX_FILENAME)
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).expect("source list")).expect("JSON")
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_records_the_release_and_keeps_the_rest_of_the_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release_index(&dir.path().join("out"), "1.2.3");
    let source_list = catalog(dir.path(), SOURCE_LIST);

    propose(&source_list, &index).expect("proposal");

    let mut list = json(&source_list);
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

/// The file names of the checkout that holds the source list.
fn checkout_files(source_list: &Path) -> Vec<String> {
    fs::read_dir(source_list.parent().expect("checkout"))
        .expect("checkout")
        .map(|file| file.expect("file").file_name().into_string().expect("name"))
        .collect()
}

#[trace("FR-054-AC-7")]
#[test]
fn a_proposal_names_the_release_assets_and_copies_none() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release_index(&dir.path().join("out"), "1.2.3");
    let source_list = catalog(dir.path(), SOURCE_LIST);

    propose(&source_list, &index).expect("proposal");

    let list = json(&source_list);
    let artifacts = &list["plugins"][0]["ix"]["published"]["release"]["artifacts"];
    let released = CatalogIndex::read_file(&index).expect("index");
    let released = &released.entries()[0].release().expect("release").artifacts;
    for (number, platform) in ["linux-x86_64", "macos-aarch64"].iter().enumerate() {
        assert_eq!(
            artifacts[number]["location"],
            format!("quire-1.2.3-{platform}.tar")
        );
        assert_eq!(
            artifacts[number]["digest"],
            released[number].digest.as_str(),
            "the release digest is kept"
        );
    }
    assert_eq!(checkout_files(&source_list), ["catalog.json"]);

    let recorded = fs::read(&source_list).expect("source list");
    propose(&source_list, &index).expect("the same release again");
    assert_eq!(fs::read(&source_list).expect("source list"), recorded);
}

#[trace("FR-054-AC-7")]
#[test]
fn a_proposal_writes_nothing_when_a_package_is_missing_or_changed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("out");
    let index = release_index(&out, "1.2.3");
    let source_list = catalog(dir.path(), SOURCE_LIST);
    // The second platform fails, after the first one has passed.
    let package = out.join("quire-1.2.3-macos-aarch64.tar");
    let refused = |cause: &str| {
        let error = propose(&source_list, &index).expect_err(cause);
        assert!(error.to_string().contains(cause), "{error}");
        assert_eq!(
            fs::read_to_string(&source_list).expect("source list"),
            SOURCE_LIST
        );
    };

    let released = fs::read(&package).expect("package");
    fs::write(&package, "other bytes").expect("change");
    refused("the release has");
    fs::remove_file(&package).expect("remove");
    refused("reading");

    fs::create_dir(out.join("files")).expect("directory");
    fs::write(out.join("files/quire-1.2.3-macos-aarch64.tar"), released).expect("package");
    let nested = fs::read_to_string(&index).expect("index").replace(
        "\"quire-1.2.3-macos-aarch64.tar\"",
        "\"files/quire-1.2.3-macos-aarch64.tar\"",
    );
    fs::write(&index, nested).expect("index");
    refused("is not the name of a release asset");
}

#[trace("FR-054-AC-7")]
#[test]
fn a_proposal_never_changes_the_bytes_of_a_published_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release_index(&dir.path().join("out"), "1.2.3");
    let source_list = catalog(dir.path(), SOURCE_LIST);
    propose(&source_list, &index).expect("first proposal");
    let recorded = fs::read_to_string(&source_list).expect("source list");

    let binary = dir.path().join("rebuilt");
    fs::write(&binary, "other bytes").expect("binary");
    let rebuilt = package(
        Path::new(MODULE),
        "1.2.3",
        &dir.path().join("again"),
        &[format!("macos/aarch64={}", binary.display())],
        &[],
    )
    .expect("package");
    let error = propose(&source_list, &rebuilt).expect_err("other bytes");

    assert!(error.to_string().contains("already published"), "{error}");
    assert_eq!(
        fs::read_to_string(&source_list).expect("source list"),
        recorded
    );
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_replaces_an_earlier_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let earlier = release_index(&dir.path().join("earlier"), "1.2.3");
    let later = release_index(&dir.path().join("later"), "1.3.0");
    let source_list = catalog(dir.path(), SOURCE_LIST);
    propose(&source_list, &earlier).expect("first proposal");

    propose(&source_list, &later).expect("second proposal");

    let replaced = fs::read_to_string(&source_list).expect("source list");
    let only = catalog(&dir.path().join("fresh"), SOURCE_LIST);
    propose(&only, &later).expect("only proposal");
    assert_eq!(
        replaced,
        fs::read_to_string(only).expect("source list"),
        "nothing of the earlier release stays in the list"
    );
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_needs_the_module_listed_exactly_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = release_index(&dir.path().join("out"), "1.2.3");
    let unlisted = SOURCE_LIST.replace("\"quire\"", "\"other\"");
    let twice = SOURCE_LIST.replace(r#""module": "starter""#, r#""module": "quire""#);
    for (list, count) in [(unlisted, 0), (twice, 2)] {
        let source_list = catalog(dir.path(), &list);
        let error = propose(&source_list, &index).expect_err("not listed once");
        let expected = format!("`quire` {count} times");
        assert!(error.to_string().contains(&expected), "{error}");
        assert_eq!(fs::read_to_string(&source_list).expect("source list"), list);
    }
}
