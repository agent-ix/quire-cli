---
id: FR-006
title: "Stdin / stdout / stderr contract"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-001"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-017"
    type: "consumes"
    cardinality: "1:1"
---

> **CR note (render removal — 2026-06-04):** The `render` row of the stream table
> and the `--data -` stdin trigger are removed (mirrors quire-rs render retirement).
> The uniform I/O contract is otherwise unchanged and applies to the
> surviving subcommands. AC-4 is rephrased onto a stdin-reading surviving subcommand.

## Description

Every subcommand SHALL adhere to a uniform stdin/stdout/stderr contract: primary
result on stdout, diagnostics on stderr, and stdin used only for the explicit
input selectors below. This guarantees clean pipelines and diagnostic
suppression.

## Behavior

Every subcommand SHALL adhere to a uniform I/O contract:

| Stream | Content |
|--------|---------|
| stdout | The **primary result** of the subcommand: JSON document (`parse`), JSON `{extraction, edges}` (`extract`), JSON contract (`schema`), looked-up section/block (`lookup`), edited document (`edit`). `validate` writes nothing to stdout. |
| stderr | All diagnostics — informational, warning, and error — in the shapes of [NFR-005](../non-functional/NFR-005-diagnostic-format.md). Free-form text is permitted only for `clap` argument-parsing errors and for the installer that `quire update` runs. |
| stdin | Used only when a positional `<DOC>` is `-` or when `quire relations --path-query -` selects the query input ([FR-050](./FR-050-relations-path-query-mode.md)). The CLI reads stdin to EOF as a single unit. |

The CLI SHALL NOT interleave diagnostics with stdout content. Stdout is either:
- The successful primary result, written as one contiguous payload, or
- Empty (in failure cases).

This guarantees that downstream pipelines (`quire parse … | jq …`, `quire extract … | grep …`) see only well-formed output on success, and `2>/dev/null` cleanly suppresses diagnostics without affecting result correctness.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-006-AC-1 | For each subcommand, a failure case produces empty stdout and non-empty stderr | Test |
| FR-006-AC-2 | For each subcommand, a success case produces non-empty stdout (except `validate`) and empty stderr (except for non-fatal advisories explicitly allowed by upstream `quire-rs` FRs) | Test |
| FR-006-AC-3 | All structured stderr diagnostics have a JSON shape of [NFR-005](../non-functional/NFR-005-diagnostic-format.md) when the `--diagnostics-format=json` flag is set (default is human-readable per upstream FR-017) | Test |
| FR-006-AC-4 | `quire parse -` reads a document from piped stdin and emits the same result as `quire parse <file>` for identical input bytes. | Test |
| FR-006-AC-5 | A **census** is a result, not a diagnostic: every human-mode summary figure a subcommand computes — coverage totals and per-document counts, the grammar-clean ratio, the criteria-extractable ratio — is written to stdout and carries no ANSI escape, while findings and warnings stay on stderr. `quire <cmd> > out.txt` therefore captures the figures a caller redirected for (CR-012) | Test |
| FR-006-AC-6 | `quire relations --path-query -` reads a query from piped stdin through EOF and gives the same result as `--path-query <file>` for identical bytes. An additional JSON object after the first is rejected. | Test |

## Dependencies

- **Upstream**: [StR-001](../stakeholder/StR-001-static-binary-hot-path.md) single-binary hot path; quire-rs [FR-017](ix://agent-ix/quire-rs/FR-017) (diagnostic format).
- **Downstream**: every subcommand (`parse`/`extract`/`validate`/`schema`/`lookup`/`edit`) honours this contract.

> **CR note (2026-10-02, PLAT-111):** Color selection and diagnostic format parsing use ix-cli-kit stream types. Auto remains stderr-terminal AND NO_COLOR unset; Always and Never retain their explicit behavior.
