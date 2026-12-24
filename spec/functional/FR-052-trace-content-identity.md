---
id: FR-052
title: "quire trace identifies the content each claim was read from"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-004"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-077"
    type: "references"
---
# FR-052: quire trace identifies the content each claim was read from

## Description

A client review is bound to the SHA-256 of the trace output. The output therefore
has to change when the traced source changes, even where the file, line and symbol
of a claim do not.

- Each `claims.verifies`, `claims.implements` and `claims.formalizes` record of
  `quire trace --json` SHALL carry `sha256`, the lowercase hexadecimal SHA-256 of
  the bytes of the file at the record's `path`.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-052-AC-1 | `sha256` of a `verifies` record equals the SHA-256 of the file named by its `path`, and so does that of an `implements` record and of a `formalizes` record. | Test |
| FR-052-AC-2 | Changing only the body of a traced test, which leaves its file, line and symbol as they were, changes the record's `sha256` and the bytes of the JSON output. | Test |

## Dependencies

- **Upstream:** quire-rs FR-077 owns the search result shape.
- **Local boundary:** [StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md).
