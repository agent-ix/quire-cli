//! Presentation of the requirement-link findings that quire-rs FR-099 returns for
//! `quire impact --check-tags` (FR-049-AC-5).
//!
//! The engine decides what each finding is. This module only separates the four
//! kinds, names the changed symbol a finding concerns and writes the reason chain
//! in words. It does not bind attributes or resolve specification ids.

use ix_trace_rs::implements;
use quire_rs::impact::{ChangedSymbol, ImpactFinding, ImpactReport, RevisionSide, SourceSnapshot};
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

/// The `tag_check` section of the machine-readable report: one entry per finding,
/// ordered by kind, path, id and line.
#[implements("FR-049-AC-5")]
pub fn tag_check(report: &ImpactReport, head: &SourceSnapshot) -> Value {
    let mut entries: Vec<(Kind, Value)> = report
        .findings
        .iter()
        .filter_map(|finding| entry(finding, &report.changed_symbols, head))
        .collect();
    entries.sort_by(|(a_kind, a), (b_kind, b)| {
        let key = |kind: &Kind, value: &Value| {
            (
                *kind,
                value["path"].as_str().unwrap_or_default().to_owned(),
                value["trace_id"].as_str().unwrap_or_default().to_owned(),
                value["line"].as_u64().unwrap_or_default(),
                value["symbol"].as_str().unwrap_or_default().to_owned(),
            )
        };
        key(a_kind, a).cmp(&key(b_kind, b))
    });
    json!({
        "coverage": COVERAGE,
        "entries": entries.into_iter().map(|(_, value)| value).collect::<Vec<_>>(),
    })
}

fn entry(
    finding: &ImpactFinding,
    changed: &[ChangedSymbol],
    head: &SourceSnapshot,
) -> Option<(Kind, Value)> {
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
        ImpactFinding::UnresolvedId { path, trace_id } => {
            let place = locate(head, changed, path, trace_id, None);
            with_place(
                json!({
                    "kind": kind.name(),
                    "path": path,
                    "trace_id": trace_id,
                    "reason_chain": [
                        format!("{path} names {trace_id}"),
                        format!("no specification artifact has the id {trace_id}"),
                    ],
                }),
                place,
            )
        }
        ImpactFinding::UnavailableSpecification { path, trace_id } => {
            let place = locate(head, changed, path, trace_id, None);
            with_place(
                json!({
                    "kind": kind.name(),
                    "path": path,
                    "trace_id": trace_id,
                    "reason_chain": [
                        format!("{path} names {trace_id}"),
                        format!("the specification that holds {trace_id} could not be read, so the id cannot be verified"),
                    ],
                }),
                place,
            )
        }
        ImpactFinding::NonBindingMarker {
            path,
            trace_id,
            line,
        } => {
            let place = locate(head, changed, path, trace_id, Some(*line));
            let mut value = with_place(
                json!({
                    "kind": kind.name(),
                    "path": path,
                    "trace_id": trace_id,
                    "reason_chain": [
                        format!("{path} line {line} carries {trace_id} in an attribute"),
                        "the attribute binds no implementation relation to a changed symbol (for example a path-qualified attribute or one the declared grammar does not bind)".to_owned(),
                    ],
                }),
                place,
            );
            value["line"] = json!(line);
            value
        }
        _ => return None,
    };
    Some((kind, value))
}

/// Adds the located symbol and source line, when found.
fn with_place(mut value: Value, place: Option<Place>) -> Value {
    if let Some(place) = place {
        value["line"] = json!(place.line);
        value["source_line"] = json!(place.source_line);
        if let Some(symbol) = place.symbol {
            value["symbol"] = json!(symbol);
        }
    }
    value
}

struct Place {
    line: usize,
    source_line: String,
    symbol: Option<String>,
}

/// Finds the head-side source line that names `trace_id` (the engine's `line` when
/// it gave one) and the changed head symbol that contains it or starts next.
fn locate(
    head: &SourceSnapshot,
    changed: &[ChangedSymbol],
    path: &str,
    trace_id: &str,
    engine_line: Option<usize>,
) -> Option<Place> {
    let text = head.files.get(path)?;
    let mut symbols: Vec<&ChangedSymbol> = changed
        .iter()
        .filter(|symbol| symbol.side == RevisionSide::Head && symbol.path == path)
        .collect();
    symbols.sort_by_key(|symbol| (symbol.lines.start, symbol.name.clone()));
    let symbol_at = |line: usize| {
        symbols
            .iter()
            .find(|symbol| symbol.lines.start <= line && line <= symbol.lines.end)
            .or_else(|| symbols.iter().find(|symbol| symbol.lines.start >= line))
            .map(|symbol| symbol.name.clone())
    };
    let quoted = format!("\"{trace_id}\"");
    let candidates = text
        .lines()
        .enumerate()
        .map(|(index, text)| (index + 1, text))
        .filter(|(line, text)| match engine_line {
            Some(wanted) => *line == wanted,
            None => text.contains(&quoted) || text.contains(trace_id),
        });
    let mut first = None;
    for (line, source) in candidates {
        let symbol = symbol_at(line);
        let place = Place {
            line,
            source_line: source.trim().to_owned(),
            symbol,
        };
        if place.symbol.is_some() {
            return Some(place);
        }
        first.get_or_insert(place);
    }
    first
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
            _ => Kind::NonBindingAttribute,
        };
        let head = match kind {
            Kind::MissingLink => format!("{}: {}#{}", kind.label(), text("path"), text("symbol")),
            Kind::InvalidId | Kind::UnverifiableId => {
                format!("{}: {} in {}", kind.label(), text("trace_id"), text("path"))
            }
            Kind::NonBindingAttribute => format!(
                "{}: {} at {}:{}",
                kind.label(),
                text("trace_id"),
                text("path"),
                entry["line"]
            ),
        };
        lines.push(head);
        if kind != Kind::MissingLink {
            if let Some(symbol) = entry["symbol"].as_str() {
                lines.push(format!("  Affected changed symbol: {symbol}"));
            }
            if let Some(source) = entry["source_line"].as_str() {
                lines.push(format!("  Source: {source}"));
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
