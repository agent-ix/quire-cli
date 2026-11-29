// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Read the configured self-test list against the normal suite's sources.
//!
//! Included by `build.rs`, which embeds the result, and by
//! `tests/cli_selftest.rs`, which asserts the refusals.

use std::collections::BTreeSet;

/// One configured test of the normal suite.
#[derive(Debug, PartialEq, Eq)]
pub struct ListedTest {
    /// The integration test target (`tests/<target>.rs`).
    pub target: String,
    /// The test function name; unique across the list.
    pub id: String,
    /// The acceptance criteria its `#[trace(...)]` attribute names.
    pub criteria: Vec<String>,
}

/// Parse `<target> <test>` lines, reading each target's source with `source`.
///
/// A malformed line, a missing or untraced test, a traced id that is not an
/// acceptance criterion, a repeated test name and an empty list are errors.
pub fn listed_tests(
    list: &str,
    source: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<ListedTest>, String> {
    let mut tests = Vec::new();
    let mut names = BTreeSet::new();
    for line in list.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (target, id) = line
            .split_once(' ')
            .ok_or_else(|| format!("self-test line {line:?} is not `<target> <test>`"))?;
        let criteria = traced_criteria(&source(target)?, id)
            .ok_or_else(|| format!("no traced test {id} in {target}"))?;
        if let Some(other) = criteria.iter().find(|c| !c.contains("-AC-")) {
            return Err(format!(
                "self-test {id} traces {other}, which is not an acceptance criterion"
            ));
        }
        if !names.insert(id.to_owned()) {
            return Err(format!("self-test {id} is listed twice"));
        }
        tests.push(ListedTest {
            target: target.to_owned(),
            id: id.to_owned(),
            criteria,
        });
    }
    if tests.is_empty() {
        return Err("the self-test list names no test".to_owned());
    }
    Ok(tests)
}

/// The ids traced by the top-level `#[test]` function `name`, read from the
/// attributes and comments directly above it.
fn traced_criteria(source: &str, name: &str) -> Option<Vec<String>> {
    let lines = source.lines().collect::<Vec<_>>();
    let signature = format!("fn {name}(");
    let at = lines.iter().position(|line| line.starts_with(&signature))?;
    // Walk back to the end of the previous item.
    let start = lines[..at]
        .iter()
        .rposition(|line| {
            let line = line.trim();
            !line.starts_with("//")
                && (line.is_empty() || line.ends_with('}') || line.ends_with(';'))
        })
        .map_or(0, |end| end + 1);
    let attributes = lines[start..at]
        .iter()
        .filter(|line| !line.trim_start().starts_with("//"))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    if !attributes.contains("#[test]") {
        return None;
    }
    let criteria = attributes
        .split("#[trace(")
        .skip(1)
        .filter_map(|rest| rest.split_once(")]"))
        .flat_map(|(ids, _)| ids.split(','))
        .map(|id| id.trim().trim_matches('"').to_owned())
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    (!criteria.is_empty()).then_some(criteria)
}
