//! `quire impact` presents the source-change analysis owned by quire-rs FR-099.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use ix_trace_rs::implements;
use quire_rs::impact::{
    self, DependencyMoveInput, FileChange, ImpactInput, LineRange, SourceSnapshot,
};
use quire_rs::traceability::SourceLanguage;
#[cfg(test)]
use quire_rs::Registry;
use quire_rs::{Diagnostic, Spec};
use serde_json::Value;

use crate::commands::failure;
use crate::commands::impact_coverage;
use crate::commands::impact_dependency;
use crate::commands::impact_snapshot::{self, NotAnalysed, Revision};
use crate::commands::impact_tags::{self, is_tag_finding};
use crate::commands::Ctx;

#[derive(Debug, Parser)]
pub struct Args {
    #[arg(long, value_name = "REVISION", required = true)]
    base: String,
    #[arg(long, value_name = "REVISION", required = true)]
    head: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[arg(long, value_enum, default_value = "human")]
    format: Format,
    #[arg(long, value_name = "N")]
    caller_depth: Option<usize>,
    #[arg(long)]
    check_tags: bool,
    #[arg(long, requires = "check_tags")]
    fail_on_tag_findings: bool,
    #[arg(
        long = "dependency-move",
        num_args = 3,
        value_names = ["REPOSITORY_PATH", "OLD_REVISION", "NEW_REVISION"],
        action = clap::ArgAction::Append
    )]
    dependency_move: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Format {
    Human,
    Json,
}

#[implements("FR-049-AC-1")]
#[implements("FR-049-AC-2")]
#[implements("FR-049-AC-3")]
#[implements("FR-049-AC-4")]
#[implements("FR-049-AC-5")]
#[implements("FR-049-AC-6")]
#[implements("FR-049-AC-7")]
#[implements("FR-049-AC-8")]
#[implements("FR-049-CON-1")]
#[implements("FR-049-CON-2")]
#[implements("FR-049-CON-3")]
#[implements("FR-049-CON-4")]
#[implements("FR-049-AC-9")]
#[implements("FR-049-AC-10")]
#[implements("FR-049-AC-13")]
#[implements("FR-049-AC-18", "FR-049-AC-19", "FR-049-AC-20", "FR-049-AC-22")]
pub fn run(ctx: &Ctx, args: Args) -> Result<()> {
    let repo = std::fs::canonicalize(&args.repo)
        .with_context(|| format!("opening repository {}", args.repo.display()))
        .map_err(failure::input)?;
    if let Some(error) = std::fs::read_dir(&repo)
        .err()
        .filter(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    {
        return Err(failure::input(
            anyhow::Error::new(error)
                .context(format!("opening repository {}", args.repo.display())),
        ));
    }
    let base_id = commit(&repo, &args.base).map_err(failure::invalid)?;
    let head_id = commit(&repo, &args.head).map_err(failure::invalid)?;
    if base_id == head_id {
        return Err(failure::invalid(anyhow!(
            "base and head resolve to the same commit"
        )));
    }
    let base_revision = Revision::read(&repo, &base_id, "", false)?;
    let head_revision = Revision::read(&repo, &head_id, "", false)?;
    let difference = impact_snapshot::difference(&base_revision, &head_revision);
    let base = with_manifests(&base_revision);
    let head = with_manifests(&head_revision);
    let changes: Vec<FileChange> = difference
        .analysable
        .into_iter()
        .map(|path| {
            let before = base.files.get(&path);
            let after = head.files.get(&path);
            let (base_range, head_range) = match (before, after) {
                (Some(before), Some(after)) => line_range(before, after).unwrap_or((None, None)),
                (Some(before), None) => (Some(full_range(before)), None),
                (None, Some(after)) => (None, Some(full_range(after))),
                (None, None) => (None, None),
            };
            FileChange {
                path,
                base: base_range,
                head: head_range,
            }
        })
        .collect();
    let head_tree = head_revision.root();
    let head_tree = head_tree.as_path();
    let mut not_analysed = difference.not_analysed;
    let registry = super::coverage::load_registry_for(ctx, &[], head_tree)
        .context("loading head revision traceability model")?;
    let model = super::require_traceability_model(&registry)?;
    let spec = Spec::from_path(&head_tree.join("spec"));
    let available = available_spec_ids(&spec);
    let unavailable = unavailable_spec_ids(&spec);
    let mut report = impact::analyze(ImpactInput {
        base: Some(&base),
        head: Some(&head),
        changes: &changes,
        traceability: model,
        available_spec_ids: &available,
        unavailable_spec_ids: &unavailable,
        caller_search_depth: args.caller_depth,
    })?;
    not_analysed.extend(impact_coverage::not_analysed(&report));
    not_analysed.sort_by(|a, b| a.path.cmp(&b.path));
    let has_gaps = not_analysed.iter().any(|gap| gap.incomplete);
    report.selection_complete &= !has_gaps;
    let tag_findings = report.findings.iter().any(is_tag_finding);
    let tag_check = args
        .check_tags
        .then(|| impact_tags::tag_check(&report, &not_analysed));
    if !args.check_tags {
        report.findings.retain(|finding| !is_tag_finding(finding));
    }
    // The move analysis does not read a test in another language than Rust.
    let local_gaps = has_gaps
        || report
            .changed_files
            .iter()
            .any(|file| file.language.as_deref() != Some(SourceLanguage::Rust.as_str()));
    let dependency_moves =
        dependency_moves(&args.dependency_move, &base, &head, model, local_gaps)?;
    match args.format {
        Format::Json => {
            let mut value = serde_json::to_value(&report)?;
            if let Some(object) = value.as_object_mut() {
                object.insert("not_analysed".into(), serde_json::to_value(&not_analysed)?);
                if let Some(v) = object.remove("caller_searches") {
                    object.insert("caller_search".into(), v);
                }
                if let Some(check) = &tag_check {
                    object.insert("tag_check".into(), serde_json::to_value(check)?);
                }
                if !dependency_moves.is_empty() {
                    object.insert(
                        "dependency_moves".into(),
                        Value::Array(dependency_moves.clone()),
                    );
                }
            }
            let output = if ctx.pretty {
                serde_json::to_string_pretty(&value)?
            } else {
                serde_json::to_string(&value)?
            };
            primary!("{output}\n");
        }
        Format::Human => {
            primary_line!(
                "Impact {} -> {}\n",
                report.base_revision,
                report.head_revision
            );
            primary_line!("Selection complete: {}\n", report.selection_complete);
            primary_line!(
                "Languages analysed: {}\n",
                impact_coverage::describe(&impact_coverage::languages(&report, &not_analysed))
            );
            for symbol in &report.changed_symbols {
                primary_line!(
                    "Changed {:?} {}#{} lines {}-{}\n",
                    symbol.side,
                    symbol.path,
                    symbol.name,
                    symbol.lines.start,
                    symbol.lines.end
                );
            }
            for test in &report.selected_tests {
                primary_line!(
                    "Selected test {}#{} ({}) reasons={:?}\n",
                    test.path,
                    test.name,
                    impact_coverage::runner_filter(&test.filter),
                    test.reasons
                );
            }
            for related in &report.related_implementations {
                primary_line!(
                    "Related implementation {}#{} via {} reason={:?}\n",
                    related.path,
                    related.name,
                    related.trace_id,
                    related.reason
                );
            }
            for finding in report
                .findings
                .iter()
                .filter(|finding| !is_tag_finding(finding))
            {
                primary_line!("Finding: {:?}\n", finding);
            }
            if let Some(check) = &tag_check {
                for line in impact_tags::render_human(check) {
                    primary_line!("{line}\n");
                }
            }
            for NotAnalysed { path, reason, .. } in &not_analysed {
                primary_line!("Not analysed {path}: {reason}\n");
            }
            for unmapped in &report.unmapped_changes {
                primary_line!(
                    "Unmapped {} {:?} lines {}-{}\n",
                    unmapped.path,
                    unmapped.side,
                    unmapped.lines.start,
                    unmapped.lines.end
                );
            }
            for caller in &report.caller_searches {
                primary_line!("{}\n", impact_coverage::caller_search(caller));
            }
            for movement in &dependency_moves {
                for line in impact_dependency::render_human(movement) {
                    primary_line!("{line}\n");
                }
            }
        }
    }
    if args.fail_on_tag_findings {
        if tag_findings {
            partial_report!("requirement link findings were reported");
        }
        if tag_check.is_some_and(|check| !check.not_checked.is_empty()) {
            partial_report!("requirement links were not checked in some changed source");
        }
    }
    Ok(())
}

#[implements("FR-049-AC-5")]
fn unavailable_spec_ids(spec: &Spec) -> BTreeSet<String> {
    spec.diagnostics()
        .iter()
        .filter_map(|diagnostic| match diagnostic {
            Diagnostic::DocumentUnreadable { path, .. }
            | Diagnostic::DocumentWithoutFrontmatter { path, .. } => {
                path.file_stem()?.to_str().map(str::to_owned)
            }
            _ => None,
        })
        .collect()
}

#[implements("FR-049-AC-5")]
fn available_spec_ids(spec: &Spec) -> BTreeSet<String> {
    fn section_ids(
        document_id: &str,
        section: &quire_rs::ast::QuireSection,
        ids: &mut BTreeSet<String>,
    ) {
        let prefix = format!("{document_id}-AC-");
        if section
            .heading
            .trim()
            .eq_ignore_ascii_case("acceptance criteria")
        {
            for table in quire_rs::query::parse_tables(&section.content) {
                for row in table.rows {
                    if let Some(id) = row.first().and_then(|id| id.strip_prefix(&prefix)) {
                        if !id.is_empty() && id.chars().all(|digit| digit.is_ascii_digit()) {
                            ids.insert(format!("{prefix}{id}"));
                        }
                    }
                }
            }
        }
        for child in &section.children {
            section_ids(document_id, child, ids);
        }
    }

    let mut ids = BTreeSet::new();
    for document in spec.documents() {
        if document.id.is_empty() {
            continue;
        }
        ids.insert(document.id.clone());
        for section in &document.body().sections {
            section_ids(&document.id, section, &mut ids);
        }
    }
    ids
}

#[implements("FR-049-AC-6")]
fn dependency_moves(
    arguments: &[String],
    base: &SourceSnapshot,
    head: &SourceSnapshot,
    traceability: &quire_rs::traceability::TraceabilityModel,
    local_gaps: bool,
) -> Result<Vec<Value>> {
    let (groups, remainder) = arguments.as_chunks::<3>();
    if !remainder.is_empty() {
        return Err(anyhow!(
            "each --dependency-move needs a path and two revisions"
        ));
    }
    let mut output = Vec::new();
    for [repository, old_input_revision, new_input_revision] in groups {
        let repository_path = PathBuf::from(repository);
        let mut old = upstream_revision(&repository_path, old_input_revision);
        let mut new = upstream_revision(&repository_path, new_input_revision);
        let gaps = match (&mut old, &mut new) {
            (Some(old), Some(new)) => impact_snapshot::upstream_gaps(old, new),
            _ => Vec::new(),
        };
        let old = old.map(upstream_snapshot);
        let new = new.map(upstream_snapshot);
        let dependency = old
            .as_ref()
            .and_then(|(_, package)| package.as_deref())
            .or_else(|| new.as_ref().and_then(|(_, package)| package.as_deref()))
            .map(str::to_owned)
            .or_else(|| {
                repository_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(str::to_owned)
            })
            .ok_or_else(|| {
                anyhow!(
                    "cannot determine the dependency name for {}",
                    repository_path.display()
                )
            })?;
        let report = impact::analyze_dependency_move(DependencyMoveInput {
            dependency: &dependency,
            base,
            head,
            upstream_base: old.as_ref().map(|(snapshot, _)| snapshot),
            upstream_head: new.as_ref().map(|(snapshot, _)| snapshot),
            traceability,
        });
        let mut value = serde_json::to_value(report)?;
        if let Some(object) = value.as_object_mut() {
            if local_gaps || !gaps.is_empty() {
                object.insert("unresolved".into(), Value::Bool(true));
            }
            object.insert("not_analysed".into(), serde_json::to_value(&gaps)?);
            object.insert(
                "repository_path".into(),
                Value::String(repository_path.to_string_lossy().into_owned()),
            );
            object.insert(
                "old_input_revision".into(),
                Value::String(old_input_revision.clone()),
            );
            object.insert(
                "new_input_revision".into(),
                Value::String(new_input_revision.clone()),
            );
        }
        output.push(value);
    }
    Ok(output)
}

#[implements("FR-049-AC-6")]
fn upstream_revision(repository: &Path, revision: &str) -> Option<Revision> {
    let repository = std::fs::canonicalize(repository).ok()?;
    let revision = commit(&repository, revision).ok()?;
    let folder = git(&repository, &["rev-parse", "--show-prefix"]).ok()?;
    Revision::read(&repository, &revision, &folder, true).ok()
}

/// The snapshot of an upstream revision and the name of its root package.
#[implements("FR-049-AC-6")]
fn upstream_snapshot(revision: Revision) -> (SourceSnapshot, Option<String>) {
    let manifest = std::fs::read_to_string(revision.root().join("Cargo.toml")).ok();
    let package = manifest
        .as_deref()
        .and_then(|text| toml::from_str::<toml::Value>(text).ok())
        .and_then(|manifest| {
            manifest
                .get("package")
                .and_then(|package| package.get("name"))
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
        });
    (revision.snapshot, package)
}

#[implements("FR-049-AC-1")]
#[implements("FR-049-AC-4")]
#[implements("FR-049-CON-4")]
fn with_manifests(revision: &Revision) -> SourceSnapshot {
    let mut snapshot = revision.snapshot.clone();
    for name in ["Cargo.lock", "Cargo.toml"] {
        if let Ok(text) = std::fs::read_to_string(revision.root().join(name)) {
            snapshot.files.insert(name.to_owned(), text);
        }
    }
    snapshot
}

#[implements("FR-049-AC-1")]
fn commit(repo: &Path, revision: &str) -> Result<String> {
    git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{revision}^{{commit}}"),
        ],
    )
}

#[implements("FR-049-AC-8")]
fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .context("running local git command")?;
    if !output.status.success() {
        return Err(anyhow!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

#[implements("FR-049-AC-1")]
fn full_range(text: &str) -> LineRange {
    let n = text.lines().count().max(1);
    LineRange { start: 1, end: n }
}

#[implements("FR-049-AC-1")]
fn line_range(before: &str, after: &str) -> Option<(Option<LineRange>, Option<LineRange>)> {
    use gix_imara_diff::{Algorithm, Diff, InternedInput};
    let input = InternedInput::new(before, after);
    let diff = Diff::compute(Algorithm::Histogram, &input);
    let hunks: Vec<_> = diff.hunks().collect();
    let first = hunks.first()?;
    let last = hunks.last().unwrap_or(first);
    let range = |r: std::ops::Range<usize>| {
        (r.start < r.end).then_some(LineRange {
            start: r.start + 1,
            end: r.end,
        })
    };
    Some((
        range(first.before.start as usize..last.before.end as usize),
        range(first.after.start as usize..last.after.end as usize),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-049-AC-1")]
    fn changed_line_range_spans_first_through_last_hunk() {
        let (base, head) = line_range("a\nb\nc\nd\n", "a\nB\nc\nD\n").unwrap();
        assert_eq!(base, Some(LineRange { start: 2, end: 4 }));
        assert_eq!(head, Some(LineRange { start: 2, end: 4 }));
    }

    #[test]
    #[trace("FR-049-AC-1")]
    fn deletion_only_hunk_has_no_range_on_the_unchanged_side() {
        let (base, head) = line_range("a\nb\nc\n", "a\nc\n").unwrap();
        assert_eq!(base, Some(LineRange { start: 2, end: 2 }));
        assert_eq!(head, None);
    }

    #[test]
    #[trace("FR-049-AC-3")]
    fn missing_traceability_model_is_not_replaced_with_an_empty_model() {
        let root = tempfile::tempdir().unwrap();
        let registry = Registry::load_module(root.path()).unwrap();
        let error = super::super::require_traceability_model(&registry).unwrap_err();
        assert!(error.to_string().contains("no module in scope declares"));
    }
}
