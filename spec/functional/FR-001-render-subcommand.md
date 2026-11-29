---
id: FR-001
title: "quire render subcommand"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/usecase/US-001"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-001"
    type: "consumes"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-002"
    type: "consumes"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-014"
    type: "consumes"
    cardinality: "1:1"
---

> **RETIRED (render removal — 2026-06-04):** The render path is **removed** from
> `quire-rs` (no backward-compatibility layer — mirrors quire-rs [FR-001](ix://agent-ix/quire-rs/FR-001) retirement).
> There is no `render`/`render_by_name` engine API and no `render`
> subcommand in `quire-cli`. Artifacts are authored as markdown directly (via the
> `/specify` flow) and checked structurally by `validate` ([FR-004](./FR-004-validate-subcommand.md) →
> quire-rs `validate_document`/FR-032). This document is kept for history and
> traceability only; its acceptance criteria are dropped from the required-coverage
> tally (ids retained, immutable). The retirement is recorded in `spec.md` §2bis.
> New work does not target this FR.

## Description

The CLI SHALL expose a `render` subcommand wrapping the (now-retired) `quire-rs`
render path. The behavioral surface is retained below for history and
traceability; new work does not target this FR.

## Behavior

The CLI SHALL expose a `render` subcommand with the following surface:

```
quire render <ARCHETYPE> --module <PATH> --data <FILE|->  [--out <PATH>]
```

Required arguments:
- `<ARCHETYPE>` — positional, archetype name as known to the loaded `Registry` (e.g. `FR`, `NFR`, `ADR`).
- `--module <PATH>` — filesystem path to a directory containing a Filament Module conformant to `filament-core/FR-035` (manifest + templates + schemas).
- `--data <FILE|->` — path to a JSON file containing the render context, or `-` to read from stdin.

Optional:
- `--out <PATH>` — write rendered output to PATH instead of stdout. PATH MUST NOT contain `..`.

Behavior:
1. Argument parsing via `clap` derive. `--help` lists all flags. `--version` prints the crate version.
2. Path-safety check (per **[FR-005](./FR-005-path-safety.md)**) on `--module`, `--data` (when not `-`), and `--out`.
3. Load the module: `quire_rs::Registry::load_from(module_path)` (consumer of upstream [FR-014](./FR-014-validate-okf-bundle.md)). Module load errors are propagated per **[FR-007](./FR-007-exit-codes.md)**.
4. Look up the archetype by name. Unknown archetype → exit 1 with `UnknownArchetype` diagnostic.
5. Read context JSON (from file or stdin), deserialize as `serde_json::Value`.
6. Dispatch to `quire_rs::render_by_name(&registry, archetype, &data)` (consumer of upstream FR-001 + [FR-002](./FR-002-parse-subcommand.md)).
7. On success: write rendered markdown to stdout or `--out` PATH.
8. On error: write structured diagnostic(s) to stderr per upstream FR-017, exit 1.

The CLI SHALL NOT implement rendering or schema validation logic — the call delegates entirely to `quire-rs`.

## Acceptance Criteria

These acceptance criteria are RETIRED (render removal — 2026-06-04); ids are
retained and immutable, but they are dropped from the required-coverage tally.

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-001-AC-1 | Withdrawn: the `quire render` command was removed, so there is no ISO FR render output to compare with `minijinja-cli` (id not reused). | Withdrawn |
| FR-001-AC-2 | Withdrawn: the `quire render` command was removed, so there is no `--data -` stdin render context (id not reused). | Withdrawn |
| FR-001-AC-3 | Withdrawn: the `quire render` command was removed, so there is no unknown-archetype render refusal (id not reused). | Withdrawn |
| FR-001-AC-4 | Withdrawn: the `quire render` command was removed, so there is no schema validation of a render context (id not reused). | Withdrawn |
| FR-001-AC-5 | Withdrawn: the `quire render` command was removed, so there is no `--out` render output (id not reused). | Withdrawn |
| FR-001-AC-6 | Withdrawn: the `quire render` command was removed, so there is no ISO archetype render parity to demonstrate (id not reused). | Withdrawn |

## Dependencies

- **Upstream**: [US-001](../usecase/US-001-agent-renders-fr.md) agent renders FR; quire-rs [FR-001](ix://agent-ix/quire-rs/FR-001), [FR-002](./FR-002-parse-subcommand.md), [FR-014](./FR-014-validate-okf-bundle.md) (render APIs, retired).
- **Downstream**: none — the render path is removed; this FR is kept for history only.
