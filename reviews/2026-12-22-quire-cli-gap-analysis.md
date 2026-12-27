---
id: SR-14575
title: "Gap analysis of quire-cli: changes since the last certified baseline"
type: SpecReview
analysis: gap-analysis
date: 2026-12-22
scope: "diff 258d82af567c10e824bb5f5b8f308cef2a19e74c...d7eb315ecfd19ada14623551002f7b03dad276f2"
review_set: subset
relationships:
  - target: ix://agent-ix/quire-cli
    type: references
  - target: ix://agent-ix/quire-cli/FR-050
    type: references
  - target: ix://agent-ix/quire-cli/FR-017
    type: references
  - target: ix://agent-ix/quire-cli/FR-004
    type: references
  - target: ix://agent-ix/quire-cli/FR-006
    type: references
---

# Gap analysis of quire-cli

## Summary

The verdict and numbered findings refer to [the audited source](https://github.com/agent-ix/quire-cli/tree/d7eb315ecfd19ada14623551002f7b03dad276f2) (d7eb315ec). The follow-up below distinguishes changes on main from evidence collected at that revision.

Audit of the pinned path query mode of `relations`, the C and C++ extraction surface and the field reference check. Every changed criterion had a tagged test. A pinned query reads documents only from the objects of the named commit, so it cannot return other document content. It can report an incomplete reading as complete, which was reproduced. The command line tool also inherits the high findings of the quire-rs audit of the same date. They are counted there.

## Verdict

**FAIL** at the audited revision. The review records 1 high, 1 medium, 2 low findings.

## Findings

| ID | Severity | Summary | Refs |
| --- | --- | --- | --- |
| FND-001 | high | A pinned path query leaves out symlinked documents, symlinked directories and submodules, and still reports complete. Input: a pinned commit in which the source document is a tracked symlink, or stands in a symlinked directory or a submodule under `spec/`. A reverse query from the target with `--strict`. Actual: status `complete`, coverage `complete`, no path, no gap, exit 0. Expected: the path, or status `partial` with a `partial_source` gap and exit 1. The control with an ordinary file gives one path. The walk skips each entry that is not a tree or a regular file and does not set `partial`. The tests cover only objects that cannot be read. Proof: reproduced. Proposed decision: fix-before-release. | FR-050-AC-6, src/commands/pinned_corpus.rs:228 (ObjectReader::walk) |
| FND-002 | medium | The JSON of coverage and matrix does not name source files that could not be read. Input: a tree in which the only test file is not valid UTF-8. `matrix --format json` and `coverage --json` exit 0, and the payload does not mention the file. Only stderr does. `symbols --format json` holds the diagnostic. A program that reads only stdout cannot tell an unread test file from a missing test. Proof: reproduced. Proposed decision: stated-limit. | FR-017-AC-18, src/commands/coverage.rs, src/commands/matrix.rs |
| FND-003 | low | A path report pins its documents but does not identify the module content that it used. Input: the same request and commits with a changed module of the same policy id and version. The report names only the policy id and version. Reviewed by inspection. It needs a writer with access to the module directory. Proof: inspection. Proposed decision: stated-limit. | FR-050-AC-6, src/commands/relations_path_query.rs |
| FND-004 | low | The test expects a diagnostic text that the next engine version no longer gives. The test asserts the text of quire-rs 0.73.1 for a registration that resolves to no single definition. quire-rs main reports `unbound-registration` instead and keeps the rest of the file, so the test must change with the pin. Proof: inspection. Proposed decision: later. | FR-017-AC-26, tests/cli_c_family.rs (c_and_cpp_names_guard_and_uncounted_tests_are_reported_as_they_are) |

## Coverage

The following counts describe the original audit.

Scope: diff 258d82af567c10e824bb5f5b8f308cef2a19e74c...d7eb315ecfd19ada14623551002f7b03dad276f2

Plan completion: not assessed

- Requirements with changed criteria: 4 (FR-004, FR-006, FR-017, FR-050), with 10 criteria in scope. FR-044 and FR-046 changed only in text and have no changed criterion.
- Tag state of the 10 criteria: 10 tagged, 0 untagged, 0 stubs.
- Judged semantically (criterion, test assertions and code read together): 9 of 10.
- Not judged: FR-050-AC-5 (its conflict test was read. The unchanged payloads of the other modes were not compared).
- FR-017-AC-18 is outside the changed criteria and was judged for FND-002 only.
- A tracked document that an ignore file of the pinned commit excludes is left out without a gap. That follows the declared rule and is tested.
- Outside this diff the computed matrix lists 18 untagged criteria among 57 requirements. They were not judged here.
- The runs used a build of this commit with quire-rs 419fa77b0604783f1b11ff2ba711503eac7dd615, not the released quire-rs 0.73.1 that the manifest names. FND-001 is in this repository's own code, which that difference does not touch. The test suite was not run.

## Follow-up on 2026-12-26

The audited CLI reproduced FND-001 on a tracked symlink. A strict reverse
query exited 0 with complete coverage, no paths and no gaps. The comparison
revision handles these entries in `src/commands/pinned_corpus.rs:313–319`.
The cases in `tests/cli_relations_path_query.rs:791–919` require exit 1,
partial coverage and a named source gap for links (#322). The same file
at lines 899–905 now requires tracked documents covered by ignore rules
to be read. For FND-004, `tests/cli_c_family.rs:244` already expects
`unbound-registration` at the comparison revision.

The follow-up examined FR-050-AC-5. In the audited code,
`src/commands/relations.rs:31–34,152–155` branches only for a path query.
`tests/cli_relations_path_query.rs:705–729` checks six conflicts and exit 3.
The existing payload comparisons in `tests/cli_relations.rs:279–289,401–419`
and `tests/cli_relations_design.rs:256–267` cover default, relation and
design modes. `tests/cli_health_data_flows.rs:359–404,588–630` checks
the health and flow payloads and strict exit status.
The reverse check found no additional unowned command, stub or false tag in
these changes. This was a reading of the code and assertions.

### Recomputed matrix

The archived Quoin build at `5ed9accc1` reproduced the original criterion IDs
and static statuses. The same tool read [the comparison tree](https://github.com/agent-ix/quire-cli/tree/43875f49eb78bfbe218fc6be475a1fdb9847a0f2) (`43875f49e`).
Both rows count the whole repository. Changes in the population can change
these totals. A tag alone gives no evidence of a passing execution.

| Tree | Criteria | Tagged | Untagged | Ignored only | Method without symbol | Retired |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Audited | 595 | 508 | 18 | 14 | 42 | 13 |
| Comparison | 690 | 609 | 9 | 14 | 41 | 17 |

The original critical-criterion sample had 9 entries, including 1 gaps or skips.
The release review keeps skipped and unmet checks open as evidence gaps.
The comparison was a static scan and focused reading. No full suite ran.
