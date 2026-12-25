//! Subcommand implementations. Each module owns one `quire <verb>` subcommand.
//! The quire-rs-backed verbs stay thin wrappers over the engine; `update` is a
//! thin wrapper over ix-cli-kit's `self_update` engine instead. `check_lock`
//! owns the explicitly scoped developer policy (FR-027).

macro_rules! primary_line {
    ($($arg:tt)*) => {
        ix_cli_kit::streams::write_result(&mut std::io::stdout().lock(), &format!($($arg)*))?
    };
}
macro_rules! primary {
    ($($arg:tt)*) => {
        ix_cli_kit::streams::write_primary_stdout(format!($($arg)*).as_bytes())?
    };
}
macro_rules! invalid_error {
    ($($arg:tt)*) => {
        crate::commands::failure::invalid(anyhow::anyhow!($($arg)*))
    };
}
macro_rules! invalid_request {
    ($($arg:tt)*) => {
        return Err(crate::commands::failure::invalid(anyhow::anyhow!($($arg)*)))
    };
}
macro_rules! partial_report {
    ($($arg:tt)*) => {
        return Err(crate::commands::failure::classified(ix_cli_kit::exit::Outcome::Partial, anyhow::anyhow!($($arg)*)))
    };
}
macro_rules! policy_refusal {
    ($($arg:tt)*) => {
        return Err(crate::commands::failure::refused(anyhow::anyhow!($($arg)*)))
    };
}

pub(crate) mod failure;

pub mod assurance;
pub mod check_lock;
pub mod clauses;
pub mod corpus_input;
pub mod coverage;
mod diagnostic_groups;
pub mod edit;
pub mod export;
pub mod extract;
pub mod fix;
pub mod impact;
mod impact_coverage;
mod impact_dependency;
mod impact_snapshot;
mod impact_tags;
pub mod lint;
pub mod lookup;
pub mod matrix;
mod matrix_design;
mod module_gaps;
pub mod parse;
mod pinned_corpus;
pub mod properties;
pub mod provenance;
pub mod publish_check;
pub mod relations;
mod relations_path_query;
pub mod schema;
pub mod selftest;
pub mod symbols;
pub mod trace;
mod unread;
pub mod update;
pub mod validate;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::Context;
use ix_cli_kit::streams::Diagnostics;
use ix_trace_rs::implements;
use quire_cli::io::emit_quire_diagnostics;
use quire_rs::Registry;

/// Cross-command context plumbed in from global flags.
pub struct Ctx {
    pub diagnostics: Diagnostics,
    pub pretty: bool,
}

/// The name of the document root under a scope. One constant, so the
/// derivation below and the code walk's exclusion cannot drift apart
/// (agent-ix/quire-rs#113).
pub const DOCUMENT_ROOT_DIR: &str = "spec";

/// Why a scope has no usable document root — a typed variant rather than a
/// formatted string, so `--diagnostics json` carries a stable `kind` and a
/// test can assert the interpolated path instead of `contains("spec")`
/// (agent-ix/quire-rs#113).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentRootError {
    /// `<scope>/spec` does not exist, or is not a directory.
    Missing { path: PathBuf },
}

impl DocumentRootError {
    /// Stable machine token for `--diagnostics json`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "MissingDocumentRoot",
        }
    }
}

impl std::fmt::Display for DocumentRootError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { path } => write!(
                f,
                "no document root at '{}': spec documents live in `{DOCUMENT_ROOT_DIR}/` \
                 under the repository root (quire-rs FR-050 two-roots); name the \
                 repository root, or create {DOCUMENT_ROOT_DIR}/",
                path.display()
            ),
        }
    }
}

impl std::error::Error for DocumentRootError {}

/// Derive the document root from a scope (quire-rs FR-050 two-roots,
/// CR-045): documents live in `<scope>/spec`, never at the repository root.
/// A missing document root is a **named error** — silently falling back to
/// walking the scope is how the repository-wide crawl survived unnoticed.
/// `spec/` is convention, not configuration: no manifest key, no flag.
///
/// The path is **canonicalized** when it resolves. `is_dir()` follows
/// symlinks while the corpus walker sets `follow_links(false)`, so a
/// symlinked `spec/` passed this check and then produced zero documents,
/// `total: 0` and exit 0 — no error anywhere. Canonicalizing here also makes
/// `coverage` and `validate --okf` agree on the root: `validate` already
/// canonicalized via `safety::validate_dir_path` while `coverage` did not,
/// so the two commands resolved *different* document roots for the same
/// repository (agent-ix/quire-rs#113).
pub fn spec_root_of(scope: &Path) -> anyhow::Result<PathBuf> {
    let root = scope.join(DOCUMENT_ROOT_DIR);
    if !root.is_dir() {
        return Err(DocumentRootError::Missing { path: root }.into());
    }
    // A resolvable directory that cannot be canonicalized is left as-is
    // rather than failing: the walk can still read it, and inventing a
    // failure here would be worse than the drift canonicalizing prevents.
    Ok(root.canonicalize().unwrap_or(root))
}

/// Whether `scope` is itself a module: it holds an entry named
/// `manifest.yaml`, whatever that entry is or ends at. An entry that cannot be
/// examined counts, so that the module load reports it instead of discovery
/// passing the scope over.
#[implements("FR-004-AC-29")]
pub(crate) fn is_module_scope(scope: &Path) -> bool {
    match scope.join("manifest.yaml").symlink_metadata() {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Print each extraction diagnostic on the diagnostics stream.
pub fn emit_extraction_diagnostics(ctx: &Ctx, diagnostics: &[quire_rs::symbols::SymbolDiagnostic]) {
    for d in diagnostics {
        emit_source_diagnostic(ctx, d.severity, &format!("{}: {}", d.path, d.reason));
    }
}

/// Print one finding about a source file on the diagnostics stream, a warning
/// for warning severity and an error for error severity.
pub fn emit_source_diagnostic(
    ctx: &Ctx,
    severity: quire_rs::symbols::DiagnosticSeverity,
    message: &str,
) {
    use quire_rs::symbols::DiagnosticSeverity;
    match severity {
        DiagnosticSeverity::Warning => {
            ix_cli_kit::streams::Record::warning("SymbolExtraction", message)
        }
        DiagnosticSeverity::Error => {
            ix_cli_kit::streams::Record::error("SymbolExtraction", message)
        }
    }
    .emit(ctx.diagnostics);
}

/// Load a closed registry for repeatable `--module <PATH>` arguments
/// (upstream FR-013, agent-ix/quire-rs#405).
///
/// The explicit roots replace ambient discovery: neither the module-path
/// environment variables nor the default install root is consulted.
pub fn load_module_set_registry(ctx: &Ctx, modules: &[String]) -> anyhow::Result<Registry> {
    let roots = validate_module_roots(modules)?;
    load_module_set_roots(ctx, &roots)
}

/// Load explicit relation modules and their declared installed providers,
/// preserving the explicit roots first.
pub fn load_relation_module_set_registry(
    ctx: &Ctx,
    modules: &[String],
) -> anyhow::Result<Registry> {
    load_relation_module_roots(ctx, validate_module_roots(modules)?)
}

fn load_relation_module_roots(ctx: &Ctx, mut roots: Vec<PathBuf>) -> anyhow::Result<Registry> {
    add_declared_module_providers(&mut roots).map_err(failure::invalid)?;
    load_module_set_roots(ctx, &roots)
}

fn validate_module_roots(modules: &[String]) -> anyhow::Result<Vec<PathBuf>> {
    modules
        .iter()
        .map(|raw| {
            quire_cli::safety::validate_module_path(raw)
                .with_context(|| format!("validating --module '{raw}'"))
        })
        .collect()
}

fn load_module_set_roots(ctx: &Ctx, roots: &[PathBuf]) -> anyhow::Result<Registry> {
    let refs: Vec<&Path> = roots.iter().map(|p| p.as_path()).collect();
    report_module_set_load(ctx, Registry::load_module_set(&refs))
}

#[implements("FR-004-AC-26")]
fn report_module_set_load(
    ctx: &Ctx,
    loaded: Result<Registry, quire_rs::QuireError>,
) -> anyhow::Result<Registry> {
    let registry = loaded
        .map_err(failure::invalid)
        .context("loading module set")?;
    emit_quire_diagnostics(ctx.diagnostics, registry.diagnostics());
    let mut failures = registry.failures().iter();
    let fatal = if registry.module_names().next().is_none() {
        failures.next()
    } else {
        None
    };
    // The engine's manifest marker also covers declaration drops. Those come
    // from loaded modules and are handled by the callers that consume them.
    for failure in failures.filter(|f| f.archetype == "<manifest>" && f.declaration.is_none()) {
        ix_cli_kit::streams::Record::error("ModuleLoadFailure", &module_load_message(failure))
            .emit(ctx.diagnostics);
    }
    if let Some(failure) = fatal {
        let message = module_load_message(failure);
        invalid_request!("{message}");
    }
    Ok(registry)
}

fn module_load_message(failure: &quire_rs::ArchetypeLoadFailure) -> String {
    format!(
        "module load failed: {} ({})",
        failure.reason,
        failure.path.display()
    )
}

#[derive(Debug)]
struct ModuleSemanticMetadata {
    root: PathBuf,
    name: String,
    package: Option<String>,
    version: String,
    imports: BTreeMap<String, String>,
    /// Why `depends_on` could not be read, when it could not.
    dependencies: Result<Vec<DeclaredModuleDependency>, String>,
}

#[derive(Debug, serde::Deserialize)]
struct DeclaredModuleDependency {
    name: String,
    version_range: String,
}

/// Resolve declared `depends_on` modules and the transitive `semantic.imports`
/// closure. The engine must see explicit roots and providers in one load so
/// module vocabularies participate in its ordinary merge and diagnostics.
///
/// Only the first module of each name, in `roots` order and then installed
/// search order, is in use: it alone meets a `depends_on` range, and a later
/// copy's own `depends_on` is not read.
#[implements("FR-030-AC-30", "FR-021-AC-11")]
fn add_declared_module_providers(roots: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    let mut available = BTreeSet::new();
    // The module in use for each name: its version and directory.
    let mut in_use: BTreeMap<String, (String, PathBuf)> = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut module_dependencies = BTreeSet::new();
    // Every unreadable or unmet dependency, so that one run names them all.
    let mut refused = Vec::new();
    for root in roots.iter() {
        if let Some(module) = semantic_metadata(root) {
            if let Some(package) = module.package {
                available.insert((package, module.version.clone()));
            }
            pending.extend(module.imports);
            if let Entry::Vacant(slot) = in_use.entry(module.name) {
                match module.dependencies {
                    Ok(dependencies) => module_dependencies.extend(
                        dependencies
                            .into_iter()
                            .map(|dependency| (dependency.name, dependency.version_range)),
                    ),
                    Err(error) => refused.push(unreadable_depends_on(slot.key(), &error)),
                }
                slot.insert((module.version, module.root));
            }
        }
    }
    if pending.is_empty() && module_dependencies.is_empty() && refused.is_empty() {
        return Ok(());
    }

    let candidates: Vec<_> = installed_module_roots()
        .iter()
        .filter_map(|path| semantic_metadata(path))
        .collect();

    let mut resolved_imports = BTreeSet::new();
    let mut resolved_modules = BTreeSet::new();
    loop {
        let provider = if let Some(dependency) = pending.pop_first() {
            if available.contains(&dependency) || !resolved_imports.insert(dependency.clone()) {
                continue;
            }
            let Some(provider) = candidates.iter().find(|module| {
                module.package.as_deref() == Some(dependency.0.as_str())
                    && module.version == dependency.1
            }) else {
                continue;
            };
            provider
        } else if let Some((name, version_range)) = module_dependencies.pop_first() {
            if !resolved_modules.insert((name.clone(), version_range.clone())) {
                continue;
            }
            let requirement = semver::VersionReq::parse(&version_range).with_context(|| {
                format!("invalid depends_on version range '{version_range}' for {name}")
            })?;
            let matches = |version: &str| {
                semver::Version::parse(version).is_ok_and(|version| requirement.matches(&version))
            };
            let loaded = in_use.get(&name);
            if loaded.is_some_and(|(version, _)| matches(version)) {
                continue;
            }
            let installed = candidates.iter().find(|module| module.name == name);
            if let (None, Some(module)) =
                (loaded, installed.filter(|module| matches(&module.version)))
            {
                module
            } else {
                let found = loaded
                    .map(|(version, root)| (version, root))
                    .or_else(|| installed.map(|module| (&module.version, &module.root)))
                    .map(|(version, root)| {
                        format!("; the copy in use is '{version}' at {}", root.display())
                    })
                    .unwrap_or_default();
                let requiring = roots
                    .iter()
                    .filter_map(|root| semantic_metadata(root))
                    .find(|module| {
                        module.dependencies.iter().flatten().any(|dependency| {
                            dependency.name == name && dependency.version_range == version_range
                        })
                    })
                    .map(|module| module.name)
                    .unwrap_or_else(|| "an explicit module".to_owned());
                refused.push(format!(
                    "{requiring} depends on {name} ({version_range}){found}; add --module <path> or install the module"
                ));
                continue;
            }
        } else {
            break;
        };
        roots.push(provider.root.clone());
        if let Some(package) = &provider.package {
            available.insert((package.clone(), provider.version.clone()));
        }
        if let Entry::Vacant(slot) = in_use.entry(provider.name.clone()) {
            match &provider.dependencies {
                Ok(dependencies) => {
                    module_dependencies.extend(dependencies.iter().map(|dependency| {
                        (dependency.name.clone(), dependency.version_range.clone())
                    }))
                }
                Err(error) => refused.push(unreadable_depends_on(slot.key(), error)),
            }
            slot.insert((provider.version.clone(), provider.root.clone()));
        }
        pending.extend(
            provider
                .imports
                .iter()
                .map(|(package, version)| (package.clone(), version.clone())),
        );
    }
    if !refused.is_empty() {
        anyhow::bail!("{}", refused.join("; "));
    }
    Ok(())
}

fn unreadable_depends_on(module: &str, error: &str) -> String {
    format!("{module} has a depends_on that is not a list of name and version_range: {error}")
}

/// Refuse `roots` when a declared dependency is unmet. The installed modules
/// that meet one are not added, so the check changes no module set.
#[implements("FR-004-AC-32")]
fn require_module_dependencies(roots: &[PathBuf]) -> anyhow::Result<()> {
    add_declared_module_providers(&mut roots.to_vec())
}

/// The installed module directories, in search-path order.
fn installed_module_roots() -> Vec<PathBuf> {
    let module_path_env = quire_rs::loader::paths::module_path_env(
        std::env::var_os("IX_FILAMENT_MODULES_PATH"),
        std::env::var_os("IX_SCHEMA_PATH"),
    );
    let search_roots: Vec<PathBuf> =
        quire_rs::loader::paths::resolve_search_paths(&[], module_path_env)
            .into_iter()
            .filter_map(|search| match search {
                quire_rs::loader::paths::PathDiagnostic::Ok(root) => Some(root),
                _ => None,
            })
            .collect();
    module_directories(&search_roots)
}

/// The module directories directly under each search root, in search-root order.
fn module_directories(search_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for search_root in search_roots {
        let Ok(entries) = std::fs::read_dir(search_root) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir() && path.join("manifest.yaml").is_file())
            .collect();
        paths.sort();
        roots.extend(paths);
    }
    roots
}

/// Read only the manifest identity and semantic dependency map needed to
/// select a provider. Invalid manifests are left for the final engine load to
/// diagnose with its normal, complete error context.
fn semantic_metadata(module_root: &Path) -> Option<ModuleSemanticMetadata> {
    let manifest = quire_rs::loader::manifest::load_manifest(module_root).ok()?;
    let semantic = manifest
        .semantic
        .and_then(|value| serde_json::to_value(value).ok());
    let package = semantic
        .as_ref()
        .and_then(|value| value.get("package"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let imports: BTreeMap<String, String> = semantic
        .as_ref()
        .and_then(|value| value.get("imports"))
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    let dependencies = manifest.depends_on.map_or_else(
        || Ok(Vec::new()),
        |value| {
            serde_json::to_value(value)
                .and_then(serde_json::from_value)
                .map_err(|error| error.to_string())
        },
    );
    Some(ModuleSemanticMetadata {
        root: module_root.to_path_buf(),
        name: manifest.name?,
        package,
        // A module with no version still holds its name, and meets no range.
        version: manifest.version.unwrap_or_default(),
        imports,
        dependencies,
    })
}

/// Load the one module at `module`. A manifest the engine cannot read is a
/// failed module load, the same as a module that yields nothing.
#[implements("FR-004-AC-29")]
pub fn load_module_registry(ctx: &Ctx, module: &Path) -> anyhow::Result<Registry> {
    let registry = Registry::load_module(module).map_err(|error| {
        let context = match error {
            quire_rs::QuireError::ManifestError { .. } => "module load failed",
            _ => "loading module registry",
        };
        failure::invalid(error).context(context)
    })?;
    emit_quire_diagnostics(ctx.diagnostics, registry.diagnostics());
    if registry.module_names().count() == 0 {
        if let Some(f) = registry.failures().first() {
            invalid_request!("module load failed: {} ({})", f.reason, f.path.display());
        }
    }
    Ok(registry)
}

/// Refuse a registry whose model lost declarations at load, naming every one
/// (quire-rs FR-058-AC-47). Checked before any emptiness test of the model, so
/// a wholly dropped `traceability:` section is named rather than reported as an
/// undeclared model.
pub fn require_complete_model(registry: &Registry) -> anyhow::Result<()> {
    let Err(dropped) = registry.require_complete_model() else {
        return Ok(());
    };
    let details: Vec<String> = registry
        .failures()
        .iter()
        .filter(|failure| {
            failure.declaration.as_deref().is_some_and(|declaration| {
                dropped.0.iter().any(|dropped| {
                    dropped.module == failure.module
                        && dropped.kind == declaration.kind
                        && dropped.item == declaration.item
                })
            })
        })
        .map(|failure| format!("{}: {}", failure.path.display(), failure.reason))
        .collect();
    let message = if details.is_empty() {
        dropped.to_string()
    } else {
        format!("{dropped}; load details: {}", details.join("; "))
    };
    Err(invalid_error!("{message}"))
}

/// The `ModelUndeclared`-shaped refusal `coverage` and `trace` both need:
/// neither has anything to reconcile without a declared `traceability:`
/// model. Shared, not restated, so the two commands cannot independently
/// drift on its wording the way an inline copy-pasted `bail!` would let them
/// (review finding, PLAT-879 PR #99) — and returns the model directly rather
/// than requiring a caller to re-derive it with a second `.expect()` after
/// the check, which was itself a finding against the first draft of `trace`.
pub fn require_traceability_model(
    registry: &Registry,
) -> anyhow::Result<&quire_rs::traceability::TraceabilityModel> {
    require_complete_model(registry)?;
    registry.traceability().ok_or_else(|| {
        invalid_error!(
            "no module in scope declares a `traceability:` model, so there is \
             nothing to reconcile; install a module that declares one (e.g. \
             spec-artifacts-process) or pass --module"
        )
    })
}
