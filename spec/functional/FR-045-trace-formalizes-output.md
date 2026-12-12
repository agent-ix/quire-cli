---
id: FR-045
title: "quire trace and symbols report the formalizes relation"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-004"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-094"
    type: "references"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-077"
    type: "references"
---
# FR-045: quire trace and symbols report the formalizes relation

## Description

The engine's `formalizes` relation ([quire-rs FR-094](ix://agent-ix/quire-rs/FR-094),
[quire-rs FR-077](ix://agent-ix/quire-rs/FR-077)) is a declaration in another language that
names a requirement it formalizes. Each statement below carries one obligation.

- `quire trace` SHALL carry the relation in its own `claims.formalizes` array beside `claims.verifies` and `claims.implements`.
- `quire trace` SHALL omit `claims.formalizes` when no formalizes relation is present, preserving its existing JSON bytes for modules that do not declare a formalizes marker form.
- `quire trace` SHALL print each relation in human output as `formalized by <path>::<label>`.
- `quire trace` SHALL emit each relation as a `formalizes` record kind in TSV output.
- `quire symbols` SHALL list a formalized id in the `formalizes` field of the declaring symbol.
- `quire trace` and `quire symbols` SHALL list a relation only when the loaded corpus defines its id.
- `quire trace` and `quire symbols` SHALL list no relation when the scope has no `spec/` directory.
- `quire trace` with an anonymous scope and `quire symbols` SHALL succeed when the scope has no `spec/` directory.
- When `--repo <ORG/REPO>=<DIR>` is supplied, `quire trace` SHALL load the named member's documents from `<DIR>/spec` using the shared corpus input.
- When `--repo <ORG/REPO>=<DIR>` is supplied, `quire trace` SHALL walk source under `<DIR>` with the document root excluded.
- When `--repo <ORG/REPO>=<DIR>` is supplied, `quire trace` SHALL use the supplied identity for formalization resolution.
- `quire trace` SHALL accept at most one `--repo`.
- When both `--repo` and `--scope` are supplied, `quire trace` SHALL reject the invocation.
- When `--prefix` queries Lean claims, `quire trace` SHALL compare the criterion prefix by segment against the resolved criterion ID.
- When a Lean criterion prefix is qualified, `quire trace` SHALL require its authority to match the named repository with ASCII case insensitivity and with punctuation preserved.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-045-AC-1 | `quire trace --id <ID> --json` over a scope with a QSL `formalizes` marker lists the declaration under `claims.formalizes` only, with `claims.verifies` and `claims.implements` empty and `resolved` true. | Test |
| FR-045-AC-2 | `quire trace --file <PATH> --json` lists each declaration in the file under `claims.formalizes` with its resolved id. | Test |
| FR-045-AC-3 | An id the corpus does not define appears in neither `quire trace` nor `quire symbols --json` output. | Test |
| FR-045-AC-4 | `quire trace --format tsv` emits one `formalizes` record per relation. | Test |
| FR-045-AC-5 | When an anonymous scope has no `spec/` directory, `quire trace` succeeds and lists no `formalizes` relation. | Test |
| FR-045-AC-6 | Human `quire trace` output prints each relation as `formalized by <path>::<label>`. | Test |
| FR-045-AC-7 | `quire trace --prefix` includes the `formalizes` relations whose id matches the prefix. | Test |
| FR-045-AC-8 | `quire symbols --json` lists a formalized id, defined by the corpus, in the `formalizes` field of the declaring symbol. | Test |
| FR-045-AC-9 | When the scope has no `spec/` directory, `quire symbols` succeeds and lists no formalized id, rather than failing on the missing document root. | Test |
| FR-045-AC-10 | With a module that does not declare `trace_tags.formalizes` and a scope containing a `.native` file with no formalizes relation, `quire trace --id <ID> --json` omits `claims.formalizes` and emits the same bytes as the existing trace JSON contract. | Test |
| FR-045-AC-11 | For a named repository with a known `formalizes` relation, `quire trace --repo ORG/REPO=DIR` finds the same claim by criterion and by repository-relative symbol. The document root is `DIR/spec` and the file path in the claim is relative to `DIR`. | Test |
| FR-045-AC-12 | A repeated `--repo`, a simultaneous explicit `--scope`, an invalid `ORG/REPO=DIR` value, an unsafe repository path, or a missing named document root yields a nonzero exit and a diagnostic. | Test |
| FR-045-AC-13 | With a declared Lean form and a named repository, qualified and bare criterion queries and an inverse theorem query report the same resolved Lean claim. The displayed trace id preserves the authored spelling. | Test |
| FR-045-AC-14 | A qualified Lean marker yields no claim in an anonymous scope or under a different authority. A module without a Lean marker form yields no Lean claim. | Test |
| FR-045-AC-15 | A bare criterion prefix and a qualified prefix with the correct authority return each matching Lean relation once and preserve the authored trace id. A different authority or a criterion prefix that crosses a digit segment boundary yields no Lean claim. | Test |
| FR-045-AC-16 | In a named repository, a qualified criterion query lists both the QSL and Lean relations when each declaration carries a marker for that criterion. | Test |

## Dependencies

- **Upstream:** quire-rs FR-094 owns the relation and its id resolution; FR-077 owns the search result shape.
- **Local boundary:** [StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md).
