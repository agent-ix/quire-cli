---
id: FR-017
title: "quire coverage subcommand"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-004"
    type: "implements"
    cardinality: "1:1"
---

## Description

> **CR note (retained retirement rows, PLAT-1236, 2026-11-02):**
> quire-rs FR-050 distinguishes explicitly retired declarations from live
> coverage gaps. The engine retains their identities and withdrawal reasons,
> counts retired targets separately, and excludes them from live unbacked rows
> and contradicted statuses. The CLI SHALL preserve that report rather than
> reinterpret verification cells. The zero-matched-rows strict premise SHALL
> consider both live and retired minted targets: an all-retired scope has
> historical declarations, whereas an empty scope has none. Live and Planned
> unbacked rows, contradicted live statuses and unread measurements SHALL retain
> their existing strict failures beside retired rows.
> The human census SHALL name the separate retired count when nonzero and say
> `no live rows` for an all-retired denominator, rather than claiming no rows
> matched or 100% backing. With no retired rows its existing rendering SHALL
> remain unchanged. Retired row history is exposed by the complete JSON report;
> this change adds no TSV record kind.

> **CR note (explicit reference status selection, quire-rs#409, 2026-09-06):**
> A document reference may select its exact status header with `status_column`;
> omission retains the global `traceability.status.column`. Both use the same
> declared global vocabulary. The CLI delegates selection to the engine; it
> neither guesses aliases nor falls back when an explicitly selected header is
> absent. Existing report-only and strict unread-measurement policy applies to
> each selected reference independently, even when another table is readable.

> **CR note (strict unread measurements, contract core IR51-02, 2026-09-06):**
> `--strict` also fails when the full engine report carries
> `status-column-matches-nothing` or `hollow-denominator`. These structured
> reasons mean configured status evaluation or a published measurement could
> not read its input; empty unbacked/status-lie lists are not evidence of success.
> The complete report is emitted before the nonzero exit. Severity projection
> cannot weaken this gate. Default report-only behavior and other advisory
> reasons, including undeclared status values, remain unchanged.

The CLI SHALL provide a `coverage` subcommand that surfaces the quire-rs
declarative coverage rollup (upstream [FR-050](ix://agent-ix/quire-rs/FR-050))
over a repository, reconciling the trace ids a module's `traceability:` model
declares against the source symbols that carry trace tags.

```
quire coverage [--scope <DIR>] [--module <PATH>]... [--json | --format <human|json|tsv>]
               [--strict] [--severity coverage:<check>=<level>]... [--all-diagnostics]
```

This command shipped before it was authored as a requirement
(2026-08-16, see the CR note below). Its criteria are **read off working code**,
not proposed: it is the most behavior-visible surface this CLI has added in
three releases, and it had no FR, no acceptance criteria and no matrix rows of
its own.

## Behavior

### §A — Two roots from one scope

`--scope` names the repository root. Two roots derive from it and are never
interchanged (quire-rs FR-050-AC-17, CR-045):

- the **document root** `<scope>/spec`, which the corpus is walked from;
- the **code root** `<scope>`, walked for source symbols with the document
  root excluded.

`<scope>` stays the relativization base for every path in the report, so a
compliant repository's output is byte-identical to a pre-split run. A `--scope`
holding no `spec/` is a named error (`MissingDocumentRoot`), never a silent
fallback to walking the scope. `spec/` is convention, not configuration.

### §B — The model is module data

The `traceability:` model comes from the discovered module set, or from
`--module`. With no model in scope the command **refuses**, naming the missing
declaration — it does not guess, since guessing is exactly the agent-grep
behavior the command replaces.

`--module` is **repeatable**, and the set it declares is **closed**: the roots
are used in the order given and REPLACE ambient discovery rather than adding to
it. Neither `IX_FILAMENT_MODULES_PATH` nor the default install root
`~/.ix/filament/modules/` is consulted when any `--module` is given (upstream
[FR-013](ix://agent-ix/quire-rs/FR-013) closed module set). A repository whose
model spans several modules can therefore be measured against exactly the
revisions it pinned, and the report is attributable to them.

This matters because the ambient roots are otherwise **additive**: a module
materialized at a pinned revision and also installed in the default root is
loaded twice, resolution is first-wins, and the ~90 `DuplicateModuleName` /
`DuplicateArchetype` lines that say so precede every batch and read as noise.
The run still produces a verdict; it cannot say which contract revision
produced it.

Because a caller cannot tell an adding flag from a replacing one by watching it
succeed, the resolution order is stated in `--help` rather than left to be
discovered by experiment.

### §C — Report, not verdict

Default output is a human census on **stderr**; `--json` emits the
`CoverageReport` payload on **stdout**, which is the **stable interface** (the
human form may change). The split is deliberate: stdout carries the payload and
nothing else, so `quire coverage --json | jq` is safe with the census still
visible on a terminal. `--strict` exits 1 when any row is unbacked or any status is
contradicted; it is **off by default**, because whether a gap blocks is the
consuming workflow's policy, not this command's
([FR-050-CON-1](ix://agent-ix/quire-rs/FR-050)).

A model matching **zero live and zero retired** rows is reported as itself and fails `--strict`
separately from a clean run — "found nothing" and "all covered" are opposite
states (quire-rs FR-050-AC-14, CR-035). A nonempty all-retired population passes
this nonempty-population premise; other strict failures still apply. The JSON
payload preserves the engine's retired records, their authored cells and
separate counts without manufacturing backing evidence.

### §D — Agent-sized projection (#53)

The primary consumer of this command is an agent, and the full `--json`
payload on a real corpus (~310k tokens) exceeds what one can read. Two levers,
both reusing shapes that already exist:

- **The `coverage` severity pack** — `--severity coverage:<check>=<level>`
  over the checks `unbacked-row`, `status-lie`, `untracked-symbol`,
  `undeclared-status`, riding the same FR-048 machinery (module
  `grammar_severity` ∪ CLI flag, reject-before-read) as `validate
  --severity`. `off` is the projection lever; `error` a per-check gate.
- **`--format tsv`** — the same records, one tab-separated line each on
  stdout (~36% of the JSON size measured), row id leading the data cells and
  a `line` column carrying the engine's 1-based line where the record has one
  (quire-rs FR-050-AC-26; the column predates the data, so its
  arrival needed no format change). `--json` stays exactly as it is: the
  stable program contract.

Projection moves the payload cliff; it does not remove it — a large enough
corpus still needs a file or NDJSON, which is deliberately out of scope until
a consumer needs the whole rollup.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-017-AC-1 | `quire coverage --scope <DIR> --module $M` over a repository whose model matches rows exits **0** and renders the human **census** — the bundle total and the per-document counts — on **stdout**, uncolorized; findings stay on stderr. `--json` and `--format tsv` are unaffected: the census is emitted only in human mode, so a machine payload is still the only thing on stdout in those modes (amended CR-012) | Test |
| FR-017-AC-2 | `--json` emits the `CoverageReport` payload on stdout, and two runs over identical inputs are byte-identical | Test |
| FR-017-AC-3 | The document root is `<DIR>/spec`: a perfectly typed matrix at the repository root or under `plan/` mints nothing, and repo-root `README.md`/`CHANGELOG.md` are never read as documents | Test |
| FR-017-AC-4 | The code walk excludes the document root: a trace-tagged source file under `<DIR>/spec` contributes no symbol, while the same file outside it does | Test |
| FR-017-AC-5 | A `--scope` holding no `spec/` exits non-zero with a diagnostic naming the missing document root by path, carrying machine `kind` `MissingDocumentRoot` under `--diagnostics-format json` | Test |
| FR-017-AC-6 | With no `traceability:` model in scope the command exits non-zero naming the missing declaration, and computes nothing | Test |
| FR-017-AC-7 | `--strict` exits 1 when a non-exempt row is unbacked or a live status is contradicted, including beside explicitly retired rows, and exits 0 on the same repository without it. An unbacked row whose status is planned, blocked or parked is strict-exempt (quire-rs FR-050-AC-64): it neither fails `--strict` nor counts toward an `error`-promoted `coverage:unbacked-row`, so a repository whose only unbacked rows are exempt exits 0 under `--strict`, also with that check promoted to `error`. `--strict` still exits 1 for a contradicted status, for unread status columns or hollow measurements, and for a scope whose declared model matched no rows. `quire coverage` calls only `compute_coverage` and has no evidence path, so the engine's incomplete-evidence-inventory premise does not exist at this CLI. The text census prints `strict-exempt unbacked rows (planned/blocked/parked): N` on its own line when N is nonzero (FR-050-AC-65). Retired records and their authored withdrawal reasons remain in the JSON report without being counted as backing evidence. | Test |
| FR-017-AC-8 | A model matching zero live and zero retired rows fails `--strict` with a diagnostic distinct from the unbacked-rows one, rather than reporting full coverage. A nonempty all-retired population passes this premise when no other strict failure applies. | Test |
| FR-017-AC-9 | (thin boundary) reconciliation is delegated entirely to quire-rs (`compute_coverage`, `extract_tree_scoped`, `trace::bind`); the CLI resolves the two roots, applies path-safety, and renders ([StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md)) | Inspection |
| FR-017-AC-10 | A row whose status value the module's `traceability.status` classes as nothing is reported on **both** surfaces — as an `undeclared_statuses` entry in `--json` and as a rendered line in the human census (grouped by default as AC-31 says) — carrying the authored value verbatim. `--strict` does not gate on it: the exit code for a report whose only finding is an undeclared status is the same with and without the flag (CR-083) | Test |
| FR-017-AC-11 | A module-declared `traceability.source_exclude` glob reaches the source walk: a tagged file matching one contributes no symbol, a tagged file outside every glob still does, and a scope whose module declares none behaves exactly as before (CR-085) | Test |
| FR-017-AC-12 | Each human-census unbacked-row, status-lie and undeclared-status line leads with the row's own id when the record carries one (the declaration names a `row_id_column`) and keeps the reference kind visible in a bracketed trailer — `TC-123 (doc.md) has no backing symbol [traces-to]` — so two rows in the same document render distinguishable lines; a record without a row id renders the reference kind leading, exactly as before. These are the per-finding lines; the default form prints them grouped as AC-31 says. The `--json` payload is unchanged (#51) | Test |
| FR-017-AC-13 | `--severity coverage:<check>=<level>` (checks: `unbacked-row`, `status-lie`, `untracked-symbol`, `undeclared-status`) rides the FR-048 severity machinery: entries layer over module `grammar_severity`, and a malformed entry — or a `coverage:` entry naming a check outside the pack's four, which FR-048's shape-only key validation would otherwise merge as a silent no-op (#57) — is rejected before any document is read. `off` drops the kind's records from **every** output surface (human, `--json`, `--format tsv`), announcing each non-empty suppression on stderr with its count. **Totals semantics:** `totals` and `groups` always describe the full reconciliation, computed before projection, and `--strict` gates on the full computation — projection changes what is rendered, never what is judged. `error` exits 1 when the kind has findings, without `--strict` (#53) | Test |
| FR-017-AC-14 | `--format tsv` emits one tab-separated record per line on stdout: a header naming the nine fixed columns (`kind id document reference status method line targets text`), every record carrying every column (empty where the kind has no value), row id leading the data cells, id lists flattened with `,`, tab/newline in free text replaced by spaces, obligation `parameters` omitted. The `line` column carries the record's 1-based document line where the engine provides one (quire-rs FR-050-AC-26) and stays empty where it does not — the arrival the column was reserved for, needing no format change. Ordering mirrors the JSON arrays; output is byte-identical across runs (#53) | Test |
| FR-017-AC-15 | `--json` honours the global `--pretty`: compact single-line by default ([FR-008](./FR-008-json-output-encoding.md)-AC-1), indented with the flag, the identical parsed value either way. Byte-identity across runs (AC-2) holds in both shapes (#53) | Test |
| FR-017-AC-16 | When a finding record carries the engine's 1-based `line` (quire-rs FR-050-AC-26), the human line's parenthesized locus is the clickable `document:line` form — `TC-123 (spec/doc.md:9) has no backing symbol [traces-to]` — for unbacked-row, status-lie, undeclared-status and no-symbol-row lines; a record without a line renders the bare document exactly as before. AC-31 says when the default form prints such a line. The `--json` payload is unchanged (#51 item 3) | Test |
| FR-017-AC-17 | A `no_symbol_rows` record renders in the human census like every other row-id-carrying kind (grouped by default as AC-31 says) — row id leading, `document:line` locus, reference kind in the bracketed trailer, naming the exempting test-type value: `TC-123 (doc.md:7) is verified by …, which mints no source symbol [traces-to]`, with the value rendered verbatim in backticks where the ellipsis stands. It was JSON/TSV-only; the record explains an unbacked row the census does print, and an explanation only the machine surface carries is one nobody reads (#51, the CR-083 argument) | Test |
| FR-017-AC-18 | The subtraction a declared `source_exclude` makes is observable on the human surface: a census line `N source file(s) excluded by source_exclude` renders when N > 0 and nothing renders at zero, a line `N source file(s) pruned by the scope root's ignore files` renders likewise for files the scope root's own ignore files removed (also in the `symbols` human view, FR-019), and every `SymbolExtraction` diagnostic — a refused glob list (quire-rs FR-050-AC-25), an unreadable source file — reaches stderr instead of being computed and dropped (#51, quire-rs #215) | Test |
| FR-017-AC-19 | The advisory report lists pass through `--json` unmodified: `shared_trace_ids` (quire-rs FR-050-AC-23) carries every status-carrying row id bound by more than one distinct symbol, and `vocabulary_coverage` (FR-059-AC-9) serializes through the same wholesale report encoding — both absent when empty, preserving AC-2 byte-identity for conformant corpora. Neither has a human rendering in this release; that is a deliberate deferral, not an omission (#51 batch note) | Test; Inspection (`vocabulary_coverage` — the CLI serializes the whole `CoverageReport`, and the severity projection does not touch either list) |
| FR-017-AC-20 | `--module` is repeatable and the declared set is closed and ordered: `quire coverage --scope $R --module $A --module $B` reconciles against the union of the two modules' `traceability:` models, in that order, and a module reachable only from `IX_FILAMENT_MODULES_PATH` or `~/.ix/filament/modules/` is not consulted. A module named once emits no `DuplicateModuleName`/`DuplicateArchetype` diagnostic even when a same-named copy is installed ambiently. | Test |
| FR-017-AC-21 | `quire coverage --help` states the resolution order for `--module` — that the roots are used in the order given and replace ambient discovery rather than adding to it — so a caller can tell an adding flag from a replacing one without running an experiment. | Test |
| FR-017-AC-22 | A full report containing `status-column-matches-nothing` or `hollow-denominator` makes `--strict` exit 1 after emitting the structured report, including when severity projection hides findings; the same scope without strict remains report-only, and a repaired control succeeds. | Test |
| FR-017-AC-23 | When two selected reference tables use the global status header and an explicit per-reference override, the native CLI evaluates both under the declared vocabulary. With backed complete rows and both exact headers present, strict succeeds; removing either selected header retains its located `status-column-matches-nothing` diagnostic in JSON, reports with exit 0 by default, and exits 1 under strict without guessing or borrowing the other table's readable header. | Test |
| FR-017-AC-24 | `--json` carries a `binding_census` array with one record per language the binder examined, each with `candidates` and `bound` counts, and a `diagnostics` entry with `reason` `no-symbol-bound` when candidates exist but none bound: given a scope whose source holds a test tagged with a marker the module never declared (`#[tracks("TC-001")]`), the `rust` census record has `candidates` > 0 and `bound` = 0 and `diagnostics` contains a record with `reason` `no-symbol-bound` | Test |
| FR-017-AC-25 | The binary reads C (`.c`, `.h`) and C++ (`.cc`, `.cpp`, `.cxx`, `.hh`, `.hpp`, `.hxx`) sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree holding a tagged Rust test, a tagged Unity test in a `.c` file, a tagged GoogleTest case in a `.cpp` file and an `implements` comment in a `.h` file, under a module declaring `syntax: comment` markers for `c` and `cpp`, `coverage` exits 0 and `binding_census` counts the tag bound in each of `c`, `cpp` and `rust`, and `trace` returns the C and C++ claims with their language. | Test |
| FR-017-AC-26 | A C or C++ function is reported under the name it declares (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): one that returns a pointer or a reference under its own name, and a destructor as `~Name`. A header with the `extern "C"` guard is read. A macro call with a block inside a function body is no definition, so a trace comment above it backs no criterion, even when the macro names a Unity registration. A GoogleTest body that does not count as a test is reported by `coverage` on stderr as `uncounted-test` with its file and line, and backs no criterion. A Unity registration of a function that its file does not define, or defines more than once, is reported there as `unbound-registration` with its file, line and function, and makes nothing a test. | Test |
| FR-017-AC-27 | `coverage` names on stderr, in every output format, each document and source file that the engine report lists as not read, with its path and reason. With `--strict` it exits 1, after the report, when the report has an unread input, a repeated frontmatter key, a repeated row id or a criteria row that no count holds. | Test |
| FR-017-AC-28 | The binary reads Ada and SPARK (`.ads`, `.adb`) sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree holding a tagged test procedure in an `.adb` file and an `implements` comment in an `.ads` file, under a module declaring `syntax: comment` forms for `ada`, `coverage` counts the tag bound in `ada` in `binding_census`, and `trace` returns both claims with the language `ada`. A `.adb` file that is not read whole backs no criterion; `coverage` names it on stderr with its reason, and with `--strict` exits 1. | Test |
| FR-017-AC-29 | In the human form with human-format diagnostics, a diagnostic reason with two or more diagnostics that name a file prints one line per (reason, file), holding the file, the count and the first diagnostic up to its first `; `, then one line for the reason holding the total, the number of files and each distinct remedy or next step the engine gives it, once. `symbol-id-collision` extraction diagnostics are grouped the same way. A diagnostic that names no file, and a reason with a single diagnostic, print as they do ungrouped. The `trace-id-outside-marker` total line also holds the instruction of the first of them, so that it names a marker. No reason is left out. | Test |
| FR-017-AC-30 | `--all-diagnostics` prints one line per diagnostic and per finding, the lines of the ungrouped form. Grouping and the flag change nothing in the `--json` or `--format tsv` output, in the records of `--diagnostics-format json`, or in the exit code. | Test |
| FR-017-AC-31 | In the human form with human-format diagnostics and without `--all-diagnostics`, unbacked-row, status-lie, no-symbol-row and undeclared-status findings that share a kind, a reference kind and a document print one line holding the count and the first of them as AC-12, AC-16 and AC-17 write it. No-symbol-row and undeclared-status findings also need the same test-type or status value to share a line, so that each value AC-10 and AC-17 name is printed; a status-lie status is free text and does not divide a group. Untracked-symbol findings that share a file print one such line. A group of one prints its line as it is. A kind with a group of two or more has one total line with the number of findings and of documents. No finding kind or document is left out. | Test |
| FR-017-AC-32 | The binary reads JavaScript (`.js`, `.jsx`, `.mjs`, `.cjs`), `.mts` and `.cts` sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree with a tagged test in a `.mjs` file, under a module declaring a marker for `typescript`, `trace` returns the claim with the language `typescript` and `matrix` lists the test file for the criterion. A JavaScript file with a line longer than 50,000 bytes backs no criterion; `coverage` names it on stderr with the reason `source-kind-not-read`. | Test |
| FR-017-AC-33 | The binary reads C# (`.cs`) sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree with a test method that has a mark attribute, and a method with another, under a module declaring `syntax: csharp_attribute` forms for `csharp`, `coverage` counts the tag bound in `csharp` in `binding_census`, and `trace` returns both claims with the language `csharp`. A mark inside a comment binds nothing. A `.cs` file that is not read whole backs no criterion; `coverage` names it on stderr, and with `--strict` exits 1. | Test |
| FR-017-AC-34 | The binary reads Java (`.java`) sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree with a test method and a method that each have a mark annotation, under a module declaring `syntax: java_annotation` forms for `java`, `coverage` counts the tag bound in `java` in `binding_census`, `trace` returns both claims with the language `java`, and `matrix` lists the test file for the criterion. A mark inside a comment binds nothing. A `.java` file that is not read whole backs no criterion; `coverage`, `matrix` and `symbols` name it on stderr, and `coverage --strict` exits 1. | Test |
| FR-017-AC-35 | The binary reads Go (`.go`) sources (quire-rs [FR-051](ix://agent-ix/quire-rs/FR-051)): over a tree with a tagged test and an `//ix:implements` directive, under a module declaring a `syntax: go_call` marker and a `syntax: comment` implements form for `go`, `coverage` counts the tag bound in `go` in `binding_census`, `trace` returns both claims with the language `go`, `matrix` lists the test file for the criterion, and `symbols --language go` lists the Go symbols only. A `.go` file that is not read whole backs no criterion; `coverage` names it on stderr, and `coverage --strict` exits 1. | Test |
| FR-017-AC-36 | (PLAT-3192) `coverage` and `matrix` agree on what a test proves (quire-rs FR-050-AC-88). A criterion whose only test never runs (`#[ignore]`, `#[cfg(any())]`, or an ignored or compiled-out module or file) is an unbacked row, and `--strict` exits 1. A criterion backed only by gated tests is backed, is computed `gated` by `matrix`, which `--strict` accepts, and the `coverage` census prints `criteria backed only by gated tests: N` when N is nonzero. | Test |
| FR-017-AC-37 | (PLAT-3193) A requirement document whose criteria were not read (quire-rs FR-050-AC-89), such as one with a misspelled `## Acceptance Criteria` heading, is named on stderr with the reason `criteria-not-read`, and `coverage --strict` and `matrix --strict` exit 1. | Test |
| FR-017-AC-38 | (PLAT-2708) A requirement that gives one criterion id on two rows (quire-rs FR-050-AC-87) passes neither `coverage --strict` nor `matrix --strict`: both exit 1 and name the cause `criterion ids given on two rows`, also when a test that runs is tagged with the id. | Test |

> **CR note (authored after the fact, 2026-08-16):** this document did not
> exist while the command shipped, changed its default root (PR #27) and
> changed what it parses (PR #29). The gap was found by
> agent-ix/quire-cli#31: `coverage` and `properties` had no owning requirement
> anywhere in this repo's spec, so three releases of behavior change had
> nothing to be measured against and no matrix row to contradict. The criteria
> above are read off the shipped command and its existing tests rather than
> proposed, on the FR-019/FR-020/FR-022 backfill pattern from quire-rs CR-042.

## Dependencies

- **Upstream**: [StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md) thin boundary over quire-rs; quire-rs [FR-050](ix://agent-ix/quire-rs/FR-050) (declarative coverage computation), [FR-051](ix://agent-ix/quire-rs/FR-051) (source-symbol extraction).
- **Downstream**: the `gap-analysis` workflow, which consumes the `--json` payload as data and owns the verdict policy.


> **CR-012 note (2026-08-22):** AC-1 is **amended** — the census moves to
> stdout. `agent-ix/quire-cli#59`, `agent-ix/quire-cli#60`; epic
> `agent-ix/quoin#197`.
>
> **This corrects a contradiction, it does not introduce a new contract.**
> [FR-006](./FR-006-io-contract.md) has always said that every subcommand
> puts the *primary result on stdout, all diagnostics on stderr*, and
> FR-006-AC-2 requires a success case to produce **non-empty stdout** (except
> `validate`). AC-1 said the opposite for the human surface, and the
> implementation followed AC-1: `write_diagnostic_human` is `eprintln!` wrapped
> in `RED`, and every human line went through it.
>
> **What that cost** over a real spec repository:
>
> ```text
> quire coverage --scope . > out.txt                  # 0 bytes on stdout; all output to stderr
> quire validate --scope . "spec/**/*.md" > out.txt   # 0 bytes on stdout; all output to stderr
> quire properties --scope . 'spec/**/*.md' > out.txt # 0 bytes
> ```
>
> Three consequences: the obvious command silently produced an empty file; a
> census — `Coverage: N/M rows backed (P%)`, `N/M docs grammar-clean
> (P%)` — rendered in the **same red as every finding**; and a caller could not
> pipe findings without the summary interleaved.
>
> **The #51 WONTFIX is not overturned.** That decision declined *"findings to
> stdout"* and routed it to `--format tsv`, on the grounds that stdout should
> carry only a machine payload so `--json | jq` keeps working. Both halves still
> hold: **findings stay on stderr**, and the census is emitted only in the human
> branch — `--json` and `--format tsv` put nothing else on stdout, so `| jq` is
> untouched. What moves is the census, which is a *result*, and which that
> decision did not consider.
>
> **Never colorized.** A number is not a severity, and a census rendered in
> error red was half the defect.

> **CR-011 note (2026-08-20):** AC-10 and AC-11 are new — the CLI carries the
> two capabilities quire-rs added, in the same release rather than the
> next one.
>
> Both are pure reachability. `undeclared_statuses` (quire-rs CR-083) and
> `source_exclude` (CR-085) are **inert** until this crate renders the one and
> passes the other: an engine field nothing prints is a finding nobody reads,
> and a manifest key nothing forwards is a declaration with no effect whatsoever.
>
> That is the defect the previous programme phase kept finding — `quire-cli` five
> releases behind, so FR-057..061 were unreachable from any command line;
> `vocabulary_coverage` shipped and declared by no module. The mechanical tell it
> recommends is **grep for the symbol from the surface a user actually invokes**,
> and the surface tests are that grep written down.
>
> `--strict` deliberately does **not** gate on an undeclared status. Shipping it
> as a gate would flip repositories red on an engine bump for a condition nobody
> has been told about; promotion is a separate, measured, user-gated decision
> once the corpus is clean. A test asserts the exit code is unchanged, over a
> fixture whose rows are all backed so the undeclared status is the only finding
> — otherwise the assertion would pass on unbacked rows, which `--strict` gates
> on legitimately.

> **CR note (row-id-leading findings, 2026-08-21, #51):** AC-12 is new. The
> human renderer printed the reference **kind** per finding line (`traces-to
> (spec/doc.md) has no backing symbol`, four identical lines for four rows),
> while `UnbackedRow`, `StatusLie` and `UndeclaredStatus` all already carry
> `row_id: Option<String>` — the id was computed, serialized to `--json`, and
> never rendered. That omission is why downstream consumers parsed the
> megabyte-scale JSON payload to answer questions the human output had
> already computed. Of the row-id-carrying record kinds, `no_symbol_rows`
> still had no human renderer at all at this point (JSON-only), and the
> `path:line` prefix waited on the engine — both closed by the engine
> below (AC-16/AC-17). The stdout/stderr split of AC-1 is
> deliberately untouched here.

> **CR note (#51 close-out, 2026-08-21, quire-rs batch):** AC-16..19
> are new; AC-14's `line` column is now populated. Three decisions recorded:
>
> 1. **`no_symbol_rows` renders (AC-17).** The consistent move: it is the
>    fourth row-id-carrying kind, and the record exists to *explain* an
>    unbacked row the census already prints — leaving the explanation
>    JSON-only re-creates exactly the finding-nobody-reads defect AC-10
>    closed for `undeclared_statuses`. It is deliberately outside the AC-13
>    severity pack: the pack's checks mirror engine-gateable kinds, and a
>    no-symbol row is an exemption note, not a gateable finding.
> 2. **#51 item (2) — findings to stdout — is WONTFIX, superseded by
>    `--format tsv` (AC-14).** TSV puts full, row-id-carrying,
>    line-carrying records on stdout in grep/cut-able form, which is what
>    the item was for, without breaking AC-1's invariant that stdout carries
>    only a machine payload (`quire coverage --json | jq` with the census
>    still visible). AC-1 stands unamended, deliberately.
> 3. **`shared_trace_ids` / `vocabulary_coverage` (AC-19) get no human
>    rendering this release.** Both are advisory-first engine lists
>    (quire-rs CR-087/CR-091); they pass through `--json` wholesale, and a
>    human/TSV rendering is deferred until a consumer asks — the same
>    promotion-is-a-measured-decision posture as AC-10's `--strict` stance.

> **CR note (pre-release review fixes, 2026-08-21, #57 / SR-007):** two
> AC-13/AC-14 hardenings out of the pre-release review gate. (1) AC-13's check
> vocabulary is **closed**: FR-048 validates only a `--severity` key's shape
> (deliberate for `validate`, where grammars are module-declared and open),
> so a typo'd coverage check merged, matched nothing, and silently did not
> project — the entry is now rejected before any document is read, naming
> the four valid checks. Entries for other grammars keep the FR-048 open
> posture unchanged. (2) AC-14's tab/newline-replacement clause gains a
> pinning test: a corpus measurement found no statement
> carrying a structural character, so no corpus fixture could exercise the
> guard and mutating it to the identity left the suite green.

> **CR note (closed module set, 2026-09-06, agent-ix/quire-rs#405):** `--module`
> becomes **repeatable** and the declared set becomes **closed** — the roots are
> used in the order given and replace ambient discovery rather than adding to
> it. AC-20/AC-21 are new (§B). The flag took a single value, so a repository
> whose `traceability:` model spans several modules could not name them all and
> fell back to discovery, which re-admits the ambient install root; that is the
> upstream defect quire-rs#405 records, and this is its CLI half. `validate`,
> `properties` and `symbols` resolve module sets through the same helper and
> take the same flag shape for the same reason — one resolution order, or the
> commands disagree about which module is in scope for the same invocation.
> Additive: a single `--module` behaves exactly as before, and omitting it still
> discovers.

> **CR note (agent-first output, 2026-08-21, #53):** AC-13..15 are new (§D).
> One deliberate change to an existing surface rides with them: the `--json`
> payload was unconditionally pretty-printed (`to_string_pretty`) while the
> global `--pretty` was silently ignored; AC-15 brings `coverage` onto the
> FR-008-AC-1 posture every other JSON surface has. Whitespace-only — the
> payload parses identically, `--pretty` reproduces the previous byte shape,
> and AC-2's cross-run byte-identity holds in both. `--format tsv` is also
> the first rendered surface `no_symbol_rows`, `diagnostics` (where
> `uncatalogued-verification-method` reports), `obligations` and
> `implements` have ever had.

