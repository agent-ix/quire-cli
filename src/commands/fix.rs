//! `quire fix [<DIR>] [--scope <DIR>] [--write]`
//!
//! Surfaces and (with `--write`) applies quire-rs unlinked-reference
//! suggestions (upstream FR-039, ADR 0007): bare artifact-id tokens in a
//! bundle's prose that should be internal relative-path links. All
//! detection, classification, and suggested-link construction live in
//! quire-rs; this command resolves the bundle root, applies path-safety
//! (FR-005), surfaces findings, and — under `--write` — splices the
//! engine-provided suggestions over their byte spans (StR-004 thin
//! boundary: no markdown parsing or detection logic here).

use ix_trace_rs::implements;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Parser;

use quire_cli::diagnostics::{Class, Condition, Finding};
use quire_cli::io;
use quire_cli::safety;
use quire_rs::{unlinked_references, Spec, UnlinkedFix, UnlinkedReason, UnlinkedReference};

use super::{failure, Ctx};

#[derive(Parser, Debug)]
pub struct Args {
    /// Bundle root directory to scan. Defaults to `<scope>/spec` — the
    /// document root — when omitted (quire-rs FR-050 two-roots, CR-045).
    #[arg(value_name = "DIR")]
    pub directory: Option<String>,

    /// Repository root whose `spec/` is the bundle root when no positional
    /// DIR is given.
    #[arg(long, value_name = "DIR", default_value = ".")]
    pub scope: String,

    /// Apply the auto-fixable suggestions in place. Default is a dry-run
    /// that only reports what it would do.
    #[arg(long)]
    pub write: bool,
}

#[implements("FR-015-AC-1")]
#[implements("FR-015-AC-2")]
#[implements("FR-015-AC-3")]
#[implements("FR-015-AC-4")]
#[implements("FR-015-AC-5")]
#[implements("FR-015-AC-6")]
#[implements("FR-051-AC-2")]
#[implements("FR-051-AC-7")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    // An explicit positional DIR is honored as given; the default derives
    // the document root from --scope (CR-045) — never the scope itself.
    let root = match &args.directory {
        Some(raw) => safety::validate_dir_path("directory", raw)
            .with_context(|| format!("validating bundle root '{raw}'"))?,
        None => {
            let scope = safety::validate_dir_path("--scope", &args.scope)
                .with_context(|| format!("validating --scope '{}'", args.scope))?;
            super::spec_root_of(&scope)?
        }
    };

    let spec = Spec::from_path(&root);
    let findings = unlinked_references(&spec);

    // Warn-only findings are advisory: surfaced in both dry-run and
    // --write, never applied, never affect the exit code.
    for f in &findings {
        if let UnlinkedFix::WarnOnly { reason } = &f.fix {
            let (code, why) = match reason {
                UnlinkedReason::Unresolved => (
                    Condition::UnresolvedReference,
                    "unresolved — if cross-repo, add an ix:// reference manually",
                ),
                UnlinkedReason::Ambiguous => (
                    Condition::AmbiguousReference,
                    "ambiguous — resolves to more than one artifact",
                ),
            };
            Finding::warning(
                Class::ValidationWarning.code(code.as_str()),
                &format!("{}: {} ({why})", f.path.display(), f.token),
            )
            .emit(ctx.diagnostics);
        }
    }

    let auto: Vec<&UnlinkedReference> = findings
        .iter()
        .filter(|f| matches!(f.fix, UnlinkedFix::AutoFix { .. }))
        .collect();

    if !args.write {
        for f in &auto {
            if let UnlinkedFix::AutoFix { suggested_link } = &f.fix {
                Finding::error(
                    Condition::UnlinkedReference,
                    &format!(
                        "would-fix: {}: {} -> {suggested_link}",
                        f.path.display(),
                        f.token
                    ),
                )
                .emit(ctx.diagnostics);
            }
        }
        if !auto.is_empty() {
            partial_report!(
                "{} unlinked reference(s) can be auto-fixed; re-run with --write",
                auto.len()
            );
        }
        return Ok(());
    }

    // --write: group fixes by file and splice each file's spans in
    // descending start order so earlier offsets stay valid.
    let mut by_file: BTreeMap<PathBuf, Vec<&UnlinkedReference>> = BTreeMap::new();
    for f in &auto {
        by_file.entry(f.path.clone()).or_default().push(f);
    }
    let paths: Vec<PathBuf> = by_file.keys().cloned().collect();
    for (index, (path, fixes)) in by_file.into_iter().enumerate() {
        let applied = fix_file(&path, fixes).with_context(|| {
            format!(
                "written before the failure: {}; not written: {}",
                list(&paths[..index]),
                list(&paths[index..])
            )
        })?;
        Finding::error(
            Condition::Fixed,
            &format!("fixed {applied} reference(s) in {}", path.display()),
        )
        .emit(ctx.diagnostics);
    }
    Ok(())
}

fn list(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return "none".to_string();
    }
    let paths: Vec<String> = paths.iter().map(|p| format!("'{}'", p.display())).collect();
    paths.join(", ")
}

/// Splice one file's suggestions into it and return how many were applied.
fn fix_file(path: &Path, mut fixes: Vec<&UnlinkedReference>) -> anyhow::Result<usize> {
    let mut text = std::fs::read_to_string(path)
        .map_err(|error| failure::input(error.into()))
        .with_context(|| format!("reading '{}'", path.display()))?;
    // Apply spans high-to-low so earlier offsets stay valid. Defensively
    // skip any fix whose span overlaps one already applied — overlapping
    // spans (e.g. two ids in one code span) would otherwise corrupt the
    // splice. The engine (FR-039) already avoids emitting these; this is
    // belt-and-suspenders.
    fixes.sort_by_key(|f| std::cmp::Reverse(f.byte_span.start));
    let mut applied = 0usize;
    let mut min_applied_start = usize::MAX;
    for f in &fixes {
        if let UnlinkedFix::AutoFix { suggested_link } = &f.fix {
            if f.byte_span.end > min_applied_start {
                continue; // overlaps an already-applied span
            }
            text.replace_range(f.byte_span.clone(), suggested_link);
            min_applied_start = f.byte_span.start;
            applied += 1;
        }
    }
    io::write_file(path, text.as_bytes())
        .with_context(|| format!("writing '{}'", path.display()))?;
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    fn reference(byte_span: std::ops::Range<usize>, link: &str) -> UnlinkedReference {
        UnlinkedReference {
            path: PathBuf::new(),
            source: "FR-001".to_string(),
            token: String::new(),
            byte_span,
            fix: UnlinkedFix::AutoFix {
                suggested_link: link.to_string(),
            },
        }
    }

    #[trace("FR-015-AC-2")]
    #[test]
    fn adjacent_spans_are_both_applied_and_an_overlapping_one_is_skipped() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "abcdef").expect("write");
        let fixes = [
            reference(1..3, "X"),
            reference(2..4, "Y"),
            reference(4..6, "Z"),
        ];

        let applied = fix_file(&path, fixes.iter().collect()).expect("fix");

        assert_eq!(applied, 2);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "abYZ");
    }
}
