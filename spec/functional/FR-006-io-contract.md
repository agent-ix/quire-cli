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
| stderr | All diagnostics — informational, warning, and error — emitted in the structured format defined by `quire-rs` FR-017. Free-form text is permitted only for `clap` argument-parsing errors. |
| stdin | Used only when a positional `<DOC>` is `-` or when `quire relations --path-query -` selects the query input ([FR-050](./FR-050-relations-path-query-mode.md)). The CLI reads stdin to EOF as a single unit. |

The CLI SHALL NOT interleave diagnostics with stdout content. Stdout is either:
- The successful primary result, written as one contiguous payload, or
- Empty (in failure cases).

This guarantees that downstream pipelines (`quire parse … | jq …`, `quire extract … | grep …`) see only well-formed output on success, and `2>/dev/null` cleanly suppresses diagnostics without affecting result correctness.

### The names in a JSON record

Under `--diagnostics-format json` each record has a `kind`, the class of record, and
a `code`, the stable name of the condition it reports. A consumer selects on these
and reads neither out of `message`. The CLI names only the conditions it finds
itself. Every other code is the engine's own value, passed on unchanged, so there is
no second list to keep in step.

These kinds report one condition each, so the kind is also the code:

| Kind | Condition |
|---|---|
| `MissingDocumentRoot` | `<scope>/spec` does not exist |
| `ModuleLoadFailure` | a module did not load |
| `SymbolExtraction` | a source file or glob that symbol extraction could not fully read |
| `SymbolTable` | the totals of `quire symbols` |
| `CoverageProjection` | findings that severity `off` removed from the coverage report |
| `UnbackedRow` | a matrix row that no symbol backs |
| `StatusLie` | a row whose status claims a backing it does not have |
| `NoSymbolRow` | a row whose verification method mints no source symbol |
| `UndeclaredStatus` | a row status outside the declared vocabulary |
| `UntrackedSymbol` | a symbol whose trace id matches no declared row |
| `UnmatchedTraceTag` | a trace tag outside the declared trace grammar |
| `DesignGap` | a required design relation that is not covered |
| `DroppedRelation` | a declared relation that the loader dropped |
| `UnlinkedReference` | an artifact id in prose that `quire fix --write` can link |
| `Fixed` | references that `quire fix --write` linked |
| `LeanTraceManifestMissing` | the file `--lean-traces` names does not exist |
| `TraceCitationsExcluded` | citations that `--exclude-path` removed |
| `TraceConfidence` | trace records that a line scanner found |

These kinds cover many conditions, and the code says which:

| Kind | Code |
|---|---|
| `ValidationError` | the `code` of the engine finding (quire-rs FR-032-AC-14, FR-057-AC-12); `frontmatter` where the CLI finds no usable `type` |
| `ValidationWarning` | the same; `UnresolvedReference` or `AmbiguousReference` from `quire fix` |
| `LintError` | the id of the module's lint rule |
| `LintWarning` | the id of the module's lint rule |
| `CoverageDiagnostic` | the engine's coverage reason, such as `uncatalogued-verification-method` |
| `MatrixDiagnostic` | the engine's coverage reason |
| `Suspicion` | the engine's suspicion kind |
| `Diagnostic` | `DefaultModuleInstall` or `DefaultModuleInstallFailure`, about the install of the default modules |
| `QuireError` | the outcome that sets the exit status ([FR-007](./FR-007-exit-codes.md)): `partial`, `refused`, `invalid` or `internal` |

A `semantic.*` diagnostic of `quire extract --semantic` has its code as its kind too.
An engine diagnostic, such as a dangling reference, has the kind and the code that
quire-rs FR-013 gives it. The record of a failed path query also has the engine's
`subject` and `candidates` ([FR-050](./FR-050-relations-path-query-mode.md)).

A record is a `warning` when what it reports is advisory, and an `error` when it
refuses the request or names work that is not done. A suspicion and an engine
coverage diagnostic are advisory in every command that writes them, also where
`--strict` fails the command because of one.

`archetype`, `declaration` and `row_id` say what a finding is about: the archetype
whose contract failed, the name the module gives the failed declaration, and the id of
the table row or criterion. A record has each one only where the engine or the CLI
holds the value.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-006-AC-1 | For each subcommand, a failure case produces empty stdout and non-empty stderr | Test |
| FR-006-AC-2 | For each subcommand, a success case produces non-empty stdout (except `validate`) and empty stderr (except for non-fatal advisories explicitly allowed by upstream `quire-rs` FRs) | Test |
| FR-006-AC-3 | All structured stderr diagnostics are valid `quire-rs::Diagnostic` JSON when the `--diagnostics-format=json` flag is set (default is human-readable per upstream FR-017) | Test |
| FR-006-AC-4 | `quire parse -` reads a document from piped stdin and emits the same result as `quire parse <file>` for identical input bytes. | Test |
| FR-006-AC-5 | A **census** is a result, not a diagnostic: every human-mode summary figure a subcommand computes — coverage totals and per-document counts, the grammar-clean ratio, the criteria-extractable ratio — is written to stdout and carries no ANSI escape, while findings and warnings stay on stderr. `quire <cmd> > out.txt` therefore captures the figures a caller redirected for (CR-012) | Test |
| FR-006-AC-6 | `quire relations --path-query -` reads a query from piped stdin through EOF and gives the same result as `--path-query <file>` for identical bytes. An additional JSON object after the first is rejected. | Test |
| FR-006-AC-7 | (PLAT-2193) Every JSON diagnostic record has a non-empty `code`, taken from the engine value or from the CLI's one definition of its own names, never from message text. Only the module that holds this definition builds a record, and it cannot build one without a code; no other module writes to stderr. The record of a failed path query is built there too. The existing fields are unchanged. | Test |
| FR-006-AC-8 | (PLAT-2193) The `severity` of a record is the severity its engine finding or lint rule has: an advisory such as `semantic.unused-import` or a `warning` lint finding is a `warning`, not an `error`. `CoverageDiagnostic`, `MatrixDiagnostic` and `Suspicion` records are warnings. Severity does not change an exit status. | Test |
| FR-006-AC-9 | (PLAT-2193) Every kind and code the CLI defines itself is in the tables of this requirement. | Test |
| FR-006-AC-10 | (PLAT-1368) The JSON record of a validation finding carries `archetype`, `declaration` and `row_id` where the engine finding has them, with the same meaning for one document and for a bundle, whether or not the finding has a line. A member the finding does not have is absent. A coverage record of a matrix row carries the `declaration` and `row_id` of the row. | Test |

## Dependencies

- **Upstream**: [StR-001](../stakeholder/StR-001-static-binary-hot-path.md) single-binary hot path; quire-rs [FR-017](ix://agent-ix/quire-rs/FR-017) (diagnostic format).
- **Downstream**: every subcommand (`parse`/`extract`/`validate`/`schema`/`lookup`/`edit`) honours this contract.

> **CR note (2026-10-02, PLAT-111):** Color selection and diagnostic format parsing use ix-cli-kit stream types. Auto remains stderr-terminal AND NO_COLOR unset; Always and Never retain their explicit behavior.
