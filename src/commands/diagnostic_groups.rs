//! The human form of many diagnostics and findings: a line per group and a
//! total, in place of a line each (FR-017-AC-29, AC-31).

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;

/// One diagnostic, as far as grouping reads it.
pub(super) struct Entry<'a> {
    pub reason: &'a str,
    /// The file it is about; one that names none is not grouped.
    pub path: Option<&'a str>,
    pub message: &'a str,
    /// The line it prints as when it is not grouped.
    pub line: String,
    /// The engine's remedy or next step, labelled.
    pub advice: Option<String>,
}

/// The lines to print: reasons and files in the order first met. A reason is
/// grouped when two or more of its diagnostics name a file.
#[implements("FR-017-AC-29")]
pub(super) fn group(entries: &[Entry<'_>]) -> Vec<String> {
    let mut lines = Vec::new();
    for reason in first_met(entries.iter().map(|entry| entry.reason)) {
        let of_reason = || entries.iter().filter(move |entry| entry.reason == reason);
        let named = of_reason().filter(|entry| entry.path.is_some()).count();
        if named < 2 {
            lines.extend(of_reason().map(|entry| entry.line.clone()));
            continue;
        }
        lines.extend(
            of_reason()
                .filter(|entry| entry.path.is_none())
                .map(|entry| entry.line.clone()),
        );
        let files = first_met(of_reason().filter_map(|entry| entry.path));
        for file in &files {
            let in_file = || of_reason().filter(|entry| entry.path == Some(*file));
            let count = in_file().count();
            if let Some(first) = in_file().next() {
                let clause = first_clause(first);
                lines.push(if count == 1 {
                    format!("[{reason}] {file}: 1 diagnostic: {clause}")
                } else {
                    format!("[{reason}] {file}: {count} diagnostics, first: {clause}")
                });
            }
        }
        let advice: String = first_met(of_reason().filter_map(|entry| entry.advice.as_deref()))
            .into_iter()
            .map(|advice| format!("; {advice}"))
            .collect();
        // Its remedy speaks of "the marker named in the finding", which a
        // grouped line cuts off.
        let example = of_reason()
            .find(|entry| entry.path.is_some())
            .filter(|_| reason == "trace-id-outside-marker")
            .and_then(|entry| entry.message.split_once("; "))
            .map(|(_, instruction)| format!("; for the first of them, {instruction}"))
            .unwrap_or_default();
        lines.push(format!(
            "[{reason}] total: {named} diagnostics in {} file(s){advice}{example} \
             (--all-diagnostics prints each one)",
            files.len()
        ));
    }
    lines
}

/// One row or symbol finding, as far as grouping reads it.
pub(super) struct Finding<'a> {
    pub document: &'a str,
    /// The reference kind; empty where the finding has none.
    pub reference: &'a str,
    /// The authored status or test-type value; empty where the kind has none.
    pub value: &'a str,
    /// The line it prints as when it is not grouped.
    pub line: String,
}

/// The lines for the findings of one kind: one for each document, reference
/// kind and value, in the order first met, then a total when any line stands
/// for two or more.
#[implements("FR-017-AC-31")]
pub(super) fn group_findings(kind: &str, findings: &[Finding<'_>]) -> Vec<String> {
    let mut groups: Vec<(usize, &str)> = Vec::new();
    let mut at = BTreeMap::new();
    let mut documents = BTreeSet::new();
    for finding in findings {
        documents.insert(finding.document);
        let key = (finding.document, finding.reference, finding.value);
        let index = *at.entry(key).or_insert(groups.len());
        match groups.get_mut(index) {
            Some((count, _)) => *count += 1,
            None => groups.push((1, &finding.line)),
        }
    }
    let grouped = groups.len() < findings.len();
    let mut lines: Vec<String> = groups
        .into_iter()
        .map(|(count, first)| match count {
            1 => first.to_owned(),
            _ => format!("[{kind}] {count} findings, first: {first}"),
        })
        .collect();
    if grouped {
        lines.push(format!(
            "[{kind}] total: {} findings in {} document(s) (--all-diagnostics prints each one)",
            findings.len(),
            documents.len()
        ));
    }
    lines
}

/// The message up to its first `; `, without a leading copy of the reason.
fn first_clause<'a>(entry: &Entry<'a>) -> &'a str {
    let message = entry
        .message
        .strip_prefix(entry.reason)
        .and_then(|rest| rest.strip_prefix(": "))
        .unwrap_or(entry.message);
    message.split_once("; ").map_or(message, |(head, _)| head)
}

/// Each value once, in the order first met.
fn first_met<'a>(values: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();
    values.filter(|value| seen.insert(*value)).collect()
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;

    use super::*;

    fn entry<'a>(reason: &'a str, path: Option<&'a str>, message: &'a str) -> Entry<'a> {
        Entry {
            reason,
            path,
            message,
            line: format!("[{reason}] {message}"),
            advice: Some("remedy: fix it".to_owned()),
        }
    }

    /// A diagnostic that names no file and a reason with one diagnostic print
    /// as they did; nothing is left out.
    #[trace("FR-017-AC-29")]
    #[test]
    fn only_a_reason_with_two_named_diagnostics_is_grouped() {
        let lines = group(&[
            entry("hollow", None, "metric one; detail"),
            entry("hollow", None, "metric two; detail"),
            entry("alone", Some("a.md"), "one thing; detail"),
            entry("mixed", None, "no file; detail"),
            entry("mixed", Some("b.md"), "first; detail"),
            entry("mixed", Some("b.md"), "second; detail"),
        ]);
        assert_eq!(
            lines,
            [
                "[hollow] metric one; detail",
                "[hollow] metric two; detail",
                "[alone] one thing; detail",
                "[mixed] no file; detail",
                "[mixed] b.md: 2 diagnostics, first: first",
                "[mixed] total: 2 diagnostics in 1 file(s); remedy: fix it \
                 (--all-diagnostics prints each one)",
            ]
        );
    }

    /// Findings join only when document, reference kind and value agree, and
    /// each distinct one is still named.
    #[trace("FR-017-AC-31")]
    #[test]
    fn findings_join_by_document_reference_and_value() {
        let finding =
            |document: &'static str, reference: &'static str, value: &'static str, id| Finding {
                document,
                reference,
                value,
                line: format!("{id} ({document})"),
            };
        let lines = group_findings(
            "undeclared-status",
            &[
                finding("a.md", "traces-to", "done", "TC-1"),
                finding("a.md", "traces-to", "done", "TC-2"),
                finding("a.md", "traces-to", "other", "TC-3"),
                finding("a.md", "verification", "done", "TC-4"),
                finding("b.md", "traces-to", "done", "TC-5"),
            ],
        );
        assert_eq!(
            lines,
            [
                "[undeclared-status] 2 findings, first: TC-1 (a.md)",
                "TC-3 (a.md)",
                "TC-4 (a.md)",
                "TC-5 (b.md)",
                "[undeclared-status] total: 5 findings in 2 document(s) \
                 (--all-diagnostics prints each one)",
            ]
        );
    }
}
