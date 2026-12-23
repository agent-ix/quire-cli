---
id: FR-007
title: "Exit code contract"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-001"
    type: "implements"
    cardinality: "1:1"
---

## Description

The CLI SHALL use ix-cli-kit outcomes uniformly across subcommands, so callers
can branch on typed outcomes without parsing diagnostics.

## Behavior

| Code | Meaning |
| --- | --- |
| 0 | Successful completion, including help and version requests. |
| 1 | A finding: the report is complete and holds incomplete or failing records, such as strict coverage, matrix or relations gaps, a specification document a strict report could not read, an unresolved document in `properties`, a fixable reference in a `fix` dry run, or a link finding under `impact --fail-on-tag-findings`. |
| 2 | Refusal: path traversal or an explicit domain policy prevented the operation. |
| 3 | Invalid request: invalid argv, missing or incorrectly typed input paths, malformed input (input that cannot be read among it: not text, a symbolic link loop, a file name too long), unknown archetypes, unresolved selection, module load or structural validation failures, and a required external tool that is missing or not executable (`quire export`, [FR-033](./FR-033-export-errors.md)). |
| 4 | Internal failure: unexpected implementation, serialization or output I/O failure, and a failure reported by an external tool that a subcommand runs (`quire export` converter or diagram failure, [FR-033](./FR-033-export-errors.md)). A finding never uses 4. |

The CLI SHALL derive outcomes from typed errors and explicit domain verdicts,
never diagnostic text. Input permission refusals SHALL use 2; missing input
SHALL use 3; a symbolic link loop is not a traversal. Output and unclassified I/O failures SHALL use 4. A validation or
lint failure that emits diagnostics without a complete primary report SHALL
use 3. Empty strict matrix reports SHALL use 1 because the requested complete
zero-population report was emitted. While `--strict` is given, if a specification
document cannot be read, then the CLI SHALL name that document and exit with the
code AC-12 gives for the command.
Existing diagnostics and payload schemas
SHALL remain unchanged. No compatibility mapping SHALL be provided.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-007-AC-1 | Successful commands, help and version exit 0. | Test |
| FR-007-AC-2 | Path traversal and explicit policy refusals exit 2 with diagnostics. | Test |
| FR-007-AC-3 | Unknown archetypes and invalid or missing input exit 3, except that `properties` exits 1 for a document whose `type` names no archetype (AC-13). | Test |
| FR-007-AC-4 | Structural validation failures without a primary report exit 3. | Test |
| FR-007-AC-5 | Invalid argv exits 3 with clap diagnostics. | Test |
| FR-007-AC-6 | Covered invalid inputs return a classified failure without panicking. | Test |
| FR-007-AC-7 | Strict coverage and matrix reports exit 1 for incomplete or failing records while emitting the complete requested payload. | Test |
| FR-007-AC-8 | A failed output write exits 4; typed classification is independent of human diagnostic wording. | Test |
| FR-007-AC-9 | A converter failure of `quire export` (including a failed Mermaid diagram render) exits 4 and a missing converter (including `mmdr`) exits 3, as FR-033 defines. | Test |
| FR-007-AC-10 | A named input that is not UTF-8, or is a directory where a file is read, or has a file where its path needs a directory, or is a symbolic link loop, or has a file name too long for the file system, exits 3 in every command that takes it. | Test |
| FR-007-AC-11 | A finding in a complete report exits 1: `coverage --strict`, `matrix --strict`, `properties`, a `fix` dry run and `impact --fail-on-tag-findings`. | Test |
| FR-007-AC-12 | With `--strict`, a specification document that is not UTF-8, has no read permission or has malformed frontmatter is named: `coverage`, `matrix` and `relations` write their report and exit 1; `validate` and `validate --okf` exit 2 for no read permission and 3 for the other two. A symbolically linked specification document is read, or is named and exits as an unreadable one does (1 from a report, 3 from `validate`) | Test |
| FR-007-AC-13 | `properties` over a document whose `type` names no archetype writes its payload, names the document and exits 1 | Test |

> CR-001 (2026-10-02, PLAT-111): Peter explicitly approved the shared
> outcomes in this workspace. Domain policy remains downstream; this replaces
> the former generic user-error code and clap's default argv code.

## Dependencies

- **Upstream**: [StR-001](../stakeholder/StR-001-static-binary-hot-path.md) single-binary hot path.
- **Downstream**: every subcommand and [FR-006](./FR-006-io-contract.md) I/O contract rely on these exit codes.
