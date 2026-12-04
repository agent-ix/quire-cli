//! Presentation of the requirement-link findings that quire-rs FR-099 returns for
//! `quire impact --check-tags` (FR-049-AC-5).
//!
//! The engine decides what each finding is. This module only separates the four
//! kinds, shows the changed symbol and revision side the engine names and writes the reason chain
//! in words. It does not bind attributes or resolve specification ids.

use ix_trace_rs::implements;
use quire_rs::impact::{ImpactFinding, ImpactReport, RevisionSide};
use serde_json::{json, Value};

/// What the tag check covers, shown so a clean result is not read as wider than it is.
pub const COVERAGE: &str = "Rust sources only; changes to other languages are reported as unsupported findings and are not tag-checked";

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

/// The `tag_check` section of the machine-readable report: one entry per distinct
/// finding, ordered by kind, path, id, line, symbol and side.
#[implements("FR-049-AC-5")]
pub fn tag_check(report: &ImpactReport) -> Value {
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
    json!({
        "coverage": COVERAGE,
        "entries": entries.into_iter().map(|(_, value)| value).collect::<Vec<_>>(),
    })
}

/// The name of a revision side as shown.
fn side_name(side: RevisionSide) -> &'static str {
    match side {
        RevisionSide::Base => "base",
        RevisionSide::Head => "head",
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
                format!("{path} line {line} ({}) carries {trace_id} in an attribute of {symbol}", side_name(*side)),
                "the attribute binds no implementation relation to a changed symbol (for example a path-qualified attribute or one the declared grammar does not bind)".to_owned(),
            ],
        }),
        _ => return None,
    };
    Some((kind, value))
}

/// Writes the human-readable tag check section.
#[implements("FR-049-AC-5")]
pub fn render_human(check: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("Tag check scope: {COVERAGE}"));
    let entries = check["entries"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if entries.is_empty() {
        lines.push("Tag check: no findings".to_owned());
        return lines;
    }
    for entry in entries {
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
