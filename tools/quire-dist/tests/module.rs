//! The module artifacts of a release.

use std::fs;
use std::path::Path;

use ix_cli_kit::module_archive::ModuleManifest;
use ix_trace_rs::trace;
use quire_dist::{module_archive, module_entry};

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
