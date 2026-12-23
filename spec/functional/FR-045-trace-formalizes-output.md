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
- When `--lean-traces <FILE>` is supplied, `quire trace` SHALL accept at most 16 MiB from a regular file and validate the input path before loading the traceability model or the corpus.
- When the requested Lean manifest exists, `quire trace` SHALL validate the native export against the selected repository root's SHA-1 Git HEAD and source scope before resolving its criterion IDs.
- When the requested Lean manifest is missing, `quire trace` SHALL warn and continue the query using the other available trace sources.
- `quire trace` SHALL derive Lean claims solely from a supplied native compiler export.
- When reporting a Lean claim, `quire trace` SHALL identify its language and native exporter and render an absent source line without inventing a location.
- When a Lean inverse selector matches an imported declaration's rendered reference, `quire trace` SHALL use the declaration's path and qualified name. When multiple declarations match an exact selector, the command SHALL report ambiguity.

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
| FR-045-AC-13 | With a native Lean manifest and a named repository, qualified and bare criterion queries and an inverse theorem query report the same resolved Lean claim. The displayed trace id preserves the authored spelling. | Test |
| FR-045-AC-14 | An imported qualified Lean binding yields no claim in an anonymous scope or under a different authority. A declaration outside the manifest yields no Lean claim. | Test |
| FR-045-AC-15 | A bare criterion prefix and a qualified prefix with the correct authority return each matching Lean relation once and preserve the authored trace id. A different authority or a criterion prefix that crosses a digit segment boundary yields no Lean claim. | Test |
| FR-045-AC-16 | In a named repository, a qualified criterion query lists both the QSL marker relation and the native Lean binding for the same criterion. | Test |
| FR-045-AC-17 | An unsafe input path fails before module or corpus loading. A directory or an input larger than 16 MiB is rejected. | Test |
| FR-045-AC-18 | The command rejects malformed manifests, revision mismatches, scopes without a supported SHA-1 Git HEAD, and manifest modules outside the selected source scope. A linked worktree uses its own HEAD. | Test |
| FR-045-AC-19 | An explicitly requested missing file emits a diagnostic on stderr and preserves unrelated claims. Omitting the manifest or supplying an empty manifest yields no Lean claims, even if the source contains a legacy comment or a native attribute. | Test |
| FR-045-AC-20 | A source file under the scope that cannot be read is named in a diagnostic on stderr, in every output format | Test |
| FR-045-AC-20 | A native Lean claim reports language `lean` and form `ix-trace-lean` in JSON and TSV and shows its provenance in human output. A recorded line appears in every format. An absent line is null in JSON, blank in TSV, and omitted in human output. | Test |
| FR-045-AC-21 | A rendered inverse reference finds its Lean declaration when its path contains `#` or its quoted theorem name contains an escaped `#`. Multiple exact matches report ambiguity. Ambiguous bare-name results in TSV preserve the native paths and theorem names in their own columns. | Test |

## Dependencies

- **Upstream:** quire-rs FR-094 owns the relation and its id resolution; FR-077 owns the search result shape.
- **Local boundary:** [StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md).
