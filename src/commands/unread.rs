//! Name what a report was computed without, and say whether a strict run may
//! pass over it (FR-017-AC-27, FR-026-AC-18, FR-030-AC-31). The engine decides
//! what was not read; this module only renders its lists.

use std::collections::BTreeSet;

use ix_cli_kit::streams::{DiagnosticFields, Record};
use ix_trace_rs::implements;
use quire_rs::evidence::{strict_decision, StrictCause, WaiverPolicy};
use quire_rs::{CoverageReport, UnreadInput, UnreadReason};

use super::Ctx;

/// One stderr record for each document and source file of the two lists.
#[implements("FR-017-AC-27", "FR-026-AC-18", "FR-030-AC-31")]
pub(super) fn emit(ctx: &Ctx, documents: &[UnreadInput], sources: &[UnreadInput]) {
    for unread in documents.iter().chain(sources) {
        let member = unread
            .repo
            .as_ref()
            .map(|repo| format!("{repo}: "))
            .unwrap_or_default();
        let message = format!("not read: {member}{}: {}", unread.path, unread.message);
        Record::error("UnreadInput", &message)
            .with_fields(DiagnosticFields {
                reason: Some(unread.reason.as_str()),
                path: Some(&unread.path),
                ..Default::default()
            })
            .emit(ctx.diagnostics);
    }
}

/// Add one member's documents whose criteria were not read to a joined report's
/// list. Only the member's coverage report lists them (FR-017-AC-37).
#[implements("FR-017-AC-37", "FR-030-AC-32")]
pub(super) fn add_criteria_not_read(
    documents: &mut Vec<UnreadInput>,
    report: &CoverageReport,
    repo: Option<&str>,
) {
    documents.extend(
        report
            .unread_documents
            .iter()
            .filter(|unread| unread.reason == UnreadReason::CriteriaNotRead)
            .map(|unread| UnreadInput {
                repo: repo.map(str::to_owned),
                ..unread.clone()
            }),
    );
}

/// The engine's strict causes that say a coverage report left input out,
/// named for a person.
#[implements("FR-017-AC-27", "FR-026-AC-18", "FR-030-AC-31")]
pub(super) fn left_out(report: &CoverageReport) -> BTreeSet<&'static str> {
    strict_decision(report, &[], WaiverPolicy::Reject)
        .err()
        .into_iter()
        .flat_map(|rejection| rejection.inherited)
        .filter_map(|cause| match cause {
            StrictCause::UnreadRows => Some("criteria rows that are in no count"),
            StrictCause::RepeatedRowIds => Some("criterion ids given on two rows"),
            StrictCause::RepeatedDocumentIds => Some("requirement numbers given to two documents"),
            StrictCause::RepeatedFrontmatterKeys => Some(REPEATED_KEYS),
            StrictCause::UnreadDocuments => Some("documents that were not read"),
            StrictCause::UnreadSources => Some("source files that were not read"),
            // Verdicts on what was read, not input left out.
            StrictCause::ZeroTargets
            | StrictCause::UnbackedRows
            | StrictCause::ContradictedStatus => None,
        })
        .collect()
}

/// The cause that a repeated frontmatter key gives.
pub(super) const REPEATED_KEYS: &str = "repeated frontmatter keys";

/// The causes as one line of a strict failure.
pub(super) fn describe(causes: &BTreeSet<&str>) -> String {
    causes.iter().copied().collect::<Vec<_>>().join(", ")
}
