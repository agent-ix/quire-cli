//! `quire schema <ARCHETYPE> --module <PATH>`
//!
//! Surfaces `quire_rs::input_contract_for` (upstream FR-029, recast by
//! ADR 0004). Emits the archetype input contract — the frontmatter JSON
//! Schema plus the `body_extraction` **asserts** (required headings, table
//! columns, id-patterns) that `validate_document` (FR-032) enforces — as
//! deterministic JSON on stdout. There is no template-variable list:
//! templates were removed with the render retirement.
//!
//! Unknown archetypes exit 1 with `UnknownArchetype` on stderr; stdout is
//! empty. All contract derivation lives in quire-rs (StR-004 thin boundary).

use anyhow::Context;
use clap::Parser;
use ix_trace_rs::implements;

use quire_cli::safety;

use super::Ctx;

#[derive(Parser, Debug)]
pub struct Args {
    /// Archetype name registered in the loaded module.
    pub archetype: String,

    /// Path to the module directory (containing `manifest.yaml`).
    #[arg(long, value_name = "PATH")]
    pub module: String,
}

#[implements("FR-009-AC-1")]
#[implements("FR-009-AC-2")]
#[implements("FR-009-AC-3")]
#[implements("FR-009-AC-4")]
#[implements("FR-009-AC-5")]
#[implements("FR-009-AC-6")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    let module = safety::validate_module_path(&args.module)
        .with_context(|| format!("validating --module '{}'", args.module))?;
    let registry = super::load_module_registry(ctx, &module)?;

    let contract = quire_rs::input_contract_for(&registry, &args.archetype).map_err(|e| {
        // An archetype the engine rejected at load is absent from the registry;
        // report its recorded cause and manifest path rather than the bare
        // `UnknownArchetype`. Any other contract error keeps its own message.
        match registry
            .failures()
            .iter()
            .find(|failure| failure.archetype == args.archetype)
        {
            Some(failure) => invalid_error!(
                "module load failed: {} ({})",
                failure.reason,
                failure.path.display()
            ),
            None => invalid_error!("{e}"),
        }
    })?;

    // `to_json()` produces deterministic, sorted-key JSON (FR-009-AC-4).
    let value = contract.to_json();
    let payload =
        ix_cli_kit::json::encode(&value, ctx.pretty).context("encoding input contract as JSON")?;
    ix_cli_kit::streams::write_primary_stdout(payload.as_bytes())
        .context("writing schema output")?;
    ix_cli_kit::streams::write_primary_stdout(b"\n")?;
    Ok(())
}
