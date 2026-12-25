---
id: FR-009
title: "Archetype Schema Subcommand"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-029"
    type: "consumes"
    cardinality: "1:1"
---

> **CR note (asserts-based contract — render removal, 2026-06-04):** Upstream
> FR-029 was recast by ADR 0004: with render templates (the files a renderer filled
> from variables) removed, there are no render-template variables. The input
> contract is now derived from `frontmatter_schema_ref` + the `body_extraction`
> **asserts** (FR-033) — the structure an author fills and that `validate_document`
> (FR-032) checks. This FR's wording is revised from "render-template variables /
> required-section-to-variable mapping" to "asserts → required structure" (the
> authoring template and example contract, where an authoring template is the
> starting file an author edits, not a render template). The contract is still
> derived from the loaded module (manifest + schema), never inferred from rendered
> markdown.

## Description

The CLI SHALL expose a `schema` subcommand that emits an archetype's input
contract — frontmatter JSON Schema plus the `body_extraction` asserts — as
deterministic JSON on stdout, so LLM authoring agents and CI tools can see the
same structure `validate_document` enforces. The behavioral surface is specified
below.

## Behavior

The CLI SHALL expose a `schema` subcommand:

```bash
quire schema <ARCHETYPE> --module <PATH>
```

The command SHALL load the module registry, resolve `<ARCHETYPE>`, and write the archetype input contract from upstream FR-029 to stdout as deterministic JSON. The output SHALL include the frontmatter JSON Schema and the `body_extraction` asserts (the required headings, table columns, and id-patterns the author must fill, per FR-033) — i.e. the required-structure contract that `validate_document` (FR-032) enforces, **not** any template-variable list.

`schema` SHALL NOT render an artifact and SHALL NOT write files. It is intended for LLM authoring agents and CI tools that need the same input contract quire will enforce.

Unknown archetypes SHALL exit 3 with `UnknownArchetype` diagnostics on stderr. An archetype the loader rejected SHALL instead exit 3 with the recorded load reason and path on stderr, naming the cause. Other commands' module-load behavior is unchanged by this requirement. Successful output SHALL follow the stream rules in [FR-006](./FR-006-io-contract.md).

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-009-AC-1 | `quire schema FR --module $ISO` exits 0 and emits JSON containing the FR frontmatter schema and the FR `body_extraction` asserts (required headings / columns) | Test |
| FR-009-AC-2 | The emitted JSON describes, per required section, the asserts that `validate_document` will enforce (heading presence/level, table columns, id-patterns) — the asserts-based input contract, with no template-variable list | Test |
| FR-009-AC-3 | `quire schema NONEXISTENT --module $ISO` exits 3 with `UnknownArchetype` on stderr and empty stdout | Test |
| FR-009-AC-4 | Repeated `quire schema FR --module $ISO` calls produce byte-identical stdout | Test |
| FR-009-AC-5 | The command performs module and path-safety checks equivalent to `validate` ([FR-005](./FR-005-path-safety.md)) | Test |
| FR-009-AC-6 | When the requested archetype was rejected at load (its manifest declaration is refused, for example an unknown key in the `semantic:` block, or a `frontmatter_schema_ref` naming a missing file), `quire schema <ARCHETYPE>` exits 3 with stderr `module load failed: <reason> (<manifest or file path>)`, not `UnknownArchetype`; this holds whether the module's other archetypes load or none do. An archetype absent from the module with no recorded load failure still reports `UnknownArchetype`. Stdout is empty | Test |

## Dependencies

- **Upstream**: quire-rs [FR-029](ix://agent-ix/quire-rs/FR-029) (archetype input contract); [FR-005](./FR-005-path-safety.md) path-safety.
- **Downstream**: LLM authoring agents and CI tools that consume the contract.
