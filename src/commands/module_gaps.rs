//! Explain why a closed module set did not load (FR-021-AC-12). The engine's
//! strict load stops at the first unregistered name; this names every one, the
//! module that uses it, and any installed module that declares it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use quire_rs::{Diagnostic, Registry};

use super::{installed_module_roots, semantic_metadata};

/// The loaded modules with their versions and directories, so that a reader can
/// tell which installed copy is older than its source.
#[implements("FR-021-AC-12")]
pub(super) fn loaded_modules(roots: &[PathBuf]) -> String {
    let modules = roots.iter().map(|root| describe(root)).collect::<Vec<_>>();
    format!(
        "loaded modules: {}; update any that is older than its source",
        modules.join(", ")
    )
}

/// Every unregistered name in `roots`, followed by the loaded modules.
#[implements("FR-021-AC-12")]
pub(super) fn explain(roots: &[PathBuf]) -> String {
    let mut lines = Vec::new();
    let refs = roots.iter().map(PathBuf::as_path).collect::<Vec<_>>();
    // A second, tolerant load keeps the diagnostics the strict load discards.
    if let Ok(registry) = Registry::load_module_set(&refs) {
        let installed = installed_modules(roots);
        let mut seen = BTreeSet::new();
        for diagnostic in registry.diagnostics() {
            let (module, archetype, name, is_verb) = match diagnostic {
                Diagnostic::UnknownRole {
                    module,
                    archetype,
                    role,
                } => (module, archetype, role, false),
                Diagnostic::UnknownEdgeType {
                    module,
                    archetype,
                    edge_type,
                } => (module, archetype, edge_type, true),
                _ => continue,
            };
            if !seen.insert((name.clone(), is_verb)) {
                continue;
            }
            let providers = installed
                .iter()
                .filter(|(_, provider)| declares(provider, name, is_verb))
                .map(|(root, _)| describe(root))
                .collect::<Vec<_>>();
            let remedy = if providers.is_empty() {
                "no installed module declares it: install or update the module that does".to_owned()
            } else {
                format!(
                    "installed {} declares it: add --module <path>",
                    providers.join(", ")
                )
            };
            lines.push(format!(
                "module {module} archetype '{archetype}' uses '{name}', which no loaded module declares; {remedy}"
            ));
        }
        lines.extend(
            registry
                .failures()
                .iter()
                .map(|failure| format!("{} ({})", failure.reason, failure.path.display())),
        );
    }
    lines.push(loaded_modules(roots));
    lines.join("; ")
}

fn describe(root: &Path) -> String {
    match semantic_metadata(root) {
        Some(module) => format!("{} {} ({})", module.name, module.version, root.display()),
        None => root.display().to_string(),
    }
}

/// Installed modules that are not already loaded, each read on its own.
fn installed_modules(loaded: &[PathBuf]) -> Vec<(PathBuf, Registry)> {
    let loaded_names = loaded
        .iter()
        .filter_map(|root| semantic_metadata(root))
        .map(|module| module.name)
        .collect::<BTreeSet<_>>();
    installed_module_roots()
        .into_iter()
        .filter(|root| {
            semantic_metadata(root).is_none_or(|module| !loaded_names.contains(&module.name))
        })
        .filter_map(|root| {
            let registry = Registry::load_module(&root).ok()?;
            Some((root, registry))
        })
        .collect()
}

fn declares(registry: &Registry, name: &str, is_verb: bool) -> bool {
    if is_verb {
        registry.edge_types().contains_key(name)
    } else {
        registry.archetype(name).is_some() || registry.roles().contains_key(name)
    }
}
