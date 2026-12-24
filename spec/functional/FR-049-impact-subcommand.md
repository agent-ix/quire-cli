---
id: FR-049
title: "quire impact subcommand"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/usecase/US-012"
    type: "implements"
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-004"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-099"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-cli/spec/non-functional/NFR-006"
    type: "constrains"
    cardinality: "1:1"
---
# FR-049: quire impact subcommand

## Description

The `quire` CLI SHALL expose the source-change analysis produced by quire-rs
FR-099 as `quire impact --base <revision> --head <revision> [--repo <path>]`.
The command SHALL present changed source, selected tests, related symbols,
unlinked or unavailable areas, and the engine's reason chains without running
the selected tests or building the analyzed project.

## Inputs

- Required `--base <revision>` and `--head <revision>` Git revisions.
- Optional `--repo <path>` naming the local Git repository; when omitted, the
  current working directory is used.
- Optional `--format human|json`, defaulting to `human`.
- Optional `--caller-depth <n>`, a finite nonnegative depth forwarded to the
  engine for caller following.
- Optional `--check-tags` to include requirement-link findings in the impact
  report and `--fail-on-tag-findings` to request a failing exit status when
  those findings exist. `--fail-on-tag-findings` requires `--check-tags`.
- Zero or more repeatable `--dependency-move <repository-path> <old-revision>
  <new-revision>` groups naming local upstream snapshots to compare.

## Outputs

- A human-readable report by default, or a JSON report when
  `--format json` is selected, written to standard output.
- The JSON report SHALL retain the engine's snake_case fields:
  `base_revision`, `head_revision`, `changed_files`, `changed_symbols`,
  `unmapped_changes`, `selected_tests`, `related_implementations`, `selection_complete`, and
  `findings`, and the CLI's `not_analysed` list of `path` and `reason`. When requested, caller-search and dependency-move sections are
  represented by `caller_search` and `dependency_moves` respectively.
- When a part of the head revision's specification was not read, the JSON
  report has an `unread_documents` list of `path`, `reason` and `message`, and
  the human report a `Not read` line for each.
- `changed_files` holds the engine's analysis of each changed file on each
  revision side: its language, its status and the tag relations that were not
  read in it.
- With `--check-tags`, the JSON report has a `tag_check` of `coverage` (the
  languages of the changed files that were checked), `not_checked` (a list of
  `path` and `reason`) and `entries` (the findings).
- The report includes base/head revision identities, changed symbols and
  source locations, selected test names with the filter of each and the test
  runner it is for (`filter` and `filter_kind` in JSON), related symbols, reason chains, unmapped changes, link findings when requested, and
  the engine's completeness and caller-search status.
- For each dependency move, the report includes the old and new revisions,
  changed upstream files and extracted items, local references, selected tests
  with upstream-to-local-to-test reason chains, and unmatched changes.
- Errors that prevent analysis are written to standard error and use the
  repository exit-code contract in [FR-007](./FR-007-exit-codes.md).

## Behavior

- The CLI SHALL read the requested revisions and tracked source and
  specification artifacts from the named local repository and SHALL pass the
  resulting snapshots to quire-rs FR-099. It SHALL resolve each revision to a
  full commit id and use the head revision's traceability model and
  specification artifacts. It SHALL NOT fetch revisions or modify the
  analyzed repository.
- The CLI SHALL pass every selected test filter and reason chain through from
  the engine without running a test, build, or target-project executable.
- The CLI SHALL render incomplete analysis, extraction failures, unresolved
  calls, unavailable specifications, and caller-depth truncation explicitly.
  An incomplete or unavailable result SHALL NOT be rendered as a complete
  empty selection or as evidence that unselected tests are unaffected.
- The CLI SHALL render the engine's language and analysis status of each changed
  source file. The engine decides which languages impact analysis covers.
- The CLI SHALL give the engine each run of changed lines of a file as a change of its
  own, and SHALL NOT present an unchanged line between two of them as changed. A file
  whose text is the same on both sides, and an empty file that is added or deleted, has
  no changed line.
- A line that the engine reports as an unmapped change can be inside a symbol, such as
  a constant in a C++ namespace. The CLI SHALL show each such range.
- The CLI SHALL NOT assign a numeric extraction-confidence score.
- The CLI SHALL name in the human report each language in which changed files were
  analysed, with their number, or say that there is none.
- When the engine reports that a selected test has no filter and gives no
  `not_runnable` reason, the CLI SHALL say in the human report to run the whole file
  of the test.
- When the engine gives a `not_runnable` reason for a selected test, the CLI SHALL say
  in the human report that the test is not runnable as given, with that reason.
- When a selected GoogleTest test is disabled, the CLI SHALL name in the human report
  the option with which its program runs it.
- When the engine reports a test tag that it did not read, the CLI SHALL give in the
  human report its id, path, line and symbol, and SHALL say that the test could be
  missing from the selection. The CLI SHALL do the same for a language whose test tags
  were not read.
- When the engine reports that shared test code changed, the CLI SHALL say in the human
  report to run the whole suite, once for each symbol, because tests that are not
  selected could use that code.
- The CLI SHALL NOT count changed shared test code as a requirement-link finding, in the
  tag check or for `--fail-on-tag-findings`.
- When the engine names an unchanged file as unsupported source, the CLI SHALL list the
  file as not analysed and SHALL say that it names an id that the selection looks up. It
  is not a changed file, so the tag check does not list it.
- When the engine reports that it did not search the callers of a symbol, the
  CLI SHALL say so in the human report.
- The revision snapshots SHALL hold the committed bytes of every tracked file
  of the whole repository, whatever directory of it `--repo` names and whatever
  its Git attributes say.
- The CLI SHALL list each changed path that it does not analyse, with the reason.
  A path is not analysed when it is not a source file, when its content or name is
  not UTF-8, when it is a symbolic link or a submodule, or when the engine gives it
  another status than analyzed on one of the revision sides. A file that the engine
  read only in part is therefore listed too, and its reason says so. A changed
  submodule counts as a changed source path.
- A source path is one whose extension the engine reads as a language, one
  whose ending is listed here, or a file without an ending that starts with
  `#!`. Endings are compared without case.
- The endings of the source languages the engine does not read are `ipp`,
  `inl`, `tpp`, `tcc`, `c++`, `cppm`, `pyi`, `pyw`, `pyx`, `rb`, `swift`, `kt`, `kts`,
  `scala`, `bash`, `zsh`, `ksh`, `csh`, `fish`, `ps1`, `psm1`, `bat`, `cmd`,
  `php`, `pl`, `pm`, `tcl`, `awk`, `lua`, `hs`, `ml`, `mli`, `ex`, `exs`,
  `erl`, `hrl`, `zig`, `nim`, `cr`, `d`, `m`, `mm`, `dart`, `jl`, `r`, `sql`,
  `proto`, `vue`, `svelte`, `adb`, `ads`, `f`, `for`, `ftn`, `fpp`, `f77`,
  `f90`, `f95`, `f03`, `f08`, `sv`, `svh`, `v`, `vhd`, `vhdl`, `s`, `asm`,
  `cu`, `cl`, `groovy`, `gradle`, `st`, `scl`, `pas`, `vb`, `fs`, `fsi`,
  `fsx`, `clj`, `cljs`, `cljc`, `lisp`, `el`, `scm`, `rkt`, `hx`, `sml`,
  `elm`, `purs`, `coffee`, `cob`, `cbl`, `sol`, `vala`, `gd`, `ino`, `glsl`,
  `hlsl`, `wgsl`, `metal`, `nix`, `dfy`, `agda`, `idr`, `thy`, `tla`, `h++`,
  `txx`, `inc`, `ixx`, `ccm`, `cxxm`, `c++m`, `cuh`, `pxd`, `pxi`, `nu`,
  `astro`, `bats`, `robot`, `resource`, `feature`, `story`, `hurl`, `slt`,
  `phpt`, `t`, `test`.
- The list holds the endings of files that hold tests in a form of their own, such as
  `bats`, `robot` and `feature`. A data file, such as YAML, JSON or CSV, is not source,
  also when it names a requirement id.
- Every other changed file is listed with the reason `its ending is not that
  of a known source language` and does not fail the gate; `Makefile` and
  `CMakeLists.txt` are examples.
- A changed symbolic link counts as
  a changed source path when its old or new target is a folder or a source path,
  or when the target cannot be decided from the revision's tree.
- If a part of a tree entry's name is not one plain path component by the rules
  of the running system, or two entries would be one file in the snapshot, then the CLI SHALL stop with an error that
  names them.
- For a `--dependency-move`, the CLI SHALL list in that move each changed
  upstream source file that is not analysed, each changed upstream document that
  is not UTF-8, each changed upstream symbolic link and each changed upstream
  name that is not UTF-8, and SHALL report the move as unresolved. An unchanged
  upstream file does neither.
- The analysis of a dependency move reads Rust source only. The CLI SHALL list a
  changed upstream source file of another language as not analysed.
- When a local source file of another language than Rust changed, the CLI SHALL
  report every dependency move as unresolved.
- If a `--dependency-move` names a folder of a repository, then the CLI SHALL
  read that folder as the upstream package.
- The CLI SHALL exit 2 when it may not read `--repo`, and 3 when a tree entry is
  refused.
- The CLI SHALL also list an unchanged source file of a language that impact analysis
  covers when its name or content is not UTF-8, with the reason.
- When the content of a file in another language is not UTF-8, the CLI SHALL give it to
  the engine with each invalid part replaced, because the engine only looks for ids in
  such a file.
- While a changed source path or such an unchanged source file is not analysed,
  the CLI SHALL report the selection as incomplete.
- When `--check-tags` is supplied, the CLI SHALL list each changed source path that
  was not checked for requirement links, with the reason. These are the changed
  source paths that are not analysed, and each file in which the engine names a tag
  relation as unread because the traceability model declares no form of it for the
  language of the file.
- A changed file is checked only when the engine reports it as analyzed, with no unread
  tag relation, on every revision side that it gives a status for.
- The tag check SHALL have one missing-link entry for each symbol, also when the symbol
  changed in several places.
- While a changed source path is not checked, the CLI SHALL NOT report that the tag
  check has no findings.
- If `--fail-on-tag-findings` is supplied and a changed source path is not
  checked, then the CLI SHALL exit 1.
- When `--check-tags` is supplied, the CLI SHALL show missing, invalid,
  unavailable, and non-binding requirement links returned by the engine.
  These findings SHALL NOT produce a nonzero status unless
  `--fail-on-tag-findings` is also supplied. If that option is supplied and at
  least one such finding exists, then the CLI SHALL return a nonzero status.
- For every `--dependency-move` group, the CLI SHALL pass the named upstream
  snapshots to the engine and present their findings separately from the
  local base/head diff. When an upstream revision or source snapshot is
  unavailable, the CLI SHALL identify the unavailable input. The CLI SHALL
  NOT represent that input as having no impact.
- For identical repository snapshots, revisions, options, and available
  specifications, the CLI SHALL produce byte-identical JSON output and stable
  ordering in both formats, without timestamps, temporary paths, or
  host-specific paths.

## Constraints

| ID | Constraint | Type | Validation |
|----|------------|------|------------|
| FR-049-CON-1 | The CLI SHALL delegate symbol extraction, trace binding, impact selection, and reason-chain construction to quire-rs FR-099. | Design | Inspection |
| FR-049-CON-2 | The CLI SHALL NOT implement a second parser, trace-marker grammar, or requirement hierarchy. | Design | Inspection |
| FR-049-CON-3 | The CLI SHALL NOT run builds, tests, or target-project executables while analyzing a change. | Design | Inspection |
| FR-049-CON-4 | The CLI SHALL NOT access the network or write into the analyzed repository while resolving source snapshots. | Security | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-049-AC-1 | Given a local repository and readable base/head revisions, `quire impact` reports changed symbols and source locations, selected tests, each with a filter usable by a test runner of its own language or the statement that it has none, related symbols, and complete reason chains from changed source to each result; the command does not run the selected tests or build the repository. | Test |
| FR-049-AC-2 | Given `--format json`, the command emits a machine-readable report with the engine's `base_revision`, `head_revision`, `changed_files`, `changed_symbols`, `unmapped_changes`, `selected_tests`, `related_implementations`, `selection_complete`, and `findings` fields, plus `caller_search` or `dependency_moves` when requested; without the option it emits the corresponding human-readable information. | Test |
| FR-049-AC-3 | Given an unreadable revision, unavailable specification, extraction failure, unresolved call, or truncated caller search, the output names the affected scope and its status; it does not present incomplete analysis as an empty complete selection or state that unselected tests are unaffected. | Test |
| FR-049-AC-4 | For each changed source file the report gives the engine's language and status. The human report names the languages in which changed files were analysed, with the number of files; a file in a language that impact analysis does not cover, one that could not be read and one that was read only in part are listed as not analysed, each with its reason. No numeric confidence score is given. | Test |
| FR-049-AC-5 | Given `--check-tags`, missing, invalid, unavailable, and non-binding link findings appear in the report and do not fail the command by default; given `--fail-on-tag-findings` as well, the command exits nonzero when at least one such finding exists; using `--fail-on-tag-findings` without `--check-tags` is rejected. | Test |
| FR-049-AC-6 | Given one or more `--dependency-move <repository-path> <old-revision> <new-revision>` groups, the report separately identifies each old/new revision, changed upstream files and extracted items, local references, selected tests with upstream-to-local-to-test reason chains, and unmatched changes as uncovered; an unavailable upstream tree is explicit and is not reported as having no impact. | Test |
| FR-049-AC-7 | Given identical repository snapshots, revisions, options, and available specification artifacts, repeated invocations produce byte-identical JSON and stable result ordering without timestamps, temporary paths, or host-specific paths. | Test |
| FR-049-AC-8 | Inspection of the CLI implementation confirms it reads local snapshots without network access or writes to the analyzed repository, delegates analysis to quire-rs FR-099, and never runs the analyzed project, its build, or its tests. | Inspection |
| FR-049-AC-9 | Every path that differs between the two revisions is analysed, or appears in `not_analysed` (JSON) and on a `Not analysed` line (human) with its path and reason: a source file that is not UTF-8 in either revision, a file of a source language that impact analysis does not cover, a symbolic link, a submodule, a file that is not source, and both names of a rename, names with spaces, quotes and non-ASCII characters included. | Test |
| FR-049-AC-10 | With `--fail-on-tag-findings`, a changed source file that was not analysed makes the command exit 1 and `selection_complete` is false, also when there is no tag finding; a changed file that is not source does not. The list of endings in this document is the one the command uses. | Test |
| FR-049-AC-11 | `export-ignore` and `export-subst` attributes change neither the report nor the exit status. | Test |
| FR-049-AC-12 | `--repo` naming a subdirectory of the repository gives the same report as `--repo` naming its top. | Test |
| FR-049-AC-13 | An unknown revision, two revisions naming one commit, a `--repo` that does not exist or is no Git repository, and a refused tree entry exit 3; a `--repo` that may not be read exits 2. | Test |
| FR-049-AC-14 | A changed upstream file of a `--dependency-move` that is not analysed (source, a document that is not UTF-8, a symbolic link, a name that is not UTF-8) is listed in that move's `not_analysed` with its reason and the move is unresolved; an unchanged upstream file is not listed. | Test |
| FR-049-AC-15 | A tree entry with a part that is not one plain path component on the running system (a backslash separates on Windows and is part of a name elsewhere), and two entries that would be one file in the snapshot, stop the command with an error that names them. | Test |
| FR-049-AC-16 | An unchanged source file of a language that impact analysis covers, whose name or content is not UTF-8, is listed with its reason and `selection_complete` is false; it does not fail the command. An unchanged shell file that is not UTF-8 is listed only when it names an id that the selection looks up. | Test |
| FR-049-AC-17 | A `--dependency-move` that names a crate folder of a repository reports the package of that folder and the changes of that folder only. | Test |
| FR-049-AC-18 | Given changed code in Rust, TypeScript (JavaScript, `.mts` and `.cts` included), Python, C#, Java, Go, C or C++, the C and C++ headers included, that implements an exact id, `quire impact` selects the tests that verify this id in each of these languages, with `filter_kind` and `filter`. The human report names the runner of each filter, and says of a test that has no filter and no `not_runnable` reason that its whole file is to be run. A pattern that holds `*` is quoted there, a disabled GoogleTest test comes with the option that runs it, a CppUTest test with the arguments of its program, a C# test with `dotnet test --filter` before its filter, a Java test with the Maven Surefire option `-Dtest` holding its filter, quoted, and a Go test with `go test` before its filter. The shipped build reads all eight languages. A changed Java file that is not read whole is listed as not analysed and `selection_complete` is false. | Test |
| FR-049-AC-19 | A changed TypeScript, Python, C#, Java, Go, C or C++ file with a tag that names no requirement gives an `invalid_id` entry under `--check-tags` and a nonzero status under `--fail-on-tag-findings`; the same file with an existing id gives no entry and passes. | Test |
| FR-049-AC-20 | With `--check-tags`, a changed source path that was not checked is listed in `tag_check.not_checked` (JSON) and on a `Tag check: not checked` line (human) with its reason, the human report does not say `no findings`, and `--fail-on-tag-findings` gives a nonzero status. This holds for a path that is not analysed, for a file read only in part, and for a file in whose language the model declares no form of a tag relation. | Test |
| FR-049-AC-21 | With `--caller-depth`, the human report says of a changed symbol in a language other than Rust and Go that its callers were not searched. | Test |
| FR-049-AC-22 | A changed local source file in a language other than Rust makes each `--dependency-move` unresolved, and a changed upstream source file in such a language is listed in the `not_analysed` of its move. | Test |
| FR-049-AC-23 | Two edits in one file, with an unlinked function or a blank line between them, give no changed symbol, unmapped change or tag finding for what is between them. An empty file that is added, and a file of which only the mode changed, leave the selection complete. A symbol without a link that changed in two places gives one `missing_link` entry. | Test |
| FR-049-AC-24 | An unchanged test whose tag for a looked-up id was not read, a language without a declared `verifies` form in which the head revision holds tests, and an unchanged source file in a language that impact analysis does not cover, a script without an ending and a `bats`, `robot` or `feature` file included, that names a looked-up id each make `selection_complete` false and are named in the human report, the first with its id, path, line and symbol. The file is also in `not_analysed`. An unchanged data file that names the id is not named. None of them is in `tag_check` or fails `--fail-on-tag-findings`. | Test |
| FR-049-AC-25 | A changed line of a fixture outside every test selects the tests found to run it, with a `shared_test_code` reason. For a fixture of a Python class the report also has a `shared_test_code_changed` finding, `selection_complete` is false, the human report says once to run the whole suite, `tag_check` has no entry and `--fail-on-tag-findings` passes. A hook of a TypeScript `describe` block that shows all its tests leaves the selection complete. A changed constant in a C++ namespace is an unmapped change on its own line and `selection_complete` is false. | Test |
| FR-049-AC-26 | A change that only deletes lines, after which the head file is read only in part, is listed as not checked and fails `--fail-on-tag-findings`. | Test |
| FR-049-AC-27 | `impact` reads the head revision's `spec/` tree by the rules of FR-050-AC-7 to FR-050-AC-9. Each document and directory that was not read is listed in `unread_documents` and on a `Not read` line, `selection_complete` is false, and `--fail-on-tag-findings` exits 1. A head revision with no `spec` entry has an empty specification: nothing is listed for it. | Test |
| FR-049-AC-28 | A selected Go test (quire-rs [FR-099](ix://agent-ix/quire-rs/FR-099)) has the filter kind `go_test`, and `go test <filter>`, run at the repository root, runs it. The revision snapshots hold every `go.mod` file of the repository, so that a test of a module below the root gets `-C` with that module, and a call into another package of the same module is followed with `--caller-depth`. | Test |
| FR-049-AC-29 | A selected Go test that no `go test` argument can run has no filter. The JSON report gives the reason of the engine in `not_runnable`, and the human report says of the test that it is not runnable as given, with that reason. | Test |

## Dependencies

- **Upstream**: quire-rs [FR-099](ix://agent-ix/quire-rs/spec/functional/FR-099)
  defines diff-impact results; it reuses quire-rs
  [FR-062](ix://agent-ix/quire-rs/spec/functional/FR-062) for binding and
  [FR-077](ix://agent-ix/quire-rs/spec/functional/FR-077) for trace lookup.
  [NFR-006](../non-functional/NFR-006-cli-stability.md) governs the stable
  command and output contract.
