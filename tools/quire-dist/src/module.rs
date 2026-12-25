//! The `ix quire` module artifacts of a release (FR-054).
//!
//! The archive format and the manifest type belong to `ix-cli-kit` and
//! `ix-module`; this file only names quire's files.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use ix_cli_kit::module_archive::{
    catalog_entry, digest, write_archive, ArchiveFile, ModuleManifest, PlatformArtifact,
};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::checked_version;

fn released_manifest(manifest: &Path, version: &str) -> Result<ModuleManifest> {
    let source =
        fs::read_to_string(manifest).with_context(|| format!("reading {}", manifest.display()))?;
    let mut parsed = ModuleManifest::parse(&source)?;
    parsed.version = checked_version(version)?.to_string().parse()?;
    Ok(parsed)
}

/// The cases that `ix module test` runs on the archive, kept beside the manifest.
const CASES_FILE: &str = "ix-module-test.toml";

/// Write one platform's module archive and return its digest.
#[implements("FR-054-AC-2")]
pub fn module_archive(manifest: &Path, version: &str, binary: &Path, out: &Path) -> Result<String> {
    let files = [
        ArchiveFile {
            path: "bin/quire".to_owned(),
            source: binary.to_path_buf(),
            executable: true,
        },
        ArchiveFile {
            path: CASES_FILE.to_owned(),
            source: manifest.with_file_name(CASES_FILE),
            executable: false,
        },
    ];
    Ok(write_archive(
        &released_manifest(manifest, version)?,
        &files,
        out,
    )?)
}

/// The catalog entry of a release, from `os/arch=archive` pairs, as JSON text.
#[implements("FR-054-AC-2")]
pub fn module_entry(
    manifest: &Path,
    version: &str,
    dependencies: &Path,
    artifacts: &[String],
) -> Result<String> {
    let dependencies = serde_json::from_slice(
        &fs::read(dependencies).with_context(|| format!("reading {}", dependencies.display()))?,
    )?;
    let artifacts = artifacts
        .iter()
        .map(|pair| {
            let (platform, path) = pair
                .split_once('=')
                .with_context(|| format!("{pair:?} is not os/arch=archive"))?;
            let path = PathBuf::from(path);
            let bytes = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            Ok(PlatformArtifact {
                platform: platform.to_owned(),
                digest: digest(&bytes),
                location: path
                    .file_name()
                    .context("archive path has no file name")?
                    .to_string_lossy()
                    .into_owned(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let entry = catalog_entry(
        &released_manifest(manifest, version)?,
        &dependencies,
        &artifacts,
    );
    Ok(serde_json::to_string_pretty(&entry)?)
}

/// The `agent-plugins` source list with a release recorded under its module.
///
/// `source_list` is the text of `catalog.json` and `entry` that of a catalog
/// entry of any module. The rest of the list is kept as it is.
#[implements("FR-054-AC-4")]
pub fn module_proposal(source_list: &str, entry: &str) -> Result<String> {
    let mut source_list: Value = serde_json::from_str(source_list).context("source list")?;
    let entry: Value = serde_json::from_str(entry).context("catalog entry")?;
    let member = |name: &str| {
        entry
            .get(name)
            .with_context(|| format!("the catalog entry has no `{name}`"))
    };
    let (name, version, release) = (member("name")?, member("version")?, member("release")?);

    let mut listed = 0;
    for list in ["plugins", "modules"] {
        let items = source_list.get_mut(list).and_then(Value::as_array_mut);
        for item in items.into_iter().flatten() {
            let Some(ix) = item.get_mut("ix").and_then(Value::as_object_mut) else {
                continue;
            };
            if ix.get("module") == Some(name) {
                ix.insert(
                    "published".to_owned(),
                    json!({"version": version, "release": release}),
                );
                listed += 1;
            }
        }
    }
    if listed != 1 {
        bail!("the source list names the module {name} {listed} times, expected once");
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&source_list)?))
}
