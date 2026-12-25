---
id: FR-003
title: "quire extract subcommand"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/usecase/US-004"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-011"
    type: "consumes"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-015"
    type: "consumes"
    cardinality: "1:1"
---

> **CR note (`type` discriminator rename, 2026-06-16):** OKF adoption renamed the
> archetype discriminator frontmatter key from `artifact_type` to `type`. Step 4
> below and FR-003-AC-2 now read `type`. The implementation reads it via
> `quire_rs::concept_type(&parsed)`.

> **CR note (extract diagnostic consistency, 2026-06-16):** `quire extract` on a
> document with **no `type`** now emits the same `[frontmatter]`-reason
> `ValidationError`-shaped diagnostic on stderr (then exits 3) that `validate`
> emits, instead of a generic anyhow error — aligning extract's vocabulary with
> `validate` ([FR-004](./FR-004-validate-subcommand.md) / [FR-014](./FR-014-validate-okf-bundle.md) §B base-concept contract). See FR-003-AC-5. Verified
> by `tests/cli_okf.rs::okf_untyped_document_is_error` for the shared `[frontmatter]`
> vocabulary.

> **CR note (sugar-field harvesting retired, 2026-08-20):** FR-003-AC-3 required
> `extract` to harvest frontmatter *sugar fields* (`dependencies:`,
> `supersedes:`, …) into typed edges. **No engine ever implemented this.**
> `quire_rs::harvest_edges` (`src/corpus/resolve.rs`) reads exactly two sources —
> the frontmatter `relationships:` array and `ix://` links in the body — and
> `dependencies` appears nowhere in the quire-rs sources. The concept dates to
> the FR-001 render era retired under spec.md §2bis. AC-3 and its trace
> are therefore **retired**, not deferred: nothing regressed, and the matrix row
> claiming ✅ was reporting evidence that never existed
> (agent-ix/quire-cli#43). Harvesting sugar fields remains a legitimate feature
> request against quire-rs `harvest_edges`; it would arrive as a new AC with a
> new trace, never by reviving this one.

## Description

The CLI SHALL expose an `extract` subcommand that parses a markdown document,
runs the module's body-extraction DSL, and emits the extraction result plus
harvested cross-reference edges as JSON on stdout, delegating all extraction to
`quire-rs`. The behavioral surface is specified below.

## Behavior

The CLI SHALL expose an `extract` subcommand:

```
quire extract <DOC|-> --module <PATH>
```

Required:
- `<DOC|->` — positional, `.md` path or `-` for stdin.
- `--module <PATH>` — Module root containing the body-extraction DSL declarations.

Behavior:
1. Path-safety on `<DOC>` and `--module`.
2. Load Registry from `--module`.
3. Parse document via `quire_rs::parse_document`.
4. Look up the document's archetype kind (from frontmatter `type` field or equivalent declared in the manifest).
5. Run `quire_rs::extract(&compiled_archetype, &doc)` and `quire_rs::harvest_edges(&doc, &compiled_archetype)`.
6. Emit on stdout a single JSON object:

   ```json
   {
     "extraction": <ExtractionResult JSON>,
     "edges": [<HarvestedEdge>, ...]
   }
   ```

7. Edges are deduped by `(source, type, target)` per upstream [FR-015](./FR-015-fix-subcommand.md).
8. Edges include the frontmatter reference fields that the document's `type` or
   `object` declares in the loaded modules through `body_extraction.emit_edges`,
   as quire-rs `Spec::with_reference_fields` reads them (quire-rs FR-026).

The CLI SHALL NOT mutate, normalize, or filter the upstream extraction or edge output beyond the dedup contract guaranteed by `quire-rs`.

### Semantic extraction

`extract --semantic` SHALL add a `semantic` member containing the engine's
`SemanticExtraction`, unchanged, beside the existing extraction and edges.
`--module` MAY repeat to supply the closed composed module set.

Semantic mode SHALL require one or more `--repo <ORG/REPO=DIR>` corpus members,
loaded through the shared corpus input route. The document SHALL be a file
loaded from exactly one member's `spec` directory; stdin, an outside file, or
ambiguous member ownership SHALL be refused. The engine context SHALL use that
member's declared identity, its corpus-relative document path, the loaded module
schemas/vocabulary, and the sibling corpus artifacts. Extraction and target-kind
checking SHALL remain delegated to the engine. Any engine semantic error SHALL
produce diagnostics on stderr, exit 3, and no stdout. Optional empty reference
cells SHALL retain the engine's absence semantics. Every other `--repo` member
SHALL be named to the engine as a corpus member, so a reference into one resolves
as it does under `validate --okf --repo`, whether or not the module imports that
member's package.

Without `--semantic`, the existing JSON envelope SHALL remain unchanged and
SHALL contain no `semantic` member. `--repo` SHALL require `--semantic`.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-003-AC-1 | `quire extract sample-fr.md --module $ISO` against a fixture document produces JSON with non-empty `extraction` and at least one edge | Test |
| FR-003-AC-2 | For a document whose frontmatter declares a `type` not present in the module, exit 3 with `UnknownArchetype` on stderr; stdout is empty | Test |
| FR-003-AC-3 | Withdrawn (CR, 2026-08-20): `.edges` does not carry a `dependencies`-typed edge from frontmatter sugar fields, which no engine ever harvested; see the CR note above (id not reused). | Withdrawn |
| FR-003-AC-4 | Re-running extract on the same input produces byte-identical stdout (determinism, matches upstream) | Test |
| FR-003-AC-5 | For a document with **no `type`** (the discriminator absent from frontmatter) and no `--archetype`, `extract` exits 3 with a `[frontmatter]`-reason `ValidationError`-shaped diagnostic on stderr naming the missing `type` (the same vocabulary `validate` uses), not a generic anyhow error; stdout is empty | Test |
| FR-003-AC-6 | Edges are deduplicated by (source, type, target): given a document whose frontmatter declares the same `relationships` entry (same target, same type) twice declares the same target under a second type (`traces_to`) once, and whose body links the same `ix://` target twice, `quire extract` exits 0 and `.edges` holds exactly one `implements` edge and exactly one `traces_to` edge for that shared target (one edge per type) and exactly one `references` edge for the twice-linked body target | Test |
| FR-003-AC-7 | With composed modules and explicit corpus members, `extract --semantic` emits the engine semantic record with a nested receiver's canonical URI and an ordered `recordRelations` entry carrying its `receiver` verb, target URI, source span and `/record/steps/0/receiver` validation path. | Test |
| FR-003-AC-8 | In semantic mode a wrong-kind receiver or missing receiver target is refused by the engine with its semantic diagnostic, exit 3 and empty stdout; an empty optional receiver is absent and produces no receiver relation. | Test |
| FR-003-AC-9 | Semantic mode refuses stdin, a document outside its declared members, or a file loaded by multiple members; `--repo` without `--semantic` is a usage error. The member identity, not the module package, determines the source package. | Test |
| FR-003-AC-10 | Default extraction retains the existing extraction/edges/provenance envelope and includes no semantic member; repeated module roots compose without changing the single-module spelling. | Test |
| FR-003-AC-11 | Given two `--repo` members and a module that does not import the second member's package, a reference from a document in the first to an artifact in the second is accepted by both `validate --okf --repo --strict` and `extract --semantic`, and a reference to an id the second member does not hold is refused by both. | Test |
| FR-003-AC-12 | For a module that declares a frontmatter field as a `references` reference field, `quire extract` lists the same `.edges` for a document naming a target only in that field as for one naming it only in a body `ix://` link; a target in both is one edge; a field the module does not declare gives no edge. | Test |

## Dependencies

- **Upstream**: [US-004](../usecase/US-004-cross-reference-extraction.md) cross-reference extraction; quire-rs [FR-011](ix://agent-ix/quire-rs/FR-011), [FR-015](./FR-015-fix-subcommand.md) (extract + edge harvest APIs).
- **Downstream**: graph-ingestion consumers of the `{extraction, edges}` envelope.
