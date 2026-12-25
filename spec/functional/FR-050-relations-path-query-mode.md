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
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-006"
    type: "requires"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-103"
    type: "implements"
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

- `--path-query` occurs exactly once. When its value is `-`, the CLI SHALL
  read stdin to EOF as one unit under [FR-006](./FR-006-io-contract.md).
  The file or stdin bytes must contain exactly one UTF-8
  `quire.path-query/v1` JSON object and optional surrounding JSON whitespace.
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
  A readable commit root that establishes that `spec/` is absent or is
  an entry other than a tree is an invalid document root.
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
- The default human report SHALL state the policy id and version, the
  literal case-sensitive `scope`, snapshot revisions and coverage, as-of
  time, limits and result status.
  Use one block per witness, starting at its qualified seed, then one line
  per hop with step name, direction, reached address, and source repo,
  revision, path and byte span. Show each joined native record's kind,
  producer, id, revision and outcome beneath the corresponding witness.
  Show one line per gap with the applicable coordinates and one line for
  truncation containing the exact bound names. When there are zero paths,
  show the zero count alongside the result status.
- Source paths in a report are repository-relative. A report contains no
  current timestamp, temporary pathname or local checkout root.

A report identifies its documents by commit and its policy by id and version.
It does not identify the content of the modules it was computed with: two
reports with equal member revisions, request and policy version can differ when
module content changed, and neither report shows it. The `quire.path-report/v1`
object is closed by quire-rs
[FR-103](ix://agent-ix/quire-rs/spec/functional/FR-103), so the CLI adds no
member to it. A consumer that compares reports must keep the module content
fixed itself.

## Behavior

The CLI SHALL use the existing corpus loading and path safety rules
([FR-005](./FR-005-path-safety.md), [FR-030](./FR-030-relations-subcommand.md))
against each supplied commit snapshot. It SHALL read the commit's local
objects and apply the same corpus inclusion and resolution rules to those
bytes. It SHALL exclude worktree changes and untracked files. The CLI SHALL
read each snapshot without a checkout, repository writes, network access
or live evidence producers.

If the commit root or `spec/` tree object is unavailable, then the CLI SHALL
supply unavailable coverage for that member. The engine reports an FR-103
`missing_member` gap. If a tracked child subtree or document needed for corpus
loading is unavailable under a readable document root, then the CLI SHALL
supply partial coverage and retain all usable documents from the pinned
commit. The engine reports `partial_source` and keeps the paths it can
establish even if the request declared complete coverage.
Explicit path safety and input permission refusals still exit 2.

Every tracked entry below `spec/` is read, is outside the corpus by rule, or
is named. The CLI SHALL read each tracked document, its `.md` extension
compared without regard to letter case, whether or not an ignore rule of the
commit matches it: an ignore rule does not apply to a tracked file. A hidden
entry is outside the corpus unless a tracked ignore rule re-includes it, and a
`{{...}}` template directory is outside it.

For each of the following, the CLI SHALL give the engine a diagnostic with the
repository-relative path, so the member is partial and a `partial_source` gap
names the path: a symbolic link that hides a document or a directory, a
submodule, a tracked name or document content that is not UTF-8, and a Git
object that cannot be read. A symbolic link hides nothing when it leads, within
the commit's `spec/` tree, to a document or directory that is read under its own
name, or when it leads within the commit to a file and neither its name nor that
file's has the `.md` extension. A link whose target cannot be resolved within
the commit can hide a directory whatever it is called, so it is named.

A tracked document file that is empty or holds only white space, and a tracked
page of prose without frontmatter below `spec/` other than a `README.md`, is a
lost record, and quire-rs decides which files count
([quire-rs FR-103](ix://agent-ix/quire-rs/spec/functional/FR-103)). The CLI SHALL
give the engine the diagnostic of each such file, so the member is partial and a
`partial_source` gap names it.

The CLI delegates seed resolution, policy and
step validation, traversal, sorting, joins and completeness to quire-rs.

The CLI SHALL classify outcomes by [FR-007](./FR-007-exit-codes.md):

| Exit | Stdout | Condition |
|---|---|---|
| 0 | Full report | Complete, or partial with `--strict` omitted. A complete zero-match report also succeeds with `--strict`. |
| 1 | Full report | Partial with `--strict`. |
| 2 | Empty | Path or input permission refusal, or the engine's `policy_refusal`. |
| 3 | Empty | Invalid argv, request, source identity, module, or other engine request error. Ambiguous seed candidates appear in the diagnostic. |
| 4 | No successful report | Unexpected engine, serialization or output I/O failure. A failed output write may leave a partial byte stream. |

Fatal diagnostics go to stderr using FR-006. In human format, an engine
fatal diagnostic begins with the stable error code and then presents the
subject and, for `ambiguous_seed`, all sorted candidates. With
`--diagnostics-format=json`, the CLI SHALL emit that failure as a
`quire-rs::Diagnostic` JSON object with `kind` set to `PathQueryError`
and the engine's unchanged `code`, `subject` and `candidates` fields.
Successful report emission keeps diagnostics off stdout.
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
| FR-050-AC-1 | With the same resolved fixture containing a joined record and a gap, compact CLI JSON matches the direct FR-103 report's canonical compact bytes plus one newline, and pretty CLI JSON decodes to that direct report. The compact bytes stay identical for file and stdin input, repeated runs, repo argument reorder and worktree changes. | Test |
| FR-050-AC-2 | Human output shows the literal case-sensitive scope, qualified paths, named steps, original source spans, producer outcomes, scoped revisions, gaps and truncation in engine order. Two zero-path reports with different case-sensitive scope values retain those values. A complete empty report and a partial empty report have distinct visible status. | Test |
| FR-050-AC-3 | The same capped or incomplete query emits an identical full report with and without `--strict`, exiting 1 and 0 respectively. Complete zero matches exits 0 in both forms. | Test |
| FR-050-AC-4 | Invalid JSON, duplicate member flags, unsupported query version, bad policy or step, ambiguous seed and malformed revision exit 3 with stderr diagnostics and empty stdout. For an ambiguous seed, the human diagnostic begins with the error code and lists the seed and sorted qualified candidates. The JSON diagnostic decodes as `PathQueryError` with the exact engine code, subject and candidate array. A refused policy direction or path-safety refusal exits 2. | Test |
| FR-050-AC-5 | Each conflicting option exits 3 and names both flags. Invocations of the existing default, relation, design, flow and health-data modes produce their established payloads and exit statuses. | Test |
| FR-050-AC-6 | Two readable local commits with different relations return the paths of the selected commit. A missing commit or unreadable root or `spec/` tree gives `missing_member`. A readable snapshot that lacks a `spec/` tree gives exit 3. An unavailable tracked child subtree or blob under a readable document root gives `partial_source` even when the request claims completeness, and preserves a witness from readable documents. No case modifies a checkout, invokes a live producer or fetches content. | Test |
| FR-050-AC-7 | A tracked symbolic link below `spec/`, to a document or to a directory outside the commit's `spec/` tree that holds a witness reference, gives a `partial` report whose `partial_source` gap names the link, and `--strict` exits 1. A link to a document that is read under its own name is not named. A link whose target is not in the commit is named whatever it is called, one with a dot in its name included. | Test |
| FR-050-AC-8 | A submodule below `spec/` gives a `partial` report whose `partial_source` gap names it, and `--strict` exits 1. | Test |
| FR-050-AC-9 | A tracked document that an ignore rule of the commit matches, and one whose extension is written `.MD`, are read: the query returns the path they hold. | Test |
| FR-050-AC-10 | A tracked document whose frontmatter block has no closing line gives a `partial` report whose `partial_source` gap names it, and `--strict` exits 1. | Test |
| FR-050-AC-11 | A tracked page of prose without frontmatter below `spec/`, whether it states an id such as `SENSOR-1` or `FR-002` or is named after a standard such as `ISO-9001.md`, gives a `partial` report whose `partial_source` gap names it, and `--strict` exits 1. A `README.md` with text is not named. | Test |
| FR-050-AC-12 | A tracked record file below `spec/` that is empty, holds only white space, or has lost its frontmatter block and keeps only prose, gives a `partial` report whose `partial_source` gap names it, and `--strict` exits 1. | Test |

## Dependencies

- [FR-030](./FR-030-relations-subcommand.md) owns corpus inputs and module loading.
- [FR-044](./FR-044-relations-flow-mode.md) and
  [FR-046](./FR-046-health-data-flows-subcommand.md) own existing report modes.
- [quire-rs FR-103](ix://agent-ix/quire-rs/spec/functional/FR-103) owns the
  request, report and typed traversal errors.
