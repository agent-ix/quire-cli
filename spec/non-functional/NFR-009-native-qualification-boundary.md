---
id: NFR-009
title: "Native qualification boundary"
type: NFR
quality_attribute: maintainability
relationships:
  - target: "ix://agent-ix/quire-cli/FR-025"
    type: "constrains"
---

# NFR-009: Native qualification boundary

## Statement

The repository SHALL implement and qualify FR-025 with
locked dependency resolution, typed input models, canonical `ix-trace-rs`
bindings, and no shell-spawned qualification logic.

## Scope

- Applies to the qualification scripts, the runner of the real-converter export
  tests, the release report, duplicated inline benchmark parsing, their Rust callers, and their
  local Make orchestration.
- Excludes product CLI semantics, quire-rs parsing, hosted workflow redesign,
  Quire profile grammar, fixture data, and the npm distribution launcher.

## Rationale

Repository-specific assurance policy belongs with the repository, but one
native typed owner is required to prevent shell, Python, and Rust copies from
silently diverging. A real syntax parser prevents another ad hoc lexer from
becoming an unreviewed language implementation.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|--------|--------|-----------|--------|
| Executable Python or shell qualification files outside fixture data | 0 | 0 | Static inventory |
| Shell processes spawned by Rust qualification tests | 0 | 0 | Process/static audit |
| Implemented FR-025 criteria lacking canonical `ix-trace-rs` bindings | 0 | 0 | Traceability audit |
| Hosted CI runs dispatched by this slice | 0 | 0 | Withdrawn |

## Verification

Local qualification SHALL run sequentially with at most two Cargo build jobs:
format checking, strict all-target/all-feature Clippy, locked tests, strict
rustdoc, dependency license/advisory gates, and Quire validation of changed
specification artifacts. The implementation SHALL NOT dispatch hosted CI.

## Dependencies

- **Upstream:** [FR-025](../functional/FR-025-rust-qualification-tooling.md)
  defines the owned behaviors.
