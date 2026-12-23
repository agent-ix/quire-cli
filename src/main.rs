//! `quire` binary entry point.
//!
//! Dispatches to the `quire <verb>` subcommands: `parse`, `extract`, `lookup`,
//! `edit`, `validate`, `schema`, `lint`, `fix`. Each is a thin wrapper over
//! `quire-rs` — no markdown parsing or structural-validation logic lives in
//! this crate (StR-004). `update` is the one exception: it wraps the
//! shared ix-cli-kit `self_update` engine instead of `quire-rs`. `check-lock`
//! owns the separate read-only developer Git coherence policy (FR-027).

use clap::{Parser, Subcommand};
use ix_trace_rs::implements;

use ix_cli_kit::exit::Outcome;
use ix_cli_kit::streams::{ColorChoice, Diagnostics, DiagnosticsFormat};
use quire_cli::diagnostics::{Class, Finding, Name};
use quire_rs::path_query::PathQueryError;

mod commands;

#[derive(Parser, Debug)]
#[implements("NFR-006-AC-2")]
#[command(
    name = "quire",
    // #68: both versions, from the ONE place the string is assembled. It was
    // built here and again in `engine`, with nothing binding the two.
    version = quire_cli::engine::VERSION_LINE,
    about = "Thin CLI over quire-rs (documents, contracts, clause sets, and assurance export)"
)]
struct Cli {
    /// Diagnostic stream format on stderr.
    #[arg(long, value_name = "FORMAT", default_value = "human", global = true)]
    diagnostics_format: DiagnosticsFormat,

    /// Emit JSON output with pretty-printing where applicable.
    #[arg(long, global = true)]
    pretty: bool,

    /// Colorize human diagnostics on stderr: auto (TTY only, honours
    /// NO_COLOR), always, or never.
    #[arg(long, value_name = "WHEN", default_value = "auto", global = true)]
    color: ColorChoice,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Emit source-grounded assurance facts through quire-rs assurance-v1.
    Assurance(commands::assurance::Args),
    /// Check agent-ix Git dependency coherence in Cargo.lock files.
    CheckLock(commands::check_lock::Args),
    /// Evaluate or compare rights-aware module clause sets.
    Clauses(commands::clauses::Args),
    /// Refuse a module that carries restricted clause text.
    PublishCheck(commands::publish_check::Args),
    /// Analyze source changes and select potentially affected tests.
    Impact(commands::impact::Args),
    /// Run configured tests of the normal suite against this binary.
    Selftest(commands::selftest::Args),
    /// Parse a markdown document to JSON.
    Parse(commands::parse::Args),
    /// Export a Markdown artifact as PDF or DOCX through producer-execute.
    Export(commands::export::Args),
    /// Extract structured records + edges from a document.
    Extract(commands::extract::Args),
    /// Look up one parsed section by heading, id, or block id.
    Lookup(commands::lookup::Args),
    /// Edit one section/block of a document in place via byte-exact writeback.
    Edit(commands::edit::Args),
    /// Validate a markdown document against its archetype structure.
    Validate(commands::validate::Args),
    /// AC→TC→code coverage rollup (FR-050). Reports; does not judge.
    Coverage(commands::coverage::Args),
    /// Render the computed coverage matrix: requirement → criterion → binders → status.
    Matrix(commands::matrix::Args),
    /// Two-way relation coverage over declared required relations (FR-084). Reports; does not judge.
    Relations(commands::relations::Args),
    /// Report the extracted symbol table, as the engine built it (#309).
    Symbols(commands::symbols::Args),
    /// Structural forward/inverse lookup over the trace-search index (PLAT-879).
    Trace(commands::trace::Args),
    /// Per-criterion property-shape classification (FR-052). Reports; never a finding.
    Properties(commands::properties::Args),
    /// Report exact CLI/engine source identity and capabilities as JSON.
    Provenance(commands::provenance::Args),
    /// Emit an archetype's input contract (frontmatter schema + asserts) as JSON.
    Schema(commands::schema::Args),
    /// Evaluate the module's advisory lint rules against a document.
    Lint(commands::lint::Args),
    /// Surface (and with --write, apply) internal relative-path link fixes.
    Fix(commands::fix::Args),
    /// Check for and install the latest quire (auto-detects npm vs cargo).
    Update(commands::update::Args),
}

#[implements("FR-006-AC-3")]
#[implements("FR-007-AC-1")]
#[implements("FR-007-AC-4")]
#[implements("FR-007-AC-5")]
#[implements("NFR-005-AC-2")]
fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let outcome = if error.use_stderr() {
                Outcome::Invalid
            } else {
                Outcome::Ok
            };
            if error.print().is_err() {
                exit(Outcome::Internal);
            }
            exit(outcome);
        }
    };
    let ctx = commands::Ctx {
        diagnostics: Diagnostics::resolved(cli.diagnostics_format, cli.color),
        pretty: cli.pretty,
    };
    let result = match cli.command {
        Command::Assurance(a) => commands::assurance::run(&ctx, a),
        Command::CheckLock(a) => commands::check_lock::run(&ctx, a),
        Command::Clauses(a) => commands::clauses::run(&ctx, a),
        Command::PublishCheck(a) => commands::publish_check::run(&ctx, a),
        Command::Impact(a) => commands::impact::run(&ctx, a),
        Command::Selftest(a) => commands::selftest::run(&ctx, a),
        Command::Parse(a) => commands::parse::run(&ctx, a),
        Command::Export(a) => commands::export::run(&ctx, a),
        Command::Extract(a) => commands::extract::run(&ctx, a),
        Command::Lookup(a) => commands::lookup::run(&ctx, a),
        Command::Edit(a) => commands::edit::run(&ctx, a),
        Command::Coverage(a) => commands::coverage::run(&ctx, a),
        Command::Matrix(a) => commands::matrix::run(&ctx, a),
        Command::Relations(a) => commands::relations::run(&ctx, a),
        Command::Symbols(a) => commands::symbols::run(&ctx, a),
        Command::Trace(a) => commands::trace::run(&ctx, a),
        Command::Validate(a) => commands::validate::run(&ctx, a),
        Command::Properties(a) => commands::properties::run(&ctx, a),
        Command::Provenance(a) => commands::provenance::run(&ctx, a),
        Command::Schema(a) => commands::schema::run(&ctx, a),
        Command::Lint(a) => commands::lint::run(&ctx, a),
        Command::Fix(a) => commands::fix::run(&ctx, a),
        Command::Update(a) => commands::update::run(&ctx, a),
    };
    match result {
        Ok(()) => exit(Outcome::Ok),
        Err(e) => {
            let outcome = commands::failure::outcome(&e);
            if e.is::<commands::failure::ReportedPartial>() {
                exit(outcome);
            }
            if let Some(error) = e.downcast_ref::<PathQueryError>() {
                let outcome = if emit_path_query_error(&ctx, error).is_ok() {
                    outcome
                } else {
                    Outcome::Internal
                };
                exit(outcome);
            }
            // Emit the chain as a single human-readable line (or JSON
            // line) — every command translates upstream errors into
            // anyhow chains, and the leaf message carries the load-
            // bearing identifier.
            let msg = format!("{e:#}");
            // A typed error keeps its own `kind` in the JSON shape rather
            // than collapsing into the generic one. `MissingDocumentRoot`
            // is the first: it is the failure a caller most needs to
            // branch on, and it was a formatted `bail!` string, which is
            // why the tests covering it could only assert
            // `contains("spec")` (agent-ix/quire-rs#113).
            let name = e
                .downcast_ref::<commands::DocumentRootError>()
                .map_or(Class::QuireError.code(outcome.as_str()), |root| {
                    Name::from(root.condition())
                });
            Finding::error(name, &msg).emit(ctx.diagnostics);
            exit(outcome);
        }
    }
}

/// End the process with `outcome`, or with `internal` when a write to stdout or
/// stderr failed: the caller did not get the output that `outcome` describes.
#[implements("FR-007-AC-8")]
#[implements("FR-007-AC-12")]
fn exit(outcome: Outcome) -> ! {
    let outcome = match ix_cli_kit::streams::output_failure() {
        Some(_) => Outcome::Internal,
        None => outcome,
    };
    std::process::exit(i32::from(outcome.code()))
}

#[implements("FR-006-AC-3")]
#[implements("FR-050-AC-4")]
fn emit_path_query_error(ctx: &commands::Ctx, error: &PathQueryError) -> anyhow::Result<()> {
    let diagnostic = quire_rs::Diagnostic::from(error.clone());
    let mut stderr = std::io::stderr().lock();
    match ctx.diagnostics.format {
        DiagnosticsFormat::Json => {
            let message = serde_json::to_string(&diagnostic.to_json())?;
            ix_cli_kit::streams::write_result(&mut stderr, &message)?;
        }
        DiagnosticsFormat::Human => {
            Finding::error(&diagnostic, &diagnostic.to_string())
                .write(ctx.diagnostics, &mut stderr)?;
        }
    }
    Ok(())
}
