---
id: FR-050
title: "quire relations path query mode"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-004"
    type: "implements"
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-030"
    type: "extends"
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-044"
    type: "extends"
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-046"
    type: "extends"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-103"
    type: "requires"
---

# FR-050: quire relations path query mode

## Description

When a consumer requests `quire relations --path-query`, the CLI SHALL
load the requested local, revision-pinned inputs, invoke the quire-rs
[FR-103](ix://agent-ix/quire-rs/spec/functional/FR-103) operation, and render
its path witnesses, evidence bindings, gaps and bounds.

## Inputs

```text
quire relations --path-query <FILE|-> --module <PATH> [--module <PATH>]...
                [--repo <ORG/REPO>=<DIR>]... [--json [--pretty]] [--strict]
```

- `--path-query` occurs exactly once and reads one UTF-8
  `quire.path-query/v1` object from a file, or from stdin for `-`.
  All seeds, steps, policy, scope, time, source pins, evidence and limits
  are properties of that object.
- Each `--repo` maps a requested member identity to an explicit local Git
  repository root. The CLI SHALL require a mapping for every member whose
  coverage is `complete`, `partial` or `stale`. A member marked
  `unavailable` SHALL have no mapping. Duplicate and extra mappings are
  invalid. All identities compare under quire-rs FR-085 normalization.
- For CLI-loaded members, `revision` SHALL be a full lowercase Git commit
  object id of the local repository's object format. The CLI SHALL validate
  the full id as a commit and decode the tracked corpus at that commit,
  using `<commit tree>/spec` as the document root and the commit tree root for
  repo-relative resolution. An unavailable local commit is a
  `missing_member` gap. A supplied id resolving to a non-commit is invalid.
  An available commit without `spec/` is an invalid document root.
- At least one `--module` is required. Module selection follows the explicit
  roots and dependency resolution in [FR-030](./FR-030-relations-subcommand.md).
  The engine SHALL resolve the exact policy version and validate it against
  those modules. Explicit module roots determine selection independently
  of the `--repo` argument order.
- `--scope`, `--relation`, `--design`, `--flow` and
  `--health-data-flows` each conflict with `--path-query`. The CLI SHALL name
  the conflicting flags and exit 3 with empty stdout. `--pretty` formats the
  JSON form, with `--json` required in this mode.

## Outputs

- With `--json`, stdout SHALL contain one UTF-8 `quire.path-report/v1` object
  from quire-rs FR-103, in its specified field and array order, followed by
  one newline. Compact encoding is the default. `--pretty` uses two-space
  indentation. Embedded evidence and source locations retain their engine
  values and ordering.
- The default human report SHALL state the policy id and version, scoped
  snapshot revisions and coverage, as-of time, limits and result status.
  Use one block per witness, starting at its qualified seed, then one line
  per hop with step name, direction, reached address, and source repo,
  revision, path and byte span. Show each joined native record's kind,
  producer, id, revision and outcome beneath the corresponding witness.
  Show one line per gap with the applicable coordinates and one line for
  truncation containing the exact bound names. When there are zero paths,
  show the zero count alongside the result status.
- Source paths in a report are repository-relative. A report contains no
  current timestamp, temporary pathname or local checkout root.

## Behavior

The CLI SHALL use the existing corpus loading and path safety rules
([FR-005](./FR-005-path-safety.md), [FR-030](./FR-030-relations-subcommand.md))
against each supplied commit snapshot. It SHALL read the commit's local
objects and apply the same corpus inclusion and resolution rules to those
bytes. It SHALL exclude worktree changes and untracked files. The CLI SHALL
read each snapshot without a checkout, repository writes, network access
or live evidence producers. The CLI delegates seed resolution, policy and
step validation, traversal, sorting, joins and completeness to quire-rs.

The CLI SHALL classify outcomes by [FR-007](./FR-007-exit-codes.md):

| Exit | Stdout | Condition |
|---|---|---|
| 0 | Full report | Complete, or partial with `--strict` omitted. A complete zero-match report also succeeds with `--strict`. |
| 1 | Full report | Partial with `--strict`. |
| 2 | Empty | Path or input permission refusal, or the engine's `policy_refusal`. |
| 3 | Empty | Invalid argv, request, source identity, module, or other engine request error. Ambiguous seed candidates appear in the diagnostic. |
| 4 | No successful report | Unexpected engine, serialization or output I/O failure. A failed output write may leave a partial byte stream. |

Fatal diagnostics go to stderr. An engine fatal diagnostic begins with its
stable error code followed by the subject and, for `ambiguous_seed`, all
sorted candidates. Successful report emission keeps diagnostics off stdout.
Findings and bounds already carried by a report do not require separate
stderr messages. A producer's deny or denied-attempt outcome leaves the
exit code governed by the report's completeness.

The default relations report, `--relation`, `--design`,
[FR-044 `--flow`](./FR-044-relations-flow-mode.md) and
[FR-046 `--health-data-flows`](./FR-046-health-data-flows-subcommand.md)
retain their current inputs, rendered bytes and exit semantics.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-050-AC-1 | The invocation above reads the same query from a file and stdin. Compact JSON is byte-identical for an unchanged commit under repeated runs, repo argument reorder and worktree changes; pretty output parses to the same engine report. | Test |
| FR-050-AC-2 | Human output shows qualified paths, named steps, original source spans, producer outcomes, scoped revisions, gaps and truncation in engine order. A complete empty report and a partial empty report have distinct visible status. | Test |
| FR-050-AC-3 | The same capped or incomplete query emits an identical full report with and without `--strict`, exiting 1 and 0 respectively. Complete zero matches exits 0 in both forms. | Test |
| FR-050-AC-4 | Invalid JSON, duplicate member flags, unsupported query version, bad policy or step, ambiguously addressed seed and malformed revision exit 3 with stderr diagnostics and empty stdout; the ambiguous error names each qualified candidate. A refused policy direction or path-safety refusal exits 2. | Test |
| FR-050-AC-5 | Each conflicting option exits 3 and names both flags. Invocations of the existing default, relation, design, flow and health-data modes produce their established payloads and exit statuses. | Test |
| FR-050-AC-6 | Two readable local commits with different relations return the paths of the selected commit. A missing pinned commit produces a named partial-source gap, and no command modifies a checkout, invokes a live producer or fetches content. | Test |

## Dependencies

- [FR-030](./FR-030-relations-subcommand.md) owns corpus inputs and module loading.
- [FR-044](./FR-044-relations-flow-mode.md) and
  [FR-046](./FR-046-health-data-flows-subcommand.md) own existing report modes.
- [quire-rs FR-103](ix://agent-ix/quire-rs/spec/functional/FR-103) owns the
  request, report and typed traversal errors.
