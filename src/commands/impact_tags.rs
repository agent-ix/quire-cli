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

/// The `tag_check` section of the machine-readable report: one entry per distinct
/// finding, ordered by kind, path, id and line.
#[implements("FR-049-AC-5")]
pub fn tag_check(report: &ImpactReport, head: &SourceSnapshot) -> Value {
    let mut entries: Vec<(Kind, Value)> = Vec::new();
    for finding in &report.findings {
        for found in entry(finding, &report.changed_symbols, head) {
            // The engine reports both revision sides, so identical entries are shown once.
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
            )
        };
        key(a_kind, a).cmp(&key(b_kind, b))
    });
    json!({
        "coverage": COVERAGE,
        "entries": entries.into_iter().map(|(_, value)| value).collect::<Vec<_>>(),
    })
}

/// The entries for one engine finding. An id named by several changed symbols gives
/// one entry per symbol rather than a silent pick of the first.
fn entry(
    finding: &ImpactFinding,
    changed: &[ChangedSymbol],
    head: &SourceSnapshot,
) -> Vec<(Kind, Value)> {
    let Some(kind) = kind_of(finding) else {
        return Vec::new();
    };
    let with_kind = |value: Value| (kind, value);
    match finding {
        ImpactFinding::UnlinkedSymbol {
            path,
            symbol,
            changed_lines,
        } => vec![with_kind(json!({
            "kind": kind.name(),
            "path": path,
            "symbol": symbol,
            "lines": {"start": changed_lines.start, "end": changed_lines.end},
            "reason_chain": [
                format!("{path}#{symbol} changed on lines {}-{}", changed_lines.start, changed_lines.end),
                "the symbol has no requirement link bound by the declared implements markers".to_owned(),
            ],
        }))],
        ImpactFinding::UnresolvedId { path, trace_id } => {
            let base = json!({
                "kind": kind.name(),
                "path": path,
                "trace_id": trace_id,
                "reason_chain": [
                    format!("{path} names {trace_id}"),
                    format!("no specification artifact has the id {trace_id}"),
                ],
            });
            places_for_id(head, changed, path, trace_id)
                .into_iter()
                .map(|place| with_kind(with_place(base.clone(), place)))
                .collect()
        }
        ImpactFinding::UnavailableSpecification { path, trace_id } => {
            let base = json!({
                "kind": kind.name(),
                "path": path,
                "trace_id": trace_id,
                "reason_chain": [
                    format!("{path} names {trace_id}"),
                    format!("the specification that holds {trace_id} could not be read, so the id cannot be verified"),
                ],
            });
            places_for_id(head, changed, path, trace_id)
                .into_iter()
                .map(|place| with_kind(with_place(base.clone(), place)))
                .collect()
        }
        ImpactFinding::NonBindingMarker {
            path,
            trace_id,
            line,
        } => {
            let place = locate_marker(head, changed, path, trace_id, *line);
            let value = json!({
                "kind": kind.name(),
                "path": path,
                "trace_id": trace_id,
                "reason_chain": [
                    match &place {
                        Some(place) => format!("{path} line {} carries {trace_id} in an attribute", place.line),
                        None => format!("{path} carries {trace_id} in an attribute"),
                    },
                    "the attribute binds no implementation relation to a changed symbol (for example a path-qualified attribute or one the declared grammar does not bind)".to_owned(),
                ],
            });
            vec![with_kind(with_place(value, place))]
        }
        _ => Vec::new(),
    }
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

/// Changed head symbols on `path`, ordered by position and name.
fn head_symbols<'a>(changed: &'a [ChangedSymbol], path: &str) -> Vec<&'a ChangedSymbol> {
    let mut symbols: Vec<&ChangedSymbol> = changed
        .iter()
        .filter(|symbol| symbol.side == RevisionSide::Head && symbol.path == path)
        .collect();
    symbols.sort_by_key(|symbol| (symbol.lines.start, symbol.name.clone()));
    symbols
}

/// The first line of the attribute and comment block directly above `symbol`.
fn block_start(lines: &[&str], symbol: &ChangedSymbol) -> usize {
    let mut start = symbol.lines.start.max(1);
    while start > 1 {
        let above = lines.get(start - 2).map(|line| line.trim()).unwrap_or("");
        if above.starts_with("#[") || above.starts_with("//") {
            start -= 1;
        } else {
            break;
        }
    }
    start
}

/// Whether `source` names `trace_id` as a whole quoted id.
fn names_id(source: &str, trace_id: &str) -> bool {
    source.contains(&format!("\"{trace_id}\""))
}

fn place_at(lines: &[&str], line: usize, symbol: Option<&ChangedSymbol>) -> Place {
    Place {
        line,
        source_line: lines[line - 1].trim().to_owned(),
        symbol: symbol.map(|symbol| symbol.name.clone()),
    }
}

/// The lines of `symbol`, with its attribute block, that name `trace_id`.
fn id_lines(lines: &[&str], symbol: &ChangedSymbol, trace_id: &str) -> Vec<usize> {
    let end = symbol.lines.end.min(lines.len());
    (block_start(lines, symbol)..=end)
        .filter(|line| *line >= 1 && names_id(lines[line - 1], trace_id))
        .collect()
}

/// Places for an id the engine could not resolve or verify. The changed head
/// symbols whose bound ids contain it are the answer, one place each; only when
/// no symbol binds it is the head text searched for a single whole-id mention.
fn places_for_id(
    head: &SourceSnapshot,
    changed: &[ChangedSymbol],
    path: &str,
    trace_id: &str,
) -> Vec<Option<Place>> {
    let Some(text) = head.files.get(path) else {
        return vec![None];
    };
    let lines: Vec<&str> = text.lines().collect();
    let bound: Vec<&ChangedSymbol> = head_symbols(changed, path)
        .into_iter()
        .filter(|symbol| symbol.implemented_ids.iter().any(|id| id == trace_id))
        .collect();
    if !bound.is_empty() {
        return bound
            .into_iter()
            .map(|symbol| {
                let line = id_lines(&lines, symbol, trace_id)
                    .first()
                    .copied()
                    .unwrap_or_else(|| symbol.lines.start.max(1));
                (line <= lines.len()).then(|| place_at(&lines, line, Some(symbol)))
            })
            .collect();
    }
    let mentions: Vec<usize> = (1..=lines.len())
        .filter(|line| names_id(lines[line - 1], trace_id))
        .collect();
    match mentions.as_slice() {
        [line] => {
            let symbol = head_symbols(changed, path)
                .into_iter()
                .find(|symbol| id_lines(&lines, symbol, trace_id).contains(line));
            vec![Some(place_at(&lines, *line, symbol))]
        }
        _ => vec![None],
    }
}

/// Places a non-binding attribute in the head file. The engine reports markers on
/// both revision sides without saying which, so its line is used only when the head
/// text at that line is an attribute naming the id; otherwise the head is searched
/// for a single such attribute inside a changed symbol. No place is invented.
fn locate_marker(
    head: &SourceSnapshot,
    changed: &[ChangedSymbol],
    path: &str,
    trace_id: &str,
    engine_line: usize,
) -> Option<Place> {
    let text = head.files.get(path)?;
    let lines: Vec<&str> = text.lines().collect();
    let symbols = head_symbols(changed, path);
    let is_marker = |line: usize| {
        line >= 1 && line <= lines.len() && {
            let source = lines[line - 1].trim();
            source.starts_with("#[") && names_id(source, trace_id)
        }
    };
    let owner = |line: usize| {
        symbols
            .iter()
            .find(|symbol| id_lines(&lines, symbol, trace_id).contains(&line))
            .copied()
    };
    if is_marker(engine_line) {
        return Some(place_at(&lines, engine_line, owner(engine_line)));
    }
    let candidates: Vec<(usize, &ChangedSymbol)> = (1..=lines.len())
        .filter(|line| is_marker(*line))
        .filter_map(|line| owner(line).map(|symbol| (line, symbol)))
        .collect();
    match candidates.as_slice() {
        [(line, symbol)] => Some(place_at(&lines, *line, Some(symbol))),
        _ => None,
    }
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
