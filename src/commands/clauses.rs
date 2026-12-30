//! `quire clauses` — evaluate and compare module-supplied clause sets.
//!
//! The engine owns the model, validation, applicability semantics, and diff.
//! This command resolves safe paths and exact versions, then renders the
//! resulting contract as human text, JSON, or TSV.

use ix_trace_rs::implements;
use std::collections::BTreeMap;

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};
use ix_cli_kit::streams::Record;
use quire_rs::{
    clauses::ExpectedOutput, diff_clause_sets, BindingOutcome, Clause, ClauseBindingReport,
    ClauseForce, ClauseSetDiff, Registry,
};

use sha2::{Digest, Sha256};

use crate::commands::Ctx;
use quire_cli::{engine, io, safety};

#[derive(Debug, Parser)]
pub struct Args {
    #[command(subcommand)]
    command: ClauseCommand,
}

#[derive(Debug, Subcommand)]
enum ClauseCommand {
    /// Evaluate one exact clause-set version against declared context.
    Evaluate(EvaluateArgs),
    /// Compare two exact versions of the same clause set.
    Diff(DiffArgs),
}

#[derive(Debug, Parser)]
struct EvaluateArgs {
    /// Explicit module directory containing a manifest.yaml. Repeatable. The
    /// installed modules it declares as dependencies are loaded with it.
    #[arg(long, required = true)]
    module: Vec<String>,
    /// Clause-set authority.
    #[arg(long)]
    authority: String,
    /// Clause-set id.
    #[arg(long = "set")]
    set_id: String,
    /// Exact clause-set version.
    #[arg(long)]
    version: String,
    /// Context dimension as KEY=VALUE. Repeat for multiple dimensions.
    #[arg(long = "context", value_name = "KEY=VALUE")]
    context: Vec<String>,
    /// Output form. Human is the default.
    #[arg(long, value_enum, default_value = "human")]
    format: OutputFormat,
    /// Alias for `--format json`.
    #[arg(long, conflicts_with = "format")]
    json: bool,
}

#[derive(Debug, Parser)]
struct DiffArgs {
    /// Explicit module directory containing a manifest.yaml. Repeatable. The
    /// installed modules it declares as dependencies are loaded with it.
    #[arg(long, required = true)]
    module: Vec<String>,
    /// Clause-set authority.
    #[arg(long)]
    authority: String,
    /// Clause-set id.
    #[arg(long = "set")]
    set_id: String,
    /// Exact earlier clause-set version.
    #[arg(long)]
    before_version: String,
    /// Exact later clause-set version.
    #[arg(long)]
    after_version: String,
    /// Output form. Human is the default.
    #[arg(long, value_enum, default_value = "human")]
    format: OutputFormat,
    /// Alias for `--format json`.
    #[arg(long, conflicts_with = "format")]
    json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    Human,
    Json,
    Tsv,
}

#[implements("FR-021-AC-1")]
#[implements("FR-021-AC-10")]
#[implements("FR-021-AC-2")]
#[implements("FR-021-AC-3")]
#[implements("FR-021-AC-4")]
#[implements("FR-021-AC-5")]
#[implements("FR-021-AC-6")]
#[implements("FR-021-AC-8")]
#[implements("FR-021-AC-9")]
#[implements("FR-021-AC-7")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    match args.command {
        ClauseCommand::Evaluate(args) => evaluate(ctx, args),
        ClauseCommand::Diff(args) => diff(ctx, args),
    }
}

fn evaluate(ctx: &Ctx, args: EvaluateArgs) -> anyhow::Result<()> {
    let registry = load_registry(ctx, &args.module)?;
    let set = exact_set(&registry, &args.authority, &args.set_id, &args.version)?;
    let context = parse_context(&args.context)?;
    // Nothing applies of a set without a clause, which reads like an answer.
    if set.clauses.is_empty() {
        invalid_request!(
            "the clause set {}/{}/{} holds no clause, so nothing can be said about it",
            set.authority,
            set.id,
            set.version
        );
    }
    let report = set.evaluate(&context);
    let format = selected_format(args.format, args.json);
    let evaluated = evaluated_data(set)?;
    if format != OutputFormat::Human {
        // The JSON and TSV contracts have no place for it.
        Record::warning("EvaluatedClauseSet", &evaluated).emit(ctx.diagnostics);
    }
    name_unknown_dimensions(ctx, set, &context);
    name_unasked_dimensions(ctx, set, &context);
    match format {
        OutputFormat::Human => ix_cli_kit::streams::write_primary_stdout(
            render_binding_human(&report, &evaluated).as_bytes(),
        )?,
        OutputFormat::Json => write_json(ctx, &report)?,
        OutputFormat::Tsv => {
            ix_cli_kit::streams::write_primary_stdout(render_binding_tsv(&report).as_bytes())?
        }
    }
    Ok(())
}

/// Which data was evaluated: how many clauses the set holds and a digest of
/// what Quire read of it, because an edited set keeps its name and version.
#[implements("FR-021-AC-13")]
fn evaluated_data(set: &quire_rs::ClauseSet) -> anyhow::Result<String> {
    let canonical = ix_cli_kit::json::encode_canonical(set, false)?;
    let digest = Sha256::digest(canonical.as_bytes());
    Ok(format!("{} clauses, sha256:{digest:x}", set.clauses.len()))
}

/// Name each context dimension that the set does not use. It decides nothing.
#[implements("FR-021-AC-14")]
fn name_unknown_dimensions(
    ctx: &Ctx,
    set: &quire_rs::ClauseSet,
    context: &BTreeMap<String, String>,
) {
    for dimension in context.keys() {
        if !set.classification_dimensions.contains_key(dimension) {
            let known: Vec<_> = set
                .classification_dimensions
                .keys()
                .map(String::as_str)
                .collect();
            Record::warning(
                "UnknownContextDimension",
                &format!(
                    "the clause set does not use the context dimension {dimension:?}; it uses: {}",
                    if known.is_empty() {
                        "none".to_string()
                    } else {
                        known.join(", ")
                    }
                ),
            )
            .emit(ctx.diagnostics);
        }
    }
}

/// Name each context dimension that the set declares and no clause asks for, and
/// each value that is none of its dimension. A clause that another answer decides
/// first says nothing about the misspelled one.
#[implements("FR-021-AC-15", "FR-021-AC-16")]
fn name_unasked_dimensions(
    ctx: &Ctx,
    set: &quire_rs::ClauseSet,
    context: &BTreeMap<String, String>,
) {
    let asked = set.asked_dimensions();
    for (dimension, value) in context {
        let Some(declared) = set.classification_dimensions.get(dimension) else {
            continue;
        };
        let is_known = declared.values.contains(value);
        let known = declared.values.join(", ");
        if asked.contains(dimension.as_str()) {
            if !is_known {
                Record::warning(
                    "UnknownContextValue",
                    &format!("{value:?} is none of the values of the context dimension {dimension:?}: {known}"),
                )
                .emit(ctx.diagnostics);
            }
            continue;
        }
        let known = if is_known {
            String::new()
        } else {
            format!(", and {value:?} is none of its values: {known}")
        };
        Record::warning(
            "UnaskedContextDimension",
            &format!("no clause of the set asks for the context dimension {dimension:?}, so its value decides nothing{known}"),
        )
        .emit(ctx.diagnostics);
    }
}

fn diff(ctx: &Ctx, args: DiffArgs) -> anyhow::Result<()> {
    let registry = load_registry(ctx, &args.module)?;
    let before = exact_set(
        &registry,
        &args.authority,
        &args.set_id,
        &args.before_version,
    )?;
    let after = exact_set(
        &registry,
        &args.authority,
        &args.set_id,
        &args.after_version,
    )?;
    let report = diff_clause_sets(before, after).map_err(|error| invalid_error!(error))?;
    match selected_format(args.format, args.json) {
        OutputFormat::Human => {
            ix_cli_kit::streams::write_primary_stdout(render_diff_human(&report).as_bytes())?
        }
        OutputFormat::Json => write_json(ctx, &report)?,
        OutputFormat::Tsv => {
            ix_cli_kit::streams::write_primary_stdout(render_diff_tsv(&report).as_bytes())?
        }
    }
    Ok(())
}

#[implements("FR-021-AC-11")]
fn load_registry(ctx: &Ctx, raw_modules: &[String]) -> anyhow::Result<Registry> {
    let mut modules = raw_modules
        .iter()
        .map(|raw| {
            safety::validate_module_path(raw)
                .with_context(|| format!("validating --module {raw:?}"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    super::add_declared_module_providers(&mut modules).map_err(super::failure::invalid)?;
    let roots = modules
        .iter()
        .map(std::path::PathBuf::as_path)
        .collect::<Vec<_>>();
    let registry = Registry::load_module_set_strict(&roots)
        .map_err(|error| {
            let gaps = super::module_gaps::explain(&modules);
            super::failure::invalid(anyhow::anyhow!("{error}; {gaps}"))
        })
        .context("loading clause-set module set")?;
    io::emit_quire_diagnostics(ctx.diagnostics, registry.diagnostics());
    if let Some(failure) = registry.failures().first() {
        invalid_request!(
            "module load failed: {} ({}); {}",
            failure.reason,
            failure.path.display(),
            super::module_gaps::loaded_modules(&modules)
        );
    }
    Ok(registry)
}

fn exact_set<'a>(
    registry: &'a Registry,
    authority: &str,
    id: &str,
    version: &str,
) -> anyhow::Result<&'a quire_rs::ClauseSet> {
    registry.clause_set(authority, id, version).ok_or_else(|| {
        let available = registry
            .clause_sets()
            .map(|set| format!("{}/{}/{}", set.authority, set.id, set.version))
            .collect::<Vec<_>>();
        invalid_error!(
            "clause set {authority}/{id}/{version} is not loaded; available exact sets: {}",
            if available.is_empty() {
                "none".to_string()
            } else {
                available.join(", ")
            }
        )
    })
}

fn parse_context(entries: &[String]) -> anyhow::Result<BTreeMap<String, String>> {
    let mut context = BTreeMap::new();
    for entry in entries {
        let Some((key, value)) = entry.split_once('=') else {
            invalid_request!("--context {entry:?} must be KEY=VALUE");
        };
        if key.trim().is_empty() || value.trim().is_empty() {
            invalid_request!("--context {entry:?} must have a non-empty key and value");
        }
        let (key, value) = (key.trim(), value.trim());
        if context.insert(key.to_string(), value.to_string()).is_some() {
            invalid_request!("--context declares {key:?} more than once");
        }
    }
    Ok(context)
}

fn selected_format(format: OutputFormat, json: bool) -> OutputFormat {
    if json {
        OutputFormat::Json
    } else {
        format
    }
}

fn write_json<T: serde::Serialize>(ctx: &Ctx, value: &T) -> anyhow::Result<()> {
    let body = ix_cli_kit::json::encode(&engine::attach(value), ctx.pretty)?;
    ix_cli_kit::streams::write_primary_stdout(format!("{body}\n").as_bytes())?;
    Ok(())
}

fn render_binding_human(report: &ClauseBindingReport, evaluated: &str) -> String {
    let mut out = format!(
        "Clause set {}/{}/{}\n{evaluated}\n",
        report.clause_set.authority, report.clause_set.id, report.clause_set.version
    );
    for clause in &report.clauses {
        out.push_str(&format!(
            "{}\t{}\t{}",
            clause.clause_id,
            force_name(&clause.force),
            outcome_name(&clause.outcome)
        ));
        if !clause.expected_outputs.is_empty() {
            out.push_str(&format!("\texpects {}", clause.expected_outputs.join(",")));
        }
        if !clause.reasons.is_empty() {
            out.push_str(&format!(
                "\t{}",
                clause
                    .reasons
                    .iter()
                    .map(|reason| reason.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        out.push('\n');
    }
    out
}

fn render_binding_tsv(report: &ClauseBindingReport) -> String {
    let mut out = String::from("clause_id\tforce\toutcome\texpected_outputs\treason_codes\n");
    for clause in &report.clauses {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            tsv_cell(&clause.clause_id),
            force_name(&clause.force),
            outcome_name(&clause.outcome),
            tsv_cell(&clause.expected_outputs.join(",")),
            tsv_cell(
                &clause
                    .reasons
                    .iter()
                    .map(|reason| reason.code.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        ));
    }
    out
}

fn render_diff_human(report: &ClauseSetDiff) -> String {
    let mut out = format!(
        "Clause set {}/{}: {} -> {}\nAdded: {}  Removed: {}  Changed: {}\n",
        report.before.authority,
        report.before.id,
        report.before.version,
        report.after.version,
        report.added.len(),
        report.removed.len(),
        report.changed.len()
    );
    let catalog = &report.output_catalog;
    out.push_str(&format!(
        "Output catalog added: {}  Removed: {}  Changed: {}\n",
        catalog.added.len(),
        catalog.removed.len(),
        catalog.changed.len()
    ));
    let words = &report.source_words;
    for (part, found) in [("Rules", &words.rule), ("Explanations", &words.explanation)] {
        out.push_str(&format!(
            "{part} with other words at the source: {}  Not compared: {}\n",
            found.changed.len(),
            found.not_compared
        ));
    }
    for clause in &report.added {
        out.push_str(&format!("added\t{}\n", clause.id));
    }
    for clause in &report.removed {
        out.push_str(&format!("removed\t{}\n", clause.id));
    }
    for clause in &report.changed {
        out.push_str(&format!("changed\t{}\n", clause.clause_id));
    }
    for (part, found) in [("rule", &words.rule), ("explanation", &words.explanation)] {
        for id in &found.changed {
            out.push_str(&format!("{part} words changed\t{id}\n"));
        }
    }
    for entry in &catalog.added {
        out.push_str(&format!(
            "output added\t{}{}\n",
            entry.name,
            producers_suffix(&entry.output)
        ));
    }
    for entry in &catalog.removed {
        out.push_str(&format!(
            "output removed\t{}{}\n",
            entry.name,
            producers_suffix(&entry.output)
        ));
    }
    for entry in &catalog.changed {
        out.push_str(&format!(
            "output changed\t{}\t{} -> {}\n",
            entry.name,
            describe_output(&entry.before),
            describe_output(&entry.after)
        ));
    }
    out
}

/// Producer kinds as a JSON array, so a kind containing a separator stays
/// distinct from several kinds.
fn producers_json(producers: &[String]) -> String {
    serde_json::to_string(producers).unwrap_or_default()
}

fn producers_suffix(output: &ExpectedOutput) -> String {
    output
        .producers
        .as_deref()
        .map(|producers| format!("\tproducers: {}", producers_json(producers)))
        .unwrap_or_default()
}

fn describe_output(output: &ExpectedOutput) -> String {
    let producers = output
        .producers
        .as_deref()
        .map(producers_json)
        .unwrap_or_else(|| "none".into());
    format!(
        "kind: {}; producers: {}; description: {}",
        output.kind, producers, output.description
    )
}

fn changed_fields(before: &ExpectedOutput, after: &ExpectedOutput) -> String {
    [
        ("kind", before.kind != after.kind),
        ("description", before.description != after.description),
        ("producers", before.producers != after.producers),
    ]
    .into_iter()
    .filter_map(|(field, differs)| differs.then_some(field))
    .collect::<Vec<_>>()
    .join(",")
}

fn render_diff_tsv(report: &ClauseSetDiff) -> String {
    let mut out = String::from(
        "change\tclause_id\tbefore_force\tafter_force\toutput\tbefore_producers\tafter_producers\tchanged_fields\n",
    );
    for clause in &report.added {
        push_diff_row(&mut out, "added", clause, None, Some(&clause.force));
    }
    for clause in &report.removed {
        push_diff_row(&mut out, "removed", clause, Some(&clause.force), None);
    }
    for clause in &report.changed {
        push_diff_row(
            &mut out,
            "changed",
            &clause.after,
            Some(&clause.before.force),
            Some(&clause.after.force),
        );
    }
    let words = &report.source_words;
    for (change, found) in [
        ("rule_words_changed", &words.rule),
        ("explanation_words_changed", &words.explanation),
    ] {
        for id in &found.changed {
            out.push_str(&format!("{change}\t{}\t\t\t\t\t\t\n", tsv_cell(id)));
        }
    }
    let catalog = &report.output_catalog;
    for entry in &catalog.added {
        push_output_row(
            &mut out,
            "output_added",
            &entry.name,
            None,
            Some(&entry.output),
        );
    }
    for entry in &catalog.removed {
        push_output_row(
            &mut out,
            "output_removed",
            &entry.name,
            Some(&entry.output),
            None,
        );
    }
    for entry in &catalog.changed {
        push_output_row(
            &mut out,
            "output_changed",
            &entry.name,
            Some(&entry.before),
            Some(&entry.after),
        );
    }
    out
}

fn push_output_row(
    out: &mut String,
    change: &str,
    name: &str,
    before: Option<&ExpectedOutput>,
    after: Option<&ExpectedOutput>,
) {
    let producers = |output: Option<&ExpectedOutput>| {
        output
            .and_then(|output| output.producers.as_deref())
            .map(|producers| tsv_cell(&producers_json(producers)))
            .unwrap_or_default()
    };
    let fields = match (before, after) {
        (Some(before), Some(after)) => changed_fields(before, after),
        _ => String::new(),
    };
    out.push_str(&format!(
        "{change}\t\t\t\t{}\t{}\t{}\t{fields}\n",
        tsv_cell(name),
        producers(before),
        producers(after)
    ));
}

fn push_diff_row(
    out: &mut String,
    change: &str,
    clause: &Clause,
    before: Option<&ClauseForce>,
    after: Option<&ClauseForce>,
) {
    out.push_str(&format!(
        "{change}\t{}\t{}\t{}\t\t\t\t\n",
        tsv_cell(&clause.id),
        before.map(force_name).unwrap_or(""),
        after.map(force_name).unwrap_or("")
    ));
}

fn force_name(force: &ClauseForce) -> &'static str {
    match force {
        ClauseForce::Mandatory => "mandatory",
        ClauseForce::Recommended => "recommended",
        ClauseForce::Permitted => "permitted",
        _ => "unknown",
    }
}

fn outcome_name(outcome: &BindingOutcome) -> &'static str {
    match outcome {
        BindingOutcome::Binding => "binding",
        BindingOutcome::NotBinding => "not_binding",
        BindingOutcome::Unresolved => "unresolved",
        _ => "unknown",
    }
}

fn tsv_cell(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_rejects_duplicates_and_malformed_entries() {
        assert!(parse_context(&["impact=high".into(), "impact=low".into()]).is_err());
        assert!(parse_context(&["impact".into()]).is_err());
        assert!(parse_context(&["=high".into()]).is_err());
        assert_eq!(
            parse_context(&[" impact = high ".into()]).unwrap(),
            BTreeMap::from([("impact".into(), "high".into())])
        );
    }

    #[test]
    fn tsv_cells_keep_one_record_per_line() {
        assert_eq!(tsv_cell("a\tb\nc\rd\\e"), "a\\tb\\nc\\rd\\\\e");
    }
}
