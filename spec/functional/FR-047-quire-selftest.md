---
id: FR-047
title: "Run quire self-tests against the installed binary"
type: FR
relationships:
  - target: "ix://agent-ix/quoin/FR-235"
    type: "references"
  - target: "ix://agent-ix/quoin/FR-236"
    type: "references"
  - target: "ix://agent-ix/quoin/NFR-044"
    type: "constrains"
---

# FR-047: Run quire self-tests against the installed binary

## Description

When a user requests `quire selftest --list` or `quire selftest --run`, the
`quire` CLI SHALL list or run a configured subset of its normal test suite
against the installed binary, so the user can check that binary without a
source checkout. Quoin [FR-235](ix://agent-ix/quoin/FR-235) defines the same
check for `quoin`, and Quoin [FR-236](ix://agent-ix/quoin/FR-236) defines the
run record.

## Inputs

- The installed `quire` binary
- The self-test runner files of the same version and target, installed locally
- Zero or more `--case <case-id>` options
- An optional `--out <file>` destination for the run record; it is required when
  no repository evidence store is available

## Outputs

- The configured test ids from `quire selftest --list`
- An FR-236 run record from `quire selftest --run`
- A non-zero exit status when any selected test does not pass

## Behavior

### The configured tests

- The file `selftest-tests.txt` SHALL be the only list of shipped tests. Each
  entry names a test target and a test of the normal suite under `tests/`.
- A listed test's criteria SHALL be the ids of its trace attribute. The build
  SHALL fail when a listed test is absent, is untraced, traces an id that is
  not an acceptance criterion, is listed twice, or is one a runner would not run
  (`#[ignore]` or a runner-build exclusion). A listed criterion SHALL be a row
  of a spec table.
- A listed test SHALL drive the `quire` binary under test as a subprocess,
  write or compile in its own inputs, and use no `quire-cli` or `quire-rs`
  library code, network or source checkout. It SHALL NOT require Git or another
  external tool, and its result SHALL NOT depend on one: the `quire` binary may
  start `git` where it is installed. A fault check of
  [FR-053](./FR-053-tool-evidence-kit.md) is the exception: it SHALL write its
  altered program as a `/bin/sh` script, which may use `cat`, `chmod`, `head`
  and `sed` from `/usr/bin` or `/bin`.
- `quire selftest` SHALL NOT embed or materialize a separate set of cases.

### Runner files

- Each release SHALL publish, for each supported Linux target, one archive
  `quire-selftest-runner-v<version>-<target>.tar.gz` holding one runner
  executable per listed test target.
- A runner SHALL take the binary under test from `QUIRE_SELFTEST_BINARY` and
  SHALL hold no path to a build-tree binary.
- `quire selftest --run` SHALL use only runners installed at
  `<cache>/quire/selftest/v<version>/<target>/`, where `<cache>` is
  `QUIRE_SELFTEST_CACHE_DIR`, else `XDG_CACHE_HOME`, else `$HOME/.cache`.
- `quire selftest --run` SHALL make no network request.
- When a selected test's runner is absent, or does not hold that test, the
  command SHALL fail before starting any test. When a runner file is absent it
  SHALL name the release asset and the directory to extract it into.

### Running

- With no `--case`, the command SHALL run every configured test. With `--case`,
  it SHALL run only the named tests, once each, in configuration order. It
  SHALL reject an unknown id by name before starting any test.
- Each test SHALL run in its own process group, from an empty temporary
  directory, with an empty `HOME`, and with `QUIRE_SELFTEST_BINARY` naming the
  running `quire` executable. Git discovery SHALL NOT reach above that
  temporary directory's parent.
- A test that passes SHALL be recorded as `pass`, a test that fails as `fail`,
  and a test whose runner reports no outcome for it as `error`.
- A test that runs for 60 seconds SHALL be recorded as `error`, its process
  group SHALL be killed, and the remaining tests SHALL run. A process that left
  the group and still holds the test's output SHALL NOT hold up the run.
- On an operating system other than Linux, `quire selftest --run` SHALL fail
  with `unsupported-platform` before starting any test. `--list` MAY still list
  the configured tests.

### The run record

- The record SHALL be written in the form of Quoin FR-236, with each result's
  id, status, criteria, detail and captured standard error.
- The record SHALL carry `expectedTests`, the test ids that
  `quire selftest --list` prints, each once, each spelled as in `results[].id`.
  The list SHALL come from the shipped list of tests, not from the results, and
  SHALL be complete also when `--case` selects some of the tests.
- With a repository evidence store (`spec/evidence/`), the command SHALL retain
  the record under it and, without `--out`, also write it to standard output.
  With `--out <file>`, it SHALL write the record to that file and none to
  standard output. With neither, it SHALL reject the run before starting a
  test.
- The record SHALL carry the authored anomaly documents embedded by `quire-cli`
  and by its linked `quire-rs` crate, with exact raw text and paths rooted at
  `quire-cli/` or `quire-rs/`. The set's `producerVersion` SHALL equal the
  record's `toolVersion`.
- The record SHALL identify its tool as `quire-cli`, matching the repository
  namespace of the authored ratings and intended use. It SHALL carry `validationInputs` with `provided: true` and each
  authored Markdown document under `spec/validation`, in path order, with exact
  raw text and a path rooted at `quire-cli/spec/validation/`. This transports
  intended use and existing feature-risk decisions without changing them.
- The record's `toolVersion` SHALL omit surrounding whitespace from the
  observed version output; the anomaly set SHALL use that same value.
- A result SHALL state test outcomes only; it SHALL NOT assign or accept a risk
  rating.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-047-AC-1 | Given no installed runner, `quire selftest --list` prints the test names of `selftest-tests.txt`, one per line, in file order. | Test |
| FR-047-AC-2 | Given an absent runner, or a runner that does not hold a selected test, `quire selftest --run` starts no test, writes no record and exits non-zero; for an absent runner the message names the release asset and its install directory. | Test |
| FR-047-AC-3 | Given repeated `--case` options, only the named tests run, once each, in configuration order; an unknown id is rejected by name before any test starts. | Test |
| FR-047-AC-4 | Given installed runners, `quire selftest --run` runs every configured test and records each result with its id, status and traced criteria. | Test |
| FR-047-AC-5 | Each test runs from an empty temporary directory, with an empty `HOME`, with `QUIRE_SELFTEST_BINARY` naming the running `quire` executable, and with Git discovery stopped at the temporary root, with no source checkout. | Test |
| FR-047-AC-6 | A failing test is recorded `fail`, a runner that reports no outcome is recorded `error`, the other tests still run, and the command exits non-zero. | Test |
| FR-047-AC-7 | A test over its time limit is recorded `error` with a timeout detail, its descendants are killed, and the command goes on; a descendant that left the process group and holds the output does not hang the command. | Test |
| FR-047-AC-8 | The record is retained in the evidence store or at `--out`, as stated under "The run record"; with neither, no test starts. | Test |
| FR-047-AC-9 | The record's anomaly set holds each anomaly document of `quire-cli` and `quire-rs` with exact text and source-rooted path, and its `producerVersion` equals `toolVersion`. | Test |
| FR-047-AC-10 | A list entry that is absent, untraced, traced to a non-criterion id, repeated or not run by a runner, and a list with no entry, are each refused; every listed criterion is a row of a spec table. | Test |
| FR-047-AC-11 | The release workflow builds one runner per listed target for each Linux target and publishes them as a release asset. | Test |
| FR-047-AC-12 | On macOS, Windows or another operating system, `quire selftest --run` fails with `unsupported-platform` before starting a test. | Test |
| FR-047-AC-13 | Every retained run identifies its tool as `quire-cli` and carries `validationInputs` with `provided: true` and the exact intended-use and feature-risk-rating Markdown documents, in path order under `quire-cli/spec/validation/`, without assigning or changing a rating. | Test |
| FR-047-AC-14 | The retained `toolVersion` has no surrounding whitespace, and the anomaly-set `producerVersion` equals it. | Test |
| FR-047-AC-15 | The record's `expectedTests` holds every test id of `quire selftest --list` once and in that order, including an id that has no result because `--case` did not select it. | Test |
| FR-047-AC-16 | Given a build of this source, `make verify-selftest-container` runs `quire selftest --run` in a container with no network that holds the program and its runner files and requires every shipped test to pass; it then repeats the run with one fault seeded in the program and requires the run to fail with the test of the faulted behaviour recorded `fail`, its detail or standard error holding the seeded text; a test recorded any other way has not noticed the fault. It verifies a source build, not a release. | Demonstration |

## Dependencies

- **Upstream**: Quoin [FR-235](ix://agent-ix/quoin/FR-235) and
  [FR-236](ix://agent-ix/quoin/FR-236); Quoin
  [NFR-044](ix://agent-ix/quoin/NFR-044) for offline execution.
- **Downstream**: Quoin [FR-217](ix://agent-ix/quoin/FR-217) consumes retained
  run records.
