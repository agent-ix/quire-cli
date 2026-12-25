//! The module artifacts of a release.

use std::fs;
use std::path::Path;

use ix_cli_kit::module_archive::ModuleManifest;
use ix_trace_rs::trace;
use quire_dist::{module_archive, module_entry, module_proposal};

const MANIFEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../module/ix-module.toml");
const DEPENDENCIES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../module/dependencies.json"
);

#[trace("FR-054-AC-1")]
#[test]
fn the_manifest_claims_quire_and_passes_everything_through() {
    let source = fs::read_to_string(MANIFEST).expect("manifest");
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
    assert!(source.contains("mode = \"passthrough\""));
}

#[trace("FR-054-AC-2")]
#[test]
fn the_archive_and_entry_carry_the_release() {
    let dir = tempfile::tempdir().expect("tempdir");
    let binary = dir.path().join("quire");
    fs::write(&binary, b"binary").expect("write binary");
    let out = dir.path().join("quire-module.tar");

    let digest = module_archive(Path::new(MANIFEST), "1.2.3", &binary, &out).expect("archive");
    let archive = fs::read(&out).expect("read archive");
    let text = String::from_utf8_lossy(&archive);
    assert!(text.contains("1.2.3"), "release version in the manifest");
    assert!(text.contains("bin/quire"));
    assert!(text.contains("[[cases]]"), "the cases of `ix module test`");

    let entry = module_entry(
        Path::new(MANIFEST),
        "1.2.3",
        Path::new(DEPENDENCIES),
        &[format!("linux/x86_64={}", out.display())],
    )
    .expect("entry");
    assert!(entry.contains(&digest));
    assert!(entry.contains("\"name\": \"quire\""));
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
    let entry = |version: &str| {
        format!(
            r#"{{"name": "quire", "version": "{version}", "contributions": ["command"], "release": {{"artifacts": []}}}}"#
        )
    };
    let published = |version: &str| {
        SOURCE_LIST.replace(
            "\"module\": \"quire\"\n",
            &format!(
                "\"module\": \"quire\",\n        \"published\": {{\n          \"version\": \"{version}\",\n          \
                 \"release\": {{\n            \"artifacts\": []\n          }}\n        }}\n"
            ),
        )
    };

    let first = module_proposal(SOURCE_LIST, &entry("1.2.3")).expect("proposal");
    assert_eq!(first, published("1.2.3"));
    let next = module_proposal(&first, &entry("1.3.0")).expect("next proposal");
    assert_eq!(next, published("1.3.0"), "a later release replaces it");
}

#[trace("FR-054-AC-4")]
#[test]
fn a_proposal_for_a_module_the_list_does_not_name_is_refused() {
    let entry = r#"{"name": "other", "version": "1.2.3", "release": {}}"#;
    let error = module_proposal(SOURCE_LIST, entry).expect_err("unlisted module");
    assert!(error.to_string().contains("\"other\""), "{error}");
}
