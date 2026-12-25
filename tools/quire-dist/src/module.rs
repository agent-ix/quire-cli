//! The `ix quire` module artifacts of a release (FR-054).
//!
//! The archive format and the manifest type belong to `ix-cli-kit` and
//! `ix-module`; this file only names quire's files.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ix_cli_kit::module_archive::{
    catalog_entry, digest, write_archive, ArchiveFile, ModuleManifest, PlatformArtifact,
};
use ix_trace_rs::implements;

use crate::checked_version;

fn released_manifest(manifest: &Path, version: &str) -> Result<ModuleManifest> {
    let source =
        fs::read_to_string(manifest).with_context(|| format!("reading {}", manifest.display()))?;
    let mut parsed = ModuleManifest::parse(&source)?;
    parsed.version = checked_version(version)?.to_string().parse()?;
    Ok(parsed)
}

/// Write one platform's module archive and return its digest.
#[implements("FR-054-AC-2")]
pub fn module_archive(manifest: &Path, version: &str, binary: &Path, out: &Path) -> Result<String> {
    let files = [ArchiveFile {
        path: "bin/quire".to_owned(),
        source: binary.to_path_buf(),
        executable: true,
    }];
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
