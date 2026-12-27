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
use ix_marketplace::{
    write_index, ArtifactDigest, CatalogIndex, PackageLocation, TargetPlatform, INDEX_FILENAME,
};
use ix_module::manifest::{ModuleId, ModuleManifest, MANIFEST_FILE};
use ix_trace_rs::implements;
use semver::Version;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const REQUIREMENTS_FILE: &str = "dependencies.json";

/// The host of the static checks: the lowest one that the manifest admits. It
/// lets one module claim the reserved root `flow`, as `ix` does.
#[implements("FR-054-AC-9")]
fn lowest_host() -> Result<HostSurface> {
    let flow = ModuleId::try_new("agent-ix", "flow")?;
    Ok(HostSurface {
        version: Version::new(0, 1, 0),
        protocols: Vec::new(),
        reserved_roots: BTreeSet::new(),
        reserved_routes: BTreeMap::from([(vec!["flow".to_owned()], flow)]),
    })
}

/// Package each `os/arch=binary` pair into `out` and list the packages, with the
/// module's requirements, in the index there. Each name in `beside` is a program
/// that the binary starts from its own directory: it is read beside each binary
/// and packaged beside the entrypoint. Returns the index file.
#[implements("FR-054-AC-2", "FR-054-AC-8")]
pub fn package(
    module: &Path,
    version: &str,
    out: &Path,
    binaries: &[String],
    beside: &[String],
) -> Result<PathBuf> {
    ensure!(!binaries.is_empty(), "no platform binaries given");
    for name in beside {
        ensure!(
            Path::new(name).file_name() == Some(name.as_ref()),
            "{name:?} is not a file name"
        );
    }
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
        let binary = Path::new(binary);
        let executable = stage.path().join(&entrypoint);
        fs::create_dir_all(executable.parent().context("empty entrypoint")?)?;
        add_program(binary, &executable)?;
        for name in beside {
            let target = executable.with_file_name(name);
            ensure!(target != executable, "{name:?} is the entrypoint");
            add_program(&binary.with_file_name(name), &target)?;
        }
        fs::write(stage.path().join(MANIFEST_FILE), &manifest)?;
        fs::write(
            stage.path().join(FIXTURE_FILE),
            read(&module.join(FIXTURE_FILE))?,
        )?;
        let platform = TargetPlatform::try_new(platform)?;
        let inspected = InspectedModule::open(stage.path(), &platform, &lowest_host()?)?;
        publish_package(&inspected, out)?;
    }
    require(out, &version, &read(&module.join(REQUIREMENTS_FILE))?)
}

/// Copy one program into the package, executable.
fn add_program(source: &Path, target: &Path) -> Result<()> {
    fs::copy(source, target).with_context(|| format!("reading {}", source.display()))?;
    set_executable(target)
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

/// Record the releases of an index under their modules in the `agent-plugins`
/// source list, and copy their packages beside it. The catalog index is generated
/// there and `ix` resolves each location beside the index, so a location of the
/// release index would name no file. The package files are read beside `index`.
/// Nothing is written unless every package has the digest of its release.
#[implements("FR-054-AC-4", "FR-054-AC-7")]
pub fn propose(source_list: &Path, index: &Path) -> Result<()> {
    let mut list: Value = serde_json::from_str(&read(source_list)?).context("source list")?;
    let catalog = source_list.parent().context("source list path")?;
    let release_files = index.parent().context("index path")?;
    let mut packages = Vec::new();
    for entry in CatalogIndex::read_file(index)?.entries() {
        let name = entry.name().as_str();
        let version = entry.version();
        let mut release = entry.release().context("the entry has no release")?.clone();
        for artifact in &mut release.artifacts {
            let location = artifact
                .location
                .as_ref()
                .context("the artifact has no location")?
                .as_str();
            let package = release_files.join(location);
            verify(&package, &artifact.digest)?;
            let file = location.rsplit('/').next().unwrap_or(location);
            let location = format!("packages/{name}/{version}/{file}");
            let listed = catalog.join(&location);
            if listed.try_exists()? {
                // A published version never changes.
                verify(&listed, &artifact.digest)?;
            }
            artifact.location = Some(PackageLocation::try_from(location)?);
            packages.push((package, listed, artifact.digest.clone()));
        }
        record(
            &mut list,
            name,
            &json!({ "version": version, "release": release }),
        )?;
    }
    for (package, listed, digest) in packages {
        if !listed.try_exists()? {
            fs::create_dir_all(listed.parent().context("package path")?)?;
            fs::copy(&package, &listed)
                .with_context(|| format!("copying {}", package.display()))?;
        }
        verify(&listed, &digest)?;
    }
    let proposed = format!("{}\n", serde_json::to_string_pretty(&list)?);
    Ok(fs::write(source_list, proposed)?)
}

/// Set `ix.published` of the one item that names the module.
fn record(source_list: &mut Value, module: &str, published: &Value) -> Result<()> {
    let mut listed = 0;
    for list in ["plugins", "modules"] {
        let items = source_list.get_mut(list).and_then(Value::as_array_mut);
        for item in items.into_iter().flatten() {
            let Some(ix) = item.get_mut("ix").and_then(Value::as_object_mut) else {
                continue;
            };
            if ix.get("module").and_then(Value::as_str) == Some(module) {
                ix.insert("published".to_owned(), published.clone());
                listed += 1;
            }
        }
    }
    if listed != 1 {
        bail!("the source list names the module `{module}` {listed} times, expected once");
    }
    Ok(())
}

/// Check that a package file has the digest of its release.
fn verify(package: &Path, digest: &ArtifactDigest) -> Result<()> {
    let bytes = fs::read(package).with_context(|| format!("reading {}", package.display()))?;
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let found = format!("sha256:{hex}");
    ensure!(
        found == digest.as_str(),
        "{} has the digest {found}, the release has {}",
        package.display(),
        digest.as_str()
    );
    Ok(())
}

/// Read a text file, naming it in the error.
fn read(path: &Path) -> Result<String> {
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
