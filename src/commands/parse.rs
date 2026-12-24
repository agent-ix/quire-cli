//! `quire parse <doc|->`
//!
//! Surfaces `quire_rs::parse_document` (upstream FR-005/006/008).

use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use ix_cli_kit::streams::Record;
use ix_trace_rs::implements;

use quire_cli::io;
use quire_rs::corpus::walk::load_documents;
use quire_rs::Diagnostic;

use super::Ctx;

#[derive(Parser, Debug)]
pub struct Args {
    /// Document path (or `-` for stdin).
    pub doc: String,
}

#[implements("FR-002-AC-1")]
#[implements("FR-002-AC-2")]
#[implements("FR-002-AC-3")]
#[implements("FR-002-AC-4")]
#[implements("FR-002-AC-5")]
#[implements("FR-002-AC-6")]
#[implements("FR-006-AC-4")]
#[implements("FR-007-AC-6")]
#[implements("FR-008-AC-1")]
#[implements("FR-008-AC-3")]
#[implements("FR-008-AC-4")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    let text = io::read_text(&args.doc)
        .map_err(super::failure::input)
        .with_context(|| format!("reading '{}'", args.doc))?;
    let doc = quire_rs::parse_document(&text);
    let payload =
        ix_cli_kit::json::encode(&doc, ctx.pretty).context("encoding QuireDocument as JSON")?;
    ix_cli_kit::streams::write_primary_stdout(payload.as_bytes())
        .context("writing parse output")?;
    // Trailing newline keeps line-oriented consumers happy without
    // changing the JSON document.
    ix_cli_kit::streams::write_primary_stdout(b"\n")?;
    warn_of_frontmatter(ctx, &args.doc, text);
    Ok(())
}

/// Say on stderr what the parser did not read of the frontmatter block: all of
/// it, or the earlier values of a repeated key. The engine's loader decides.
#[implements("FR-002-AC-3", "FR-002-AC-6")]
fn warn_of_frontmatter(ctx: &Ctx, doc: &str, text: String) {
    let name = if doc == "-" { "<stdin>" } else { doc };
    let load = load_documents(vec![(PathBuf::from(name), text)]);
    for diagnostic in &load.diagnostics {
        let (kind, message) = match diagnostic {
            Diagnostic::DocumentWithoutFrontmatter {
                malformed: true, ..
            } => (
                "MalformedFrontmatter",
                format!(
                    "{name}: the frontmatter block due on line 1 cannot be read: it is not a \
                     YAML mapping, is not closed, or does not begin on that line"
                ),
            ),
            Diagnostic::DocumentUnreadable { reason, .. } => {
                ("DocumentUnreadable", format!("{name}: {reason}"))
            }
            Diagnostic::RepeatedFrontmatterKey { key, .. } => {
                ("RepeatedFrontmatterKey", format!("{name}: {key}"))
            }
            _ => continue,
        };
        Record::warning(kind, &message).emit(ctx.diagnostics);
    }
}
