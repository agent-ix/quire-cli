//! `quire assurance` — the quire-rs assurance-v1 export (FR-020).
//!
//! This command owns only the process boundary: exact paths and premises,
//! diagnostic channels, and stdout. Quire-rs owns the corpus, symbol graph,
//! projection, schema, and fail-closed reader.

use ix_trace_rs::implements;
use std::path::Path;
use std::str::FromStr;

use anyhow::Context;
use clap::Parser;
use quire_cli::{io, safety};
use quire_rs::assurance::{AssuranceModulePremise, AssuranceSchemaPremise};
use quire_rs::symbols::trace::SymbolGraph;
use quire_rs::{
    build_assurance_export, read_assurance_export, AcceptedAssurancePremises, AssuranceInput, Spec,
};

use super::Ctx;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedModule {
    name: String,
    version: String,
}

impl FromStr for ExpectedModule {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (name, version) = value
            .rsplit_once('@')
            .ok_or_else(|| "expected NAME@VERSION".to_string())?;
        if name.is_empty() || version.is_empty() {
            return Err("expected non-empty NAME@VERSION".to_string());
        }
        Ok(Self {
            name: name.to_string(),
            version: version.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedSchema {
    module: String,
    archetype: String,
}

impl FromStr for ExpectedSchema {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (module, archetype) = value
            .rsplit_once('/')
            .ok_or_else(|| "expected MODULE/ARCHETYPE".to_string())?;
        if module.is_empty() || archetype.is_empty() {
            return Err("expected non-empty MODULE/ARCHETYPE".to_string());
        }
        Ok(Self {
            module: module.to_string(),
            archetype: archetype.to_string(),
        })
    }
}

#[derive(Debug, Parser)]
pub struct Args {
    /// Repository root. Documents are read from `<scope>/spec` and source from
    /// `<scope>` excluding spec/ and module-declared source exclusions.
    #[arg(long, default_value = ".")]
    pub scope: String,

    /// One exact module directory containing manifest.yaml. No discovery or
    /// lazy installation is performed.
    #[arg(long, value_name = "PATH")]
    pub module: String,

    /// The only accepted module premise, as NAME@VERSION.
    #[arg(long, value_name = "NAME@VERSION")]
    pub expect_module: ExpectedModule,

    /// One accepted active-archetype premise, repeatable. Supplying none means
    /// the expected module has no active archetypes.
    #[arg(long, value_name = "MODULE/ARCHETYPE")]
    pub expect_schema: Vec<ExpectedSchema>,
}

#[implements("FR-020-AC-1")]
#[implements("FR-020-AC-2")]
#[implements("FR-020-AC-3")]
#[implements("FR-020-AC-4")]
#[implements("FR-020-AC-5")]
#[implements("FR-020-AC-7")]
#[implements("FR-020-AC-9")]
#[implements("FR-020-CON-2")]
#[implements("FR-020-CON-4")]
#[implements("FR-020-CON-5")]
#[implements("FR-020-AC-6")]
#[implements("FR-020-AC-11")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    let scope = safety::validate_dir_path("--scope", &args.scope)
        .with_context(|| format!("validating --scope '{}'", args.scope))?;
    let module = safety::validate_module_path(&args.module)
        .with_context(|| format!("validating --module '{}'", args.module))?;
    let registry = super::load_module_registry(ctx, &module)?;
    super::require_complete_model(&registry)?;

    let spec_root = super::spec_root_of(&scope)?;
    let spec_root = safety::validate_dir_path("document root", &spec_root.display().to_string())
        .with_context(|| format!("validating document root '{}'", spec_root.display()))?;
    let loaded = Spec::from_path(&spec_root);
    // Resolve the module's reference fields before reporting, so a dangling
    // target named only there is in the diagnostics.
    let spec = loaded.with_reference_fields(&registry);
    io::emit_quire_diagnostics(ctx.diagnostics, spec.diagnostics());

    let empty_excludes = Vec::new();
    let model = registry.traceability();
    let extraction = quire_rs::symbols::extract_tree_scoped(
        &scope,
        &[Path::new(super::DOCUMENT_ROOT_DIR)],
        model
            .map(|traceability| &traceability.source_exclude)
            .unwrap_or(&empty_excludes),
    );
    super::emit_extraction_diagnostics(ctx, &extraction.diagnostics);
    let graph = model
        .map(|traceability| quire_rs::symbols::trace::bind(&extraction, traceability))
        .unwrap_or_else(SymbolGraph::default);

    let export = build_assurance_export(AssuranceInput {
        spec: &spec,
        registry: &registry,
        corpus_root: &spec_root,
        symbols: &extraction,
        symbol_graph: &graph,
    })
    .map_err(classify_assurance_error)?;

    let accepted = accepted_premises(args.expect_module, args.expect_schema)?;
    let compact = export
        .to_json_bytes()
        .map_err(|error| anyhow::anyhow!(error))?;
    let validated = read_assurance_export(&compact, &accepted).map_err(classify_assurance_error)?;
    if validated.modules != accepted.modules {
        policy_refusal!(
            "assurance premise set does not exactly match the emitted module/schema set: expected {:?}, emitted {:?}",
            accepted.modules,
            validated.modules
        );
    }

    let mut output = if ctx.pretty {
        ix_cli_kit::json::pretty_validated_json_bytes(&compact)
    } else {
        compact
    };
    output.push(b'\n');
    ix_cli_kit::streams::write_primary_stdout(&output)
        .context("writing assurance JSON to stdout")?;
    Ok(())
}

#[implements("FR-020-AC-10")]
fn classify_assurance_error(error: quire_rs::assurance::AssuranceError) -> anyhow::Error {
    use quire_rs::assurance::AssuranceError;
    let outcome = match &error {
        AssuranceError::Serialization { .. } => ix_cli_kit::exit::Outcome::Internal,
        AssuranceError::PathOutsideRoot { .. }
        | AssuranceError::UnacceptedModule { .. }
        | AssuranceError::UnacceptedModuleVersion { .. } => ix_cli_kit::exit::Outcome::Refused,
        AssuranceError::MissingModuleName { .. }
        | AssuranceError::MissingModuleVersion { .. }
        | AssuranceError::ArchetypeLoadFailure { .. }
        | AssuranceError::MissingArtifactId { .. }
        | AssuranceError::MissingArtifactType { .. }
        | AssuranceError::MissingSourceBytes { .. }
        | AssuranceError::MissingStatement { .. }
        | AssuranceError::InvalidJson { .. }
        | AssuranceError::UnsupportedFormat { .. }
        | AssuranceError::UnsupportedFormatVersion { .. }
        | AssuranceError::SchemaViolation { .. }
        | AssuranceError::DuplicateModulePremise { .. }
        | AssuranceError::DuplicateSchemaPremise { .. }
        // FR-020-AC-10: the message names each input that was not read.
        | AssuranceError::InputsUnread(_) => ix_cli_kit::exit::Outcome::Invalid,
        // Upstream is non-exhaustive: new unclassified failures fail internally.
        _ => ix_cli_kit::exit::Outcome::Internal,
    };
    super::failure::classified(outcome, error.into())
}

fn accepted_premises(
    module: ExpectedModule,
    schemas: Vec<ExpectedSchema>,
) -> anyhow::Result<AcceptedAssurancePremises> {
    let mut accepted_schemas = Vec::with_capacity(schemas.len());
    for schema in schemas {
        if schema.module != module.name {
            invalid_request!(
                "schema premise module '{}' does not match expected module '{}'",
                schema.module,
                module.name
            );
        }
        accepted_schemas.push(AssuranceSchemaPremise {
            archetype: schema.archetype,
        });
    }
    accepted_schemas.sort();
    if accepted_schemas.windows(2).any(|pair| pair[0] == pair[1]) {
        invalid_request!("assurance schema premise set contains a duplicate tuple");
    }
    Ok(AcceptedAssurancePremises {
        format_version: 1,
        modules: vec![AssuranceModulePremise {
            name: module.name,
            version: module.version,
            schemas: accepted_schemas,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premise_parsers_reject_ambiguous_or_noncanonical_forms() {
        assert!(ExpectedModule::from_str("module@1.2.3").is_ok());
        assert!(ExpectedModule::from_str("module").is_err());
        assert!(ExpectedModule::from_str("@1.2.3").is_err());
        assert!(ExpectedModule::from_str("module@").is_err());

        assert!(ExpectedSchema::from_str("module/FR").is_ok());
        let scoped = ExpectedSchema::from_str("scope/module/FR")
            .expect("rightmost slash separates archetype");
        assert_eq!(scoped.module, "scope/module");
        assert_eq!(scoped.archetype, "FR");
        assert!(ExpectedSchema::from_str("module@FR").is_err());
    }

    #[test]
    fn accepted_set_rejects_cross_module_and_duplicate_schema_tuples() {
        let module = ExpectedModule::from_str("module@1.2.3").expect("module");
        let wrong = ExpectedSchema::from_str("other/FR").expect("schema");
        assert!(accepted_premises(module.clone(), vec![wrong]).is_err());

        let duplicate = ExpectedSchema::from_str("module/FR").expect("schema");
        assert!(accepted_premises(module, vec![duplicate.clone(), duplicate]).is_err());
    }
}
