---
id: FR-002
title: "quire parse subcommand"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/usecase/US-002"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-005"
    type: "consumes"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-006"
    type: "consumes"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-008"
    type: "consumes"
    cardinality: "1:1"
---

## Description

The CLI SHALL expose a `parse` subcommand that reads a markdown document and
emits its parsed `QuireDocument` as JSON on stdout, delegating all parsing to
`quire-rs`. The behavioral surface is specified below.

## Behavior

The CLI SHALL expose a `parse` subcommand with the following surface:

```
quire parse <DOC|->
```

Required arguments:
- `<DOC|->` — positional, path to a `.md` file or `-` to read from stdin.

Behavior:
1. `<DOC>` may hold `..` ([FR-005](./FR-005-path-safety.md)).
2. Read full document into memory.
3. Dispatch to `quire_rs::parse_document(text)`.
4. Serialize the resulting `QuireDocument` as compact JSON (one line) on stdout.
5. Non-fatal parse diagnostics (e.g. malformed frontmatter, fallback applied per upstream [FR-006](./FR-006-io-contract.md)) are written to stderr; stdout remains valid JSON.

Output schema MUST be stable across patch releases and SHOULD mirror the public `QuireDocument` Rust type field-for-field.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-002-AC-1 | `quire parse some-doc.md \| jq '.frontmatter.id'` returns the document's `id` field for an artifact with `id: FR-035` in frontmatter | Test |
| FR-002-AC-2 | `cat some-doc.md \| quire parse -` produces identical output to `quire parse some-doc.md` | Test |
| FR-002-AC-3 | A document with malformed frontmatter still produces parseable JSON on stdout; stderr contains a non-fatal diagnostic naming the frontmatter line | Test |
| FR-002-AC-4 | Stdout for an empty document is a valid `QuireDocument` JSON with empty `sections[]` | Test |
| FR-002-AC-5 | The byte offsets in the JSON output match the byte slices `quire_rs::parse_document` produces in-process (round-trip fixture test) | Test |
| FR-002-AC-6 | For a frontmatter key that one mapping gives twice, at the top level or nested, `parse` exits 0, writes the document JSON with the last value, and names on stderr the file, the key and both lines. A document without a repeated key writes no such diagnostic. | Test |

## Dependencies

- **Upstream**: [US-002](../usecase/US-002-human-parses-existing-artifact.md) human parses doc; quire-rs [FR-005](ix://agent-ix/quire-rs/FR-005), [FR-006](./FR-006-io-contract.md), [FR-008](./FR-008-json-output-encoding.md) (parsing APIs).
- **Downstream**: [FR-008](./FR-008-json-output-encoding.md) JSON output encoding.
