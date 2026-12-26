//! A released CLI as an `ix` module (FR-054).
//!
//! `ix-authoring` owns the package format, its digest and the index. This crate
//! only lays out the files of one released binary and adds what a package cannot
//! carry: the requirements on other modules. Quire and Quoin release with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use ix_authoring::{publish_package, HostSurface, InspectedModule, FIXTURE_FILE};
use ix_marketplace::{write_index, CatalogIndex, TargetPlatform, INDEX_FILENAME};
use ix_module::manifest::{ModuleManifest, MANIFEST_FILE};
use ix_trace_rs::implements;
use semver::Version;
use serde_json::{json, Value};

const REQUIREMENTS_FILE: &str = "dependencies.json";

/// The host of the static checks: the lowest one that the manifest admits.
fn lowest_host() -> HostSurface {
    HostSurface {
        version: Version::new(0, 1, 0),
        protocols: Vec::new(),
        reserved_roots: BTreeSet::new(),
        reserved_routes: BTreeMap::new(),
    }
}

/// Package each `os/arch=binary` pair into `out` and list the packages, with the
/// module's requirements, in the index there. Returns the index file.
#[implements("FR-054-AC-2")]
pub fn package(module: &Path, version: &str, out: &Path, binaries: &[String]) -> Result<PathBuf> {
    ensure!(!binaries.is_empty(), "no platform binaries given");
    let version = Version::parse(version)?;
    let mut manifest = ModuleManifest::parse(&read(&module.join(MANIFEST_FILE))?)?;
    manifest.version = version.clone();
    let entrypoint = entrypoint(&manifest)?.to_owned();
    let manifest = toml::to_string(&manifest)?;

    fs::create_dir_all(out)?;
    for pair in binaries {
        let (platform, binary) = pair
            .split_once('=')
            .with_context(|| format!("{pair:?} is not os/arch=binary"))?;
        let stage = tempfile::tempdir()?;
        let executable = stage.path().join(&entrypoint);
        fs::create_dir_all(executable.parent().context("empty entrypoint")?)?;
        fs::copy(binary, &executable).with_context(|| format!("reading {binary}"))?;
        set_executable(&executable)?;
        fs::write(stage.path().join(MANIFEST_FILE), &manifest)?;
        fs::write(
            stage.path().join(FIXTURE_FILE),
            read(&module.join(FIXTURE_FILE))?,
        )?;
        let platform = TargetPlatform::try_new(platform)?;
        let inspected = InspectedModule::open(stage.path(), &platform, &lowest_host())?;
        publish_package(&inspected, out)?;
    }
    require(out, &version, &read(&module.join(REQUIREMENTS_FILE))?)
}

/// The one file that every command route of the manifest runs.
fn entrypoint(manifest: &ModuleManifest) -> Result<&str> {
    let paths: BTreeSet<&str> = manifest
        .commands
        .iter()
        .flat_map(|command| &command.routes)
        .map(|route| route.executable.entrypoint.as_str())
        .collect();
    let mut paths = paths.into_iter();
    match (paths.next(), paths.next()) {
        (Some(path), None) => Ok(path),
        _ => bail!("the manifest must run exactly one file"),
    }
}

/// Set the requirements of the packaged version in the index.
fn require(out: &Path, version: &Version, requirements: &str) -> Result<PathBuf> {
    let path = out.join(INDEX_FILENAME);
    let index = CatalogIndex::read_file(&path)?;
    let mut entries = Vec::new();
    for entry in index.entries() {
        let mut entry = entry.clone();
        if entry.version() == version {
            let mut release = entry.release().context("the entry has no release")?.clone();
            release.dependencies = serde_json::from_str(requirements)?;
            entry = entry.with_release(release);
        }
        entries.push(entry);
    }
    write_index(
        out,
        &CatalogIndex::try_new(index.publisher().clone(), entries)?,
    )?;
    Ok(path)
}

/// The `agent-plugins` source list with the releases of an index recorded under
/// their modules. The rest of the list is kept as it is.
#[implements("FR-054-AC-4")]
pub fn propose(source_list: &str, index: &CatalogIndex) -> Result<String> {
    let mut source_list: Value = serde_json::from_str(source_list).context("source list")?;
    for entry in index.entries() {
        let name = entry.name().as_str();
        let published = json!({
            "version": entry.version(),
            "release": entry.release().context("the entry has no release")?,
        });
        let mut listed = 0;
        for list in ["plugins", "modules"] {
            let items = source_list.get_mut(list).and_then(Value::as_array_mut);
            for item in items.into_iter().flatten() {
                let Some(ix) = item.get_mut("ix").and_then(Value::as_object_mut) else {
                    continue;
                };
                if ix.get("module").and_then(Value::as_str) == Some(name) {
                    ix.insert("published".to_owned(), published.clone());
                    listed += 1;
                }
            }
        }
        if listed != 1 {
            bail!("the source list names the module `{name}` {listed} times, expected once");
        }
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&source_list)?))
}

/// Read a text file, naming it in the error.
pub fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// Artifact downloads drop the executable flag, which the package records.
#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o755),
    )?)
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<()> {
    bail!("module packages are built on Unix")
}
