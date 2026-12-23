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
  `base_revision`, `head_revision`, `changed_symbols`, `unmapped_changes`,
  `selected_tests`, `related_implementations`, `selection_complete`, and
  `findings`, and the CLI's `not_analysed` list of `path` and `reason`. When requested, caller-search and dependency-move sections are
  represented by `caller_search` and `dependency_moves` respectively.
- The report includes base/head revision identities, changed symbols and
  source locations, selected test names with Rust test-runner filters, related
  symbols, reason chains, unmapped changes, link findings when requested, and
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
- The CLI SHALL render the engine's supported-language and extraction status
  for each analyzed source area. Rust is the supported implementation
  language. When the CLI analyzes a source language other than Rust, it SHALL
  report that source as unsupported and uncovered. The CLI SHALL NOT assign a
  numeric extraction-confidence score.
- The revision snapshots SHALL hold the committed bytes of every tracked file
  of the whole repository, whatever directory of it `--repo` names and whatever
  its Git attributes say.
- The CLI SHALL list each changed path that it does not analyse, with the reason.
  A path is not analysed when it is not a source file, when its source language
  is not supported, when its content or name is not UTF-8, when it is a symbolic
  link or a submodule, or when extraction fails on it. A changed submodule
  counts as a changed source path.
- A source path is one whose extension the engine reads as a language, one
  whose ending is listed here, or a file without an ending that starts with
  `#!`. Endings are compared without case.
- The endings of the source languages the engine does not read are `ipp`,
  `inl`, `tpp`, `tcc`, `c++`, `cppm`, `cs`, `go`, `java`, `js`, `jsx`, `mjs`,
  `cjs`, `mts`, `cts`, `pyi`, `pyw`, `pyx`, `rb`, `swift`, `kt`, `kts`,
  `scala`, `bash`, `zsh`, `ksh`, `csh`, `fish`, `ps1`, `psm1`, `bat`, `cmd`,
  `php`, `pl`, `pm`, `tcl`, `awk`, `lua`, `hs`, `ml`, `mli`, `ex`, `exs`,
  `erl`, `hrl`, `zig`, `nim`, `cr`, `d`, `m`, `mm`, `dart`, `jl`, `r`, `sql`,
  `proto`, `vue`, `svelte`, `adb`, `ads`, `f`, `for`, `ftn`, `fpp`, `f77`,
  `f90`, `f95`, `f03`, `f08`, `sv`, `svh`, `v`, `vhd`, `vhdl`, `s`, `asm`,
  `cu`, `cl`, `groovy`, `gradle`, `st`, `scl`, `pas`, `vb`, `fs`, `fsi`,
  `fsx`, `clj`, `cljs`, `cljc`, `lisp`, `el`, `scm`, `rkt`, `hx`, `sml`,
  `elm`, `purs`, `coffee`, `cob`, `cbl`, `sol`, `vala`, `gd`, `ino`, `glsl`,
  `hlsl`, `wgsl`, `metal`, `nix`, `dfy`, `agda`, `idr`, `thy`, `tla`.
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
- If a `--dependency-move` names a folder of a repository, then the CLI SHALL
  read that folder as the upstream package.
- The CLI SHALL exit 2 when it may not read `--repo`, and 3 when a tree entry is
  refused.
- The CLI SHALL also list an unchanged Rust source file whose name or content is
  not UTF-8, with the reason.
- While a changed source path or an unchanged Rust source file is not analysed,
  the CLI SHALL report the selection as incomplete.
- If `--fail-on-tag-findings` is supplied and a changed source path is not
  analysed, then the CLI SHALL return a nonzero status.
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
| FR-049-AC-1 | Given a local repository and readable base/head revisions, `quire impact` reports changed symbols and source locations, selected tests with filters usable by the Rust test runner, related symbols, and complete reason chains from changed source to each result; the command does not run the selected tests or build the repository. | Test |
| FR-049-AC-2 | Given `--format json`, the command emits a machine-readable report with the engine's `base_revision`, `head_revision`, `changed_symbols`, `unmapped_changes`, `selected_tests`, `related_implementations`, `selection_complete`, and `findings` fields, plus `caller_search` or `dependency_moves` when requested; without the option it emits the corresponding human-readable information. | Test |
| FR-049-AC-3 | Given an unreadable revision, unavailable specification, extraction failure, unresolved call, or truncated caller search, the output names the affected scope and its status; it does not present incomplete analysis as an empty complete selection or state that unselected tests are unaffected. | Test |
| FR-049-AC-4 | Given a non-Rust changed source file, the report identifies the language as unsupported and the source as uncovered; for Rust extraction, it reports the engine's complete, partial, or unavailable status and does not emit a numeric confidence score. | Test |
| FR-049-AC-5 | Given `--check-tags`, missing, invalid, unavailable, and non-binding link findings appear in the report and do not fail the command by default; given `--fail-on-tag-findings` as well, the command exits nonzero when at least one such finding exists; using `--fail-on-tag-findings` without `--check-tags` is rejected. | Test |
| FR-049-AC-6 | Given one or more `--dependency-move <repository-path> <old-revision> <new-revision>` groups, the report separately identifies each old/new revision, changed upstream files and extracted items, local references, selected tests with upstream-to-local-to-test reason chains, and unmatched changes as uncovered; an unavailable upstream tree is explicit and is not reported as having no impact. | Test |
| FR-049-AC-7 | Given identical repository snapshots, revisions, options, and available specification artifacts, repeated invocations produce byte-identical JSON and stable result ordering without timestamps, temporary paths, or host-specific paths. | Test |
| FR-049-AC-8 | Inspection of the CLI implementation confirms it reads local snapshots without network access or writes to the analyzed repository, delegates analysis to quire-rs FR-099, and never runs the analyzed project, its build, or its tests. | Inspection |
| FR-049-AC-9 | Every path that differs between the two revisions is analysed, or appears in `not_analysed` (JSON) and on a `Not analysed` line (human) with its path and reason: a source file that is not UTF-8 in either revision, a file of an unsupported source language, a symbolic link, a submodule, a file that is not source, and both names of a rename, names with spaces, quotes and non-ASCII characters included. | Test |
| FR-049-AC-10 | With `--fail-on-tag-findings`, a changed source file that was not analysed makes the command exit nonzero and `selection_complete` is false, also when there is no tag finding; a changed file that is not source does not. The list of endings in this document is the one the command uses. | Test |
| FR-049-AC-11 | `export-ignore` and `export-subst` attributes change neither the report nor the exit status. | Test |
| FR-049-AC-12 | `--repo` naming a subdirectory of the repository gives the same report as `--repo` naming its top. | Test |
| FR-049-AC-13 | An unknown revision, two revisions naming one commit, a `--repo` that does not exist or is no Git repository, and a refused tree entry exit 3; a `--repo` that may not be read exits 2. | Test |
| FR-049-AC-14 | A changed upstream file of a `--dependency-move` that is not analysed (source, a document that is not UTF-8, a symbolic link, a name that is not UTF-8) is listed in that move's `not_analysed` with its reason and the move is unresolved; an unchanged upstream file is not listed. | Test |
| FR-049-AC-15 | A tree entry with a part that is not one plain path component on the running system (a backslash separates on Windows and is part of a name elsewhere), and two entries that would be one file in the snapshot, stop the command with an error that names them. | Test |
| FR-049-AC-16 | An unchanged Rust source file whose name or content is not UTF-8 is listed with its reason and `selection_complete` is false; it does not fail the command. | Test |
| FR-049-AC-17 | A `--dependency-move` that names a crate folder of a repository reports the package of that folder and the changes of that folder only. | Test |

## Dependencies

- **Upstream**: quire-rs [FR-099](ix://agent-ix/quire-rs/spec/functional/FR-099)
  defines diff-impact results; it reuses quire-rs
  [FR-062](ix://agent-ix/quire-rs/spec/functional/FR-062) for binding and
  [FR-077](ix://agent-ix/quire-rs/spec/functional/FR-077) for trace lookup.
  [NFR-006](../non-functional/NFR-006-cli-stability.md) governs the stable
  command and output contract.
