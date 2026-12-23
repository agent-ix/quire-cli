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
| 1 | A finding: the report is complete and holds incomplete or failing records, such as strict coverage or matrix gaps, an unresolved document in `properties`, a fixable reference in a `fix` dry run, or a link finding under `impact --fail-on-tag-findings`. |
| 2 | Refusal: path traversal or an explicit domain policy prevented the operation. |
| 3 | Invalid request: invalid argv, missing or incorrectly typed input paths, malformed input (input that cannot be read as text among it), unknown archetypes, unresolved selection, module load or structural validation failures, and a required external tool that is missing or not executable (`quire export`, [FR-033](./FR-033-export-errors.md)). |
| 4 | Internal failure: unexpected implementation, serialization or output I/O failure, and a failure reported by an external tool that a subcommand runs (`quire export` converter or diagram failure, [FR-033](./FR-033-export-errors.md)). A finding never uses 4. |

The CLI SHALL derive outcomes from typed errors and explicit domain verdicts,
never diagnostic text. Input permission refusals SHALL use 2; missing input
SHALL use 3. Output and unclassified I/O failures SHALL use 4. A validation or
lint failure that emits diagnostics without a complete primary report SHALL
use 3. Empty strict matrix reports SHALL use 1 because the requested complete
zero-population report was emitted. Existing diagnostics and payload schemas
SHALL remain unchanged. No compatibility mapping SHALL be provided.

A write to stdout or stderr that fails SHALL exit 4 whatever the command found, so
that a caller never takes a cut report for a whole one. A pipe whose reader has gone
is such a failure: `quire coverage | head` exits 4 when `head` ends before the report
does, which a shell shows with `pipefail`. Two losses are outside this rule, because no
write reports them, and the command exits as if the output had arrived:

- a stdout or stderr that was closed before the start (`>&-`). The Rust runtime opens
  `/dev/null` in its place before `main`, which looks like a caller's own `>/dev/null`;
- an error that a file system reports only when the file is closed, which happens after
  the program has ended.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-007-AC-1 | Successful commands, help and version exit 0. | Test |
| FR-007-AC-2 | Path traversal and explicit policy refusals exit 2 with diagnostics. | Test |
| FR-007-AC-3 | Unknown archetypes and invalid or missing input exit 3. | Test |
| FR-007-AC-4 | Structural validation failures without a primary report exit 3. | Test |
| FR-007-AC-5 | Invalid argv exits 3 with clap diagnostics. | Test |
| FR-007-AC-6 | Covered invalid inputs return a classified failure without panicking. | Test |
| FR-007-AC-7 | Strict coverage and matrix reports exit 1 for incomplete or failing records while emitting the complete requested payload. | Test |
| FR-007-AC-8 | A failed output write exits 4; typed classification is independent of human diagnostic wording. | Test |
| FR-007-AC-9 | A converter failure of `quire export` (including a failed Mermaid diagram render) exits 4 and a missing converter (including `mmdr`) exits 3, as FR-033 defines. | Test |
| FR-007-AC-10 | A named input that is not UTF-8, or is a directory where a file is read, exits 3 in every command that takes it. | Test |
| FR-007-AC-11 | A finding in a complete report exits 1: `coverage --strict`, `matrix --strict`, `properties`, a `fix` dry run and `impact --fail-on-tag-findings`. | Test |
| FR-007-AC-12 | (PLAT-2340) A failed write to stdout or to stderr, a full device and a pipe whose reader is gone alike, exits 4 without a panic, also when both fail and no diagnostic can be shown, and whatever status the command would have had. | Test |

> CR-001 (2026-10-02, PLAT-111): Peter explicitly approved the shared
> outcomes in this workspace. Domain policy remains downstream; this replaces
> the former generic user-error code and clap's default argv code.

## Dependencies

- **Upstream**: [StR-001](../stakeholder/StR-001-static-binary-hot-path.md) single-binary hot path.
- **Downstream**: every subcommand and [FR-006](./FR-006-io-contract.md) I/O contract rely on these exit codes.
