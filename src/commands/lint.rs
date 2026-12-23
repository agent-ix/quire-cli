//! `quire lint <DOC.md|-> --module <PATH> [--archetype <NAME>]`
//!
//! Advisory lint: evaluates the module's declarative `lint_rules`
//! (upstream FR-036) against an authored document. Lint is a posture
//! distinct from `validate` — findings flag authoring-convention drift
//! (vocabulary discipline), never structural invalidity, and lint never
//! blocks extraction or sync.
//!
//! Findings are emitted on stderr (`LintWarning` / `LintError` per the
//! owning rule's severity). Exit 0 when there are no findings or only
//! warnings; exit 3 when any `error`-severity finding fires. NEVER
//! writes stdout. All rule evaluation lives in quire-rs (StR-004 thin
//! boundary).

use anyhow::Context;
use clap::Parser;
use ix_cli_kit::streams::DiagnosticsFormat;
use ix_trace_rs::implements;

use quire_cli::diagnostics::{Class, Finding};
use quire_cli::io;
use quire_cli::safety;
use quire_rs::LintSeverity;

use super::Ctx;

#[derive(Parser, Debug)]
pub struct Args {
    /// Markdown document path (or `-` for stdin).
    pub document: String,

    /// Path to the module directory (containing `manifest.yaml`).
    #[arg(long, value_name = "PATH")]
    pub module: String,

    /// Override the archetype resolved from the document frontmatter
    /// `type` (used only for rule scoping).
    #[arg(long, value_name = "NAME")]
    pub archetype: Option<String>,
}

#[implements("FR-013-AC-1")]
#[implements("FR-013-AC-2")]
#[implements("FR-013-AC-3")]
#[implements("FR-013-AC-4")]
#[implements("FR-013-AC-5")]
#[implements("FR-006-AC-8")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    let module = safety::validate_module_path(&args.module)
        .with_context(|| format!("validating --module '{}'", args.module))?;
    let registry = super::load_module_registry(ctx, &module)?;

    if args.document != "-" {
        safety::validate_document_path("document", &args.document)
            .with_context(|| format!("validating document '{}'", args.document))?;
    }
    let text = io::read_text(&args.document)
        .map_err(super::failure::input)
        .with_context(|| format!("reading '{}'", args.document))?;
    let doc = quire_rs::parse_document(&text);

    // Tolerant archetype resolution (FR-036-AC-3): scoping only —
    // an unresolvable archetype runs unfiltered rules, never errors.
    let archetype = args
        .archetype
        .clone()
        .or_else(|| quire_rs::concept_type(&doc).map(str::to_string));

    let findings = quire_rs::lint_document(registry.lint_rules(), archetype.as_deref(), &doc);

    let mut errors = 0usize;
    for finding in &findings {
        let severity = finding.severity.as_str();
        let detail = format!("{}: {}", finding.rule, finding.message);
        match (finding.severity, ctx.diagnostics.format) {
            // The human form of a warning already starts with `warning: `.
            (LintSeverity::Warning, DiagnosticsFormat::Human) => {
                Finding::warning(Class::LintWarning.code(&finding.rule), &detail)
                    .emit(ctx.diagnostics);
            }
            (LintSeverity::Warning, DiagnosticsFormat::Json) => {
                Finding::warning(
                    Class::LintWarning.code(&finding.rule),
                    &format!("{severity}: {detail}"),
                )
                .emit(ctx.diagnostics);
            }
            // Treat an upstream severity added in a future engine release as
            // an error until the CLI defines an explicit projection for it.
            _ => {
                errors += 1;
                Finding::error(
                    Class::LintError.code(&finding.rule),
                    &format!("{severity}: {detail}"),
                )
                .emit(ctx.diagnostics);
            }
        }
    }

    if errors > 0 {
        invalid_request!("{errors} error-severity lint finding(s)");
    }
    Ok(())
}
