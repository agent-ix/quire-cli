//! Presentation of the requirement-link findings that quire-rs FR-099 returns for
//! `quire impact --check-tags` (FR-049-AC-5).
//!
//! The engine decides what each finding is. This module only separates the four
//! kinds, shows the changed symbol and revision side the engine names and writes the reason chain
//! in words, beside the changed files that were not checked. It does not bind tags
//! or resolve specification ids.

use ix_trace_rs::implements;
use quire_rs::impact::{ImpactFinding, ImpactReport};
use serde::Serialize;
use serde_json::{json, Value};

use super::impact_coverage::{self, side_name};
use super::impact_snapshot::NotAnalysed;

/// The `tag_check` section of the machine-readable report.
#[derive(Debug, Serialize)]
pub struct TagCheck {
    /// The languages of the changed files that were checked.
    coverage: String,
    /// The changed source paths that were not checked, so that a clean result is
    /// not read as wider than it is.
    pub not_checked: Vec<NotAnalysed>,
    /// One entry per distinct finding, ordered by kind, path, id, line, symbol and
    /// side.
    entries: Vec<Value>,
    /// Whether any changed file was checked.
    #[serde(skip)]
    has_checked: bool,
}

/// The distinct kinds of requirement-link finding, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    MissingLink,
    InvalidId,
    UnverifiableId,
    NonBindingAttribute,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::MissingLink => "missing_link",
            Kind::InvalidId => "invalid_id",
            Kind::UnverifiableId => "unverifiable_id",
            Kind::NonBindingAttribute => "non_binding_attribute",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::MissingLink => "Missing link",
            Kind::InvalidId => "Invalid id",
            Kind::UnverifiableId => "Unverifiable id",
            Kind::NonBindingAttribute => "Non-binding attribute",
        }
    }
}

/// Whether an engine finding belongs to the tag check.
#[implements("FR-049-AC-5")]
pub fn is_tag_finding(finding: &ImpactFinding) -> bool {
    kind_of(finding).is_some()
}

fn kind_of(finding: &ImpactFinding) -> Option<Kind> {
    match finding {
        ImpactFinding::UnlinkedSymbol { .. } => Some(Kind::MissingLink),
        ImpactFinding::UnresolvedId { .. } => Some(Kind::InvalidId),
        ImpactFinding::UnavailableSpecification { .. } => Some(Kind::UnverifiableId),
        ImpactFinding::NonBindingMarker { .. } => Some(Kind::NonBindingAttribute),
        _ => None,
    }
}

/// The tag check of `report`, given the changed paths that were not analysed.
#[implements("FR-049-AC-5", "FR-049-AC-19", "FR-049-AC-20")]
pub fn tag_check(report: &ImpactReport, not_analysed: &[NotAnalysed]) -> TagCheck {
    let mut entries: Vec<(Kind, Value)> = Vec::new();
    for finding in &report.findings {
        if let Some(found) = entry(finding) {
            // The engine names the revision side of every symbol, so only a finding
            // it repeats exactly is shown once.
            if !entries.contains(&found) {
                entries.push(found);
            }
        }
    }
    entries.sort_by(|(a_kind, a), (b_kind, b)| {
        let key = |kind: &Kind, value: &Value| {
            (
                *kind,
                value["path"].as_str().unwrap_or_default().to_owned(),
                value["trace_id"].as_str().unwrap_or_default().to_owned(),
                value["line"].as_u64().unwrap_or_default(),
                value["symbol"].as_str().unwrap_or_default().to_owned(),
                value["side"].as_str().unwrap_or_default().to_owned(),
            )
        };
        key(a_kind, a).cmp(&key(b_kind, b))
    });
    let not_checked = impact_coverage::not_checked(report, not_analysed);
    let checked = impact_coverage::languages(report, &not_checked);
    TagCheck {
        coverage: if checked.is_empty() {
            "no changed source file".to_owned()
        } else {
            format!(
                "the changed files in {}",
                impact_coverage::describe(&checked)
            )
        },
        not_checked,
        entries: entries.into_iter().map(|(_, value)| value).collect(),
        has_checked: !checked.is_empty(),
    }
}

/// The entry for one engine finding. The changed symbol and its revision side are the
/// engine's; nothing is looked up in the source text.
fn entry(finding: &ImpactFinding) -> Option<(Kind, Value)> {
    let kind = kind_of(finding)?;
    let value = match finding {
        ImpactFinding::UnlinkedSymbol {
            path,
            symbol,
            changed_lines,
        } => json!({
            "kind": kind.name(),
            "path": path,
            "symbol": symbol,
            "lines": {"start": changed_lines.start, "end": changed_lines.end},
            "reason_chain": [
                format!("{path}#{symbol} changed on lines {}-{}", changed_lines.start, changed_lines.end),
                "the symbol has no requirement link bound by the declared implements markers".to_owned(),
            ],
        }),
        ImpactFinding::UnresolvedId {
            path,
            trace_id,
            symbol,
            side,
        } => json!({
            "kind": kind.name(),
            "path": path,
            "trace_id": trace_id,
            "symbol": symbol,
            "side": side_name(*side),
            "reason_chain": [
                format!("{path}#{symbol} ({}) names {trace_id}", side_name(*side)),
                format!("no specification artifact has the id {trace_id}"),
            ],
        }),
        ImpactFinding::UnavailableSpecification {
            path,
            trace_id,
            symbol,
            side,
        } => json!({
            "kind": kind.name(),
            "path": path,
            "trace_id": trace_id,
            "symbol": symbol,
            "side": side_name(*side),
            "reason_chain": [
                format!("{path}#{symbol} ({}) names {trace_id}", side_name(*side)),
                format!("the specification that holds {trace_id} could not be read, so the id cannot be verified"),
            ],
        }),
        ImpactFinding::NonBindingMarker {
            path,
            trace_id,
            line,
            symbol,
            side,
        } => json!({
            "kind": kind.name(),
            "path": path,
            "trace_id": trace_id,
            "symbol": symbol,
            "side": side_name(*side),
            "line": line,
            "reason_chain": [
                format!("{path} line {line} ({}) carries {trace_id} in a tag of {symbol}", side_name(*side)),
                "the tag binds no requirement link to a changed symbol (for example a path-qualified attribute or a form the declared grammar does not bind)".to_owned(),
            ],
        }),
        _ => return None,
    };
    Some((kind, value))
}

/// Writes the human-readable tag check section.
#[implements("FR-049-AC-5", "FR-049-AC-20")]
pub fn render_human(check: &TagCheck) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("Tag check scope: {}", check.coverage));
    for NotAnalysed { path, reason, .. } in &check.not_checked {
        lines.push(format!("Tag check: not checked {path}: {reason}"));
    }
    if check.entries.is_empty() {
        let verdict = match (check.not_checked.is_empty(), check.has_checked) {
            (true, true) => Some("Tag check: no findings"),
            (true, false) => Some("Tag check: no changed source file to check"),
            (false, true) => Some("Tag check: nothing found in the other changed source files"),
            (false, false) => None,
        };
        lines.extend(verdict.map(str::to_owned));
        return lines;
    }
    for entry in &check.entries {
        let text = |key: &str| entry[key].as_str().unwrap_or("<unknown>");
        let kind = match text("kind") {
            "missing_link" => Kind::MissingLink,
            "invalid_id" => Kind::InvalidId,
            "unverifiable_id" => Kind::UnverifiableId,
            "non_binding_attribute" => Kind::NonBindingAttribute,
            other => {
                lines.push(format!("Unknown tag finding kind: {other}"));
                continue;
            }
        };
        let head = match kind {
            Kind::MissingLink => format!("{}: {}#{}", kind.label(), text("path"), text("symbol")),
            Kind::InvalidId | Kind::UnverifiableId => {
                format!("{}: {} in {}", kind.label(), text("trace_id"), text("path"))
            }
            Kind::NonBindingAttribute => match entry["line"].as_u64() {
                Some(line) => format!(
                    "{}: {} at {}:{line}",
                    kind.label(),
                    text("trace_id"),
                    text("path")
                ),
                None => format!("{}: {} in {}", kind.label(), text("trace_id"), text("path")),
            },
        };
        lines.push(head);
        if kind != Kind::MissingLink {
            if let Some(symbol) = entry["symbol"].as_str() {
                let side = entry["side"].as_str().unwrap_or("<unknown>");
                lines.push(format!("  Affected changed symbol: {symbol} ({side})"));
            }
        }
        for reason in entry["reason_chain"].as_array().into_iter().flatten() {
            lines.push(format!(
                "  Because: {}",
                reason.as_str().unwrap_or("<unknown>")
            ));
        }
    }
    lines
}
