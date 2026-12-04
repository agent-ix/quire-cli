//! Presentation of the dependency-version-move results that quire-rs FR-099 returns for
//! `quire impact --dependency-move` (FR-049-AC-6).
//!
//! The engine decides which upstream files and items changed, which local symbols refer
//! to them and which tests are reached. This module only adds the runner filter to each
//! selected test and writes the result as text, one block per selected test.

use std::collections::BTreeMap;

use ix_trace_rs::implements;
use serde_json::Value;

/// Names every selected test of one dependency move with the filter a Rust test runner takes.
///
/// The engine names a test by its qualified symbol, which is also the substring the runner
/// matches, so the filter is that name.
#[implements("FR-049-AC-6")]
pub fn add_filters(movement: &mut Value) {
    let Some(tests) = movement
        .get_mut("selected_tests")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for test in tests {
        let filter = test["test_symbol"].clone();
        if let Some(object) = test.as_object_mut() {
            object.insert("filter".into(), filter);
        }
    }
}

/// The note printed after every dependency move: a short list is not a claim about the rest.
pub const NOT_LISTED: &str =
    "  Tests that are not listed are not shown to be unaffected; the engine only lists tests it reached.";

/// Human-readable lines for one dependency move.
#[implements("FR-049-AC-6")]
pub fn render_human(movement: &Value) -> Vec<String> {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or("<unresolved>").to_owned();
    let old = text(movement, "old_revision");
    let new = text(movement, "new_revision");
    let mut lines = vec![
        format!(
            "Dependency move {} {} -> {}",
            text(movement, "dependency"),
            old,
            new
        ),
        format!(
            "  Upstream repository: {} ({} -> {})",
            text(movement, "repository_path"),
            text(movement, "old_input_revision"),
            text(movement, "new_input_revision")
        ),
    ];
    for unavailable in movement["unavailable_upstream"]
        .as_array()
        .into_iter()
        .flatten()
    {
        lines.push(format!(
            "  Unavailable upstream: {}",
            unavailable.as_str().unwrap_or("<unknown>")
        ));
    }
    if movement["unresolved"] == true {
        lines.push(
            "  Dependency move result is unresolved: an empty selection does not mean no impact"
                .to_owned(),
        );
    }
    for change in movement["upstream_changes"]
        .as_array()
        .into_iter()
        .flatten()
    {
        lines.push(format!(
            "  Upstream change {} items={:?}",
            text(change, "path"),
            items(change)
        ));
    }
    for reference in movement["local_references"]
        .as_array()
        .into_iter()
        .flatten()
    {
        lines.push(format!(
            "  Local reference {}#{} upstream_path={} upstream_reference={}",
            text(reference, "path"),
            text(reference, "symbol"),
            text(reference, "upstream_path"),
            text(reference, "upstream_reference")
        ));
    }
    // One block per test: its filter once, then each way the move reaches it.
    let mut tests: BTreeMap<(String, String), Vec<&Value>> = BTreeMap::new();
    for selected in movement["selected_tests"].as_array().into_iter().flatten() {
        tests
            .entry((text(selected, "test_path"), text(selected, "test_symbol")))
            .or_default()
            .push(selected);
    }
    for ((path, symbol), reasons) in tests {
        lines.push(format!("  Selected test filter={symbol} ({path})"));
        for reason in reasons {
            let call_path = reason["call_path"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" > ");
            lines.push(format!(
                "    Reason: {old} -> {new} | upstream {} item {} | local {}#{} | call path {call_path}",
                text(reason, "upstream_path"),
                text(reason, "upstream_item"),
                text(reason, "local_path"),
                text(reason, "local_symbol"),
            ));
        }
    }
    for unmatched in movement["uncovered"].as_array().into_iter().flatten() {
        lines.push(format!(
            "  Unmatched upstream change {} items={:?} (no local reference found)",
            text(unmatched, "path"),
            items(unmatched)
        ));
    }
    lines.push(NOT_LISTED.to_owned());
    lines
}

fn items(change: &Value) -> Vec<&str> {
    change["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}
