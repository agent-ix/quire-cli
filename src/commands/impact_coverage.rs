//! What the engine analysed in the changed files, and what it did not
//! (FR-049-AC-4).
//!
//! The engine decides which languages it covers and gives each changed file a
//! status. This module puts those statuses in words.

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use quire_rs::impact::{
    CallerSearch, CallerSearchStatus, FileAnalysis, FileAnalysisStatus, ImpactFinding,
    ImpactReport, RevisionSide, TagRelation, TestFilter,
};

use super::impact_snapshot::NotAnalysed;

/// The changed files that the engine did not analyse in full, with the reason of
/// each revision side.
#[implements("FR-049-AC-4", "FR-049-AC-9")]
pub fn not_analysed(report: &ImpactReport) -> Vec<NotAnalysed> {
    gaps(report, |file| status_reason(report, file))
}

/// The changed source paths that were not checked for requirement links: those of
/// `not_analysed`, and the files with tags that the engine did not read.
#[implements("FR-049-AC-20")]
pub fn not_checked(report: &ImpactReport, not_analysed: &[NotAnalysed]) -> Vec<NotAnalysed> {
    let mut paths: Vec<NotAnalysed> = not_analysed
        .iter()
        .filter(|gap| gap.changed_source)
        .cloned()
        .collect();
    let known: BTreeSet<String> = paths.iter().map(|gap| gap.path.clone()).collect();
    paths.extend(
        gaps(report, unread_tags_reason)
            .into_iter()
            .filter(|gap| !known.contains(&gap.path)),
    );
    paths.sort_by(|a, b| a.path.cmp(&b.path));
    paths
}

/// The number of changed files the engine read in each language, without the
/// paths of `except`.
#[implements("FR-049-AC-4")]
pub fn languages<'a>(report: &'a ImpactReport, except: &[NotAnalysed]) -> BTreeMap<&'a str, usize> {
    let mut paths: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for file in &report.changed_files {
        if let Some(language) = &file.language {
            if !except.iter().any(|gap| gap.path == file.path) {
                paths.entry(language).or_default().insert(&file.path);
            }
        }
    }
    paths
        .into_iter()
        .map(|(language, paths)| (language, paths.len()))
        .collect()
}

/// `languages` as text, such as `c (1 file), rust (2 files)`, or `none`.
#[implements("FR-049-AC-4")]
pub fn describe(languages: &BTreeMap<&str, usize>) -> String {
    if languages.is_empty() {
        return "none".to_owned();
    }
    let described: Vec<String> = languages
        .iter()
        .map(|(language, files)| {
            let noun = if *files == 1 { "file" } else { "files" };
            format!("{language} ({files} {noun})")
        })
        .collect();
    described.join(", ")
}

/// How to run one selected test, naming the runner of its language.
#[implements("FR-049-AC-18")]
pub fn runner_filter(filter: &TestFilter) -> String {
    match filter {
        TestFilter::RustTestName(name) => format!("Rust test name: {name}"),
        TestFilter::PytestNodeId(id) => format!("pytest node id: {id}"),
        TestFilter::TitlePattern(pattern) => format!("vitest or jest -t: {pattern}"),
        TestFilter::GoogleTestName(name) => format!("--gtest_filter={name}"),
        TestFilter::Inexpressible => "no filter selects this test: run the whole file".to_owned(),
    }
}

/// One caller search of the human report.
#[implements("FR-049-AC-21")]
pub fn caller_search(search: &CallerSearch) -> String {
    match search.status {
        CallerSearchStatus::Searched => format!("Caller search: {search:?}"),
        CallerSearchStatus::LanguageNotSearched => format!(
            "Caller search {}#{}: not searched, callers are followed in Rust source only",
            search.changed_path, search.changed_symbol
        ),
    }
}

/// One entry for each path with at least one `reason`, in path order.
fn gaps(
    report: &ImpactReport,
    reason: impl Fn(&FileAnalysis) -> Option<String>,
) -> Vec<NotAnalysed> {
    let mut reasons: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for file in &report.changed_files {
        if let Some(reason) = reason(file) {
            let of_path = reasons.entry(&file.path).or_default();
            if !of_path.contains(&reason) {
                of_path.push(reason);
            }
        }
    }
    reasons
        .into_iter()
        .map(|(path, reasons)| NotAnalysed::changed_source(path.to_owned(), reasons.join("; ")))
        .collect()
}

fn status_reason(report: &ImpactReport, file: &FileAnalysis) -> Option<String> {
    let side = side_name(file.side);
    let language = file.language.as_deref();
    match file.status {
        FileAnalysisStatus::Analyzed => None,
        FileAnalysisStatus::UncoveredLanguage => Some(match language {
            Some(language) => format!("impact analysis does not cover {language} source"),
            None => "impact analysis does not read this kind of source file".to_owned(),
        }),
        FileAnalysisStatus::LanguageNotInBuild => Some(format!(
            "this build cannot read {} source",
            language.unwrap_or("its")
        )),
        FileAnalysisStatus::SourceNotSupplied => {
            Some(format!("its source is missing in the {side} revision"))
        }
        FileAnalysisStatus::Unreadable => Some(format!(
            "extraction failed in the {side} revision{}",
            details(report, file)
        )),
        FileAnalysisStatus::PartlyAnalyzed => Some(format!(
            "only a part was read in the {side} revision{}",
            details(report, file)
        )),
    }
}

/// What the engine says about the part of `file` it did not read.
fn details(report: &ImpactReport, file: &FileAnalysis) -> String {
    let reasons: Vec<&str> = report
        .findings
        .iter()
        .filter_map(|finding| match finding {
            ImpactFinding::ExtractionUnavailable { path, side, reason }
                if *path == file.path && *side == file.side =>
            {
                Some(reason.as_str())
            }
            _ => None,
        })
        .collect();
    if reasons.is_empty() {
        String::new()
    } else {
        format!(": {}", reasons.join("; "))
    }
}

fn unread_tags_reason(file: &FileAnalysis) -> Option<String> {
    let relations: Vec<&str> = file
        .unread_tags
        .iter()
        .map(|relation| match relation {
            TagRelation::Verifies => "verifies",
            TagRelation::Implements => "implements",
        })
        .collect();
    (!relations.is_empty()).then(|| {
        format!(
            "the traceability model declares no {} tag form for {}",
            relations.join(" and no "),
            file.language.as_deref().unwrap_or("its language")
        )
    })
}

/// The name of a revision side as shown.
pub fn side_name(side: RevisionSide) -> &'static str {
    match side {
        RevisionSide::Base => "base",
        RevisionSide::Head => "head",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    fn report(files: Vec<FileAnalysis>) -> ImpactReport {
        ImpactReport {
            base_revision: "base".into(),
            head_revision: "head".into(),
            changed_files: files,
            changed_symbols: Vec::new(),
            unmapped_changes: Vec::new(),
            selected_tests: Vec::new(),
            related_implementations: Vec::new(),
            caller_searches: Vec::new(),
            selection_complete: false,
            findings: Vec::new(),
        }
    }

    fn file(side: RevisionSide, status: FileAnalysisStatus) -> FileAnalysis {
        FileAnalysis {
            path: "src/a.c".into(),
            side,
            language: Some("c".into()),
            status,
            unread_tags: Vec::new(),
        }
    }

    // The shipped build has every extractor, so no run of it gives these two.
    #[test]
    #[trace("FR-049-AC-4", "FR-049-AC-20")]
    fn a_file_without_extractor_or_source_is_neither_analysed_nor_checked() {
        for (status, expected) in [
            (
                FileAnalysisStatus::LanguageNotInBuild,
                "this build cannot read c source",
            ),
            (
                FileAnalysisStatus::SourceNotSupplied,
                "its source is missing in the head revision",
            ),
        ] {
            let report = report(vec![file(RevisionSide::Head, status)]);
            let gaps = not_analysed(&report);
            assert_eq!(gaps.len(), 1, "{status:?}");
            assert_eq!(gaps[0].reason, expected);
            assert_eq!(not_checked(&report, &gaps).len(), 1, "{status:?}");
            assert!(languages(&report, &gaps).is_empty(), "{status:?}");
        }
    }

    #[test]
    #[trace("FR-049-AC-4")]
    fn a_file_analysed_on_one_side_only_is_not_analysed() {
        let mut head = file(RevisionSide::Head, FileAnalysisStatus::Unreadable);
        let base = file(RevisionSide::Base, FileAnalysisStatus::Analyzed);
        let mut report = report(vec![base, head.clone()]);
        report.findings = vec![ImpactFinding::ExtractionUnavailable {
            path: "src/a.c".into(),
            side: RevisionSide::Head,
            reason: "syntax error".into(),
        }];
        let gaps = not_analysed(&report);
        assert_eq!(
            gaps[0].reason,
            "extraction failed in the head revision: syntax error"
        );
        assert!(languages(&report, &gaps).is_empty());

        head.status = FileAnalysisStatus::Analyzed;
        report.changed_files[1] = head;
        assert!(not_analysed(&report).is_empty());
        assert_eq!(describe(&languages(&report, &[])), "c (1 file)");
    }
}
