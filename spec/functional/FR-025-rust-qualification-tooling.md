---
id: FR-025
title: "Rust-owned CLI qualification tooling"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/StR-004"
    type: "implements"
---

# FR-025: Rust-owned CLI qualification tooling

## Description

The repository SHALL expose one private Rust qualification package for its
assurance-traceability, benchmark, thin-boundary, and unsafe-comment gates, for
its recorded run of the real-converter export tests, and for its release report.

## Inputs

- A Quire coverage JSON report and the repository-owned target set.
- A hyperfine JSON report and a finite non-negative millisecond threshold.
- A repository root containing Rust source and the unsafe-comment baseline.
- An explicit request to regenerate the unsafe-comment baseline, when desired.
- The Rust source of the export test targets, and the converters and support
  tools on `PATH`.
- The package version of `Cargo.toml` and a file of known defects written by the
  release owner, for the release report.

## Outputs

- A zero status and a concise observation when the selected gate passes.
- A non-zero status with the rejected field, target, source locus, or measured
  threshold when the selected gate fails.
- An updated repository-relative unsafe-comment baseline only after an explicit
  update request.
- One recorded entry per real-converter test, passed to `quoin evidence record`.
- One release report at `releases/<version>/release-report.md`.

## Behavior

The qualification package SHALL deserialize coverage and benchmark reports into
typed Rust input models before applying assertions.

When assurance traceability is checked, the package SHALL require every
repository-owned FR-020-AC-1 through FR-020-AC-8, StR-004-VC-2, and StR-004-VC-3 target. When a required target is
unbacked, the package SHALL reject the report and name that target. When a
US-006 example row is promoted to binding acceptance, the package SHALL reject
the report and name that row. When relevant unmatched tags, status lies, or
untracked symbols exist, the package SHALL reject the report and name them.

When benchmark evidence is checked, the package SHALL compute nearest-rank p95
from the first result's non-empty times array and convert seconds to
milliseconds. When p95 exceeds the finite non-negative threshold, the package SHALL
fail and report both values.

When Rust source boundaries are checked, the package SHALL parse Rust syntax
with a maintained Rust parser. The package SHALL reject forbidden engine calls,
CLI-owned assurance models, and process execution outside their admitted
dispatch loci, including imports expressed through aliases or nested groups.

When unsafe comments are checked, the package SHALL associate every parsed
unsafe block with its source locus. When an unsafe block has no `SAFETY:` comment
within the three preceding source lines, the package SHALL reject it unless that
exact locus appears in the reviewed baseline.

When the unsafe baseline contains a locus that no longer lacks a qualifying
comment, the package SHALL reject the stale exemption. The package SHALL replace
the baseline only through an explicit update operation.

When the real-converter run is requested, the package SHALL select every ignored
test and every named live-tool test of the export test targets, with the
criterion ids of its `#[trace]` attribute. If a selected test has no criterion
id, or a named live-tool test is missing, then the package SHALL refuse the run
and name it.

The package SHALL record one entry per selected test, holding its criterion ids,
its outcome, the Cargo command, the tool versions and the source commit. The
outcome SHALL be `pass` only when Cargo printed an `ok` result line for that
test. When a required tool is missing, the package SHALL run no test and record
every entry as not executed. When any entry is not a pass, the package SHALL
exit nonzero after recording. The package SHALL start Cargo, Quoin and each tool
directly, not through a shell.

When a release report is requested, the package SHALL run `make test` at the
checked-out commit and read `quire matrix --format json` and the `quire` and
`quoin` versions. The report SHALL name that commit, the package version, the
operating system and architecture of the host, the outcome of `make test` with
its test result lines, the number of criteria in each matrix status, each
uncovered criterion, the known defects as the release owner wrote them, and
both tool versions.

A criterion is uncovered unless its status is `qualified-record` or `retired`,
or a test bound to it passed in that run. A test passed only when `make test`
printed an `ok` line for its name at least once for each test function of that
name, so a test that was skipped, ignored or not compiled for the host covers
nothing.

If the worktree has a change or an untracked file, or the commit differs, before
or after `make test`, the known-defects file is missing or empty, the report
already exists, or the matrix names no criterion or carries an error, then the
package SHALL write nothing and name the cause. When `make test` fails, the
package SHALL write the report as failed and exit nonzero.

## Constraints

| ID | Constraint | Type | Validation |
|----|------------|------|------------|
| FR-025-CON-1 | The Rust-source gates SHALL NOT classify syntax with grep, regular expressions alone, or a hand-written lexer | Maintainability | Inspection + mutation |
| FR-025-CON-2 | Make targets SHALL contain orchestration only | Boundary | Static test |
| FR-025-CON-3 | Make targets SHALL NOT interpret coverage, benchmark, or Rust-source content | Boundary | Static test |

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-025-AC-1 | A complete backed assurance report passes, while each missing, unbacked, wrongly promoted, unmatched, lying, or untracked case fails naming the condition | Test |
| FR-025-AC-2 | Missing fields, wrong field types, malformed JSON, empty benchmark results, and non-finite or negative thresholds fail before a success observation is emitted | Test |
| FR-025-AC-3 | Nearest-rank p95 is computed deterministically and values on either side of the configured threshold produce opposite verdicts | Test |
| FR-025-AC-4 | The thin-boundary gate accepts admitted dispatch and rejects forbidden direct, aliased, and nested-group references with a file and syntax locus | Test |
| FR-025-AC-5 | The unsafe gate accepts a documented block, rejects an undocumented block, honours only exact baseline loci, rejects stale exemptions, and changes the baseline only through the explicit update operation | Test |
| FR-025-AC-6 | Repository Make targets invoke Rust-owned gates without inline report parsing or source classification | Test |
| FR-025-AC-7 | The real-converter run selects every ignored test and every named live-tool test with its criterion ids, and refuses a selected test without one and a missing named test | Test |
| FR-025-AC-8 | A real-converter entry is a pass only for an `ok` result line of its test; a failed test, a test without a result line and a run with a missing tool are recorded as errors and exit nonzero; a run whose `cargo` command exits nonzero exits nonzero, whatever its result lines say | Test |
| FR-025-AC-9 | A release report names the commit, package version, host, test outcome and result lines, the criteria counted by status, each uncovered criterion, the known defects and the Quire and Quoin versions; a criterion none of whose tests passed in the run is uncovered, whatever its status other than `qualified-record` and `retired`; a changed worktree or commit before or after the tests, a missing or empty defects file, an existing report, and a matrix with no criterion or with an error write nothing; a failing `make test` writes a failed report and exits nonzero | Test |

## Dependencies

- **Upstream:** [FR-020](./FR-020-assurance-export-subcommand.md) defines the
  assurance surface whose repository traceability is checked.
- **Upstream:** [NFR-003](../non-functional/NFR-003-zero-unsafe.md) defines the
  unsafe documentation policy.
- **Downstream:** [NFR-009](../non-functional/NFR-009-native-qualification-boundary.md)
  constrains the implementation and local evidence.
