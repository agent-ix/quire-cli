---
id: FR-053
title: "Write a tool evidence kit from a self-test run"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/FR-047"
    type: "depends_on"
  - target: "ix://agent-ix/ix-cli-kit/FR-020"
    type: "references"
  - target: "ix://agent-ix/ix-cli-kit/FR-021"
    type: "references"
  - target: "ix://agent-ix/quoin/FR-297"
    type: "references"
---

# FR-053: Write a tool evidence kit from a self-test run

## Description

When a user gives `quire selftest --run` the option `--kit <path>`, the `quire`
CLI SHALL write one Markdown document about the installed release from the run
record, so that a customer can hand a safety assessor the tool's intended use,
its claimed functions, the result of each shipped test and the known limits.

The kit is rendered by the `evidence_kit` module of `ix-cli-kit`, which the
Agent IX tools share. It states test outcomes only. It says of no tool that it
is certified or qualified, and it leaves the tool classification to the
customer's assessor.

## Behavior

### Claimed functions

- One file, `selftest-kit.json`, embedded in the program, SHALL name the claimed
  functions: self-test and version, parse, lookup, edit and fix, validation, OKF
  bundle validation, coverage and matrix, and symbols and trace. Each states its
  use, what a wrong result could cause, how it would be noticed, and its tests.
- Each test of `selftest-tests.txt` SHALL be under exactly one function. Each
  criterion a test traces SHALL state the part the test checks and the part it
  does not.
- The self-test function SHALL direct the reader to compare the record's
  `expectedTests` with `selftest-tests.txt` at the release tag.
- The build SHALL take the statement of each traced criterion from the
  requirement files.

### Fault checks

- Each function SHALL have a shipped fault check. A fault check is a test of the
  same target as a named test of that function. It runs that test against the
  installed program and against a script that runs the installed program and
  alters one thing, the fault that the function names as a wrong result.
- A fault check SHALL pass only when the named test passes on the installed
  program and fails on the fault with the failure that the fault causes.
- Every shipped test SHALL fail against a program that answers nothing, whether
  that program exits 0 or 1, so that the kit's repeat instructions hold.

### The kit

- The kit SHALL state the version the installed program states, without the
  program name that begins its version line, and the run's operating system,
  architecture, time and record location.
- The kit SHALL carry the embedded intended-use document and the embedded
  anomaly documents, and SHALL say that they are not a list of every open
  defect.
- With `--kit` naming a path that exists, or the same path as `--out`, the
  command SHALL refuse the run before any test starts and SHALL leave the file
  unchanged.
- The command SHALL write the kit after the run record, also when a test did not
  pass, and SHALL keep the exit status of [FR-047](./FR-047-quire-selftest.md).
- When the kit cannot be written, the command SHALL exit non-zero. The record
  stays retained.

### Release

- For each Linux target, the release workflow SHALL run `selftest --run --kit`
  with the binary that the release ships and the runners of the same build, from
  an empty directory, and SHALL attach the kit
  `quire-evidence-kit-v<version>-<target>.md` and its run record
  `quire-selftest-record-v<version>-<target>.json` to the release, beside the
  runner archive. A run that does not pass SHALL stop the release.

## Dependencies

- **Upstream**: [FR-047](./FR-047-quire-selftest.md) supplies the run, its
  record and the shipped tests; ix-cli-kit FR-020 and FR-021 the kit renderer
  and the fault check.
- **Related**: quoin FR-297.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-053-AC-1 | With every shipped test passing, `selftest --run --kit` writes a kit that states the release, the run and each of the eight functions as `pass`, with each test under its function, and the kit uses neither the word `certified` nor `qualified`. | Test |
| FR-053-AC-2 | With one shipped test failing, the command exits non-zero, writes the kit, and the kit states that test's function as `fail` and the others as `pass`. | Test |
| FR-053-AC-3 | With `--kit` naming an existing file, or the path of `--out`, the command refuses the run, starts no test and leaves the file unchanged. | Test |
| FR-053-AC-4 | With `--kit` naming a path that cannot be written, the command exits non-zero and the record file is retained. | Test |
| FR-053-AC-5 | For each function, its fault check passes on the installed program only when the named test passes on it and fails on the fault. | Test |
| FR-053-AC-6 | Every shipped test fails against a program that exits 0 without output, and against one that exits 1 without output. | Test |
| FR-053-AC-7 | For each Linux target, the release workflow unpacks the built runner archive, runs `selftest --run --kit` with the shipped binary from an empty directory, and writes the kit and the record under their release names among the files that the release attaches. | Test |
