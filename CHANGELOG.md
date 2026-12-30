# Changelog

All notable changes to `quire-cli` are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
The public contract under SemVer is the subcommand surface, exit codes, and JSON
output schemas (see `spec/non-functional/NFR-006-cli-stability.md`).

## [Unreleased]

### Crosswalk sets

- Uses a Quire engine that reads crosswalk sets, the separate files that a
  module lists under `crosswalk_sets`. An older `quire` refuses a module with
  that key. (minor)
- `quire publish-check` also names restricted crosswalk sets, and each entry of
  its JSON output has the new member `kind`. (minor)

## [0.62.1] — 2026-12-29

- Intel Macs (`x86_64-apple-darwin`) are no longer built: there is no release
  binary, npm package or `ix` module package for them. Apple silicon Macs are
  unchanged. 0.61.0 and 0.62.0 never completed their npm publish, so npm moves
  from 0.60.0 to this version.

## [0.62.0] — 2026-12-29

- Uses Quire engine 0.75.0. Repository modules can opt in to structural
  Rust verification markers using compiler-provided attributes on native
  tests (PLAT-3357).

## [0.61.0] — 2026-12-27

### Verified approval evidence in export (PLAT-2845)

- `quire export --verify-approval PATH` asks Engineering Assurance to verify the
  signed approval before export. Repeat the flag for additional approvals. JSON
  input and failed verification are refused before a converter runs. (minor)
- Converter containment failures identify the failed host capability when the
  executor supplies its bounded diagnostic. (patch)
- On Windows, export finds default tools on PATH when their filenames end in
  `.exe`, avoiding a tool-not-found failure. (patch)

### Quire engine and module packaging

- Uses Quire engine 0.74.0 from its release tag. The engine adds the versioned
  Filament schema bundle and improves diagnostics on malformed tables and
  incomplete evidence. (minor)
- `quire coverage --strict` fails when an obligation table has a malformed
  row boundary and an adjacent record would otherwise escape checking. (minor)
- The `ix` release includes an Intel Mac package. The module packaging tool
  supports helper programs beside the main binary, accepts packages up to 512
  MiB, and records release asset names that resolve in the catalog. (minor)

## [0.60.0] — 2026-12-26

### `ix quire` module (AGE-2374)

- Each release also carries `quire` as an `ix` module: one package for each platform and an `ix-index.json` that lists them. The npm and Cargo installs do not change. (minor)
- `quire update` in a copy that `ix` installed names `ix update` and runs nothing. (minor)

### Cut-off table rows, field limits and Relationships rows (quire-rs `d913744e`)

- `validate` exits 3 for a line that looks like a table row but is in no table, such as one below a blank line, in a section whose rows are read into a record. The line used to be dropped, so a document that passed can now fail. Join the row to its table, or put an example in a code block. (minor)
- Every declaration that names verbs reads `## Relationships` rows as links, so `relations` and `validate --okf` count them. A required relation is met by such a row, and a row to a type the relation does not allow is reported. (minor)
- Reads a module that declares `traceability.field_limits`, `row_order` or `link_agreement`, and reports what they find. (minor)
- A C file that defines or undefines `RUN_TEST`, `UNITY_BEGIN` or `UNITY_END` holds no Unity test, so a criterion only it tagged is no longer backed. A finding for a redefined GoogleTest, CppUTest or Unity fixture macro names the line of the directive. (minor)

### Evidence kinds (quire-rs FR-106)

- Reads a module that declares `evidence_kinds` or `provides`, and a clause with `needs`. The command refused the first and the last before. (minor)
- `validate` names each evidence kind and fact that no registry in use declares. (minor)

### Module `depends_on` in `validate` (PLAT-3195)

- `validate` and `export` exit 3 with no output on stdout when a module in use declares a `depends_on` that no module of that name meets. It used to validate. Installed modules can meet a dependency. (minor)
- `validate`, `export` and `clauses` exit 3 for a module whose `depends_on` is not a list of `name` and `version_range` entries, and so do `relations` and `matrix` with `--module`. The whole list used to be ignored. (minor)
- Only the first module of each name meets a dependency. (minor)

### Blank and frontmatter-less records in path queries (PLAT-3218, PLAT-3219)

- `relations --path-query` is `partial`, with a `partial_source` gap naming the file, for a record file that is empty or holds only white space, and for any page of prose without frontmatter below `spec/` other than a `README.md`. It was `complete`. With `--strict` such a report exits 1. (minor)

### Tests that never run, and unread criteria (PLAT-3192, PLAT-3193)

- `coverage --strict` exits 1 when a criterion's only test never runs, as `matrix --strict` does. A criterion backed only by gated tests is computed `gated` and counted in the `coverage` census. (minor)
- A strict run exits 1 when a requirement gives one criterion id on two rows (`criterion ids given on two rows`). (minor)
- A clause set with a member its schema does not declare fails to load, so `publish-check` refuses it and names the member (PLAT-2959). (minor)
- `coverage`, `matrix` and `relations` name a document whose criteria were not read, such as under a misspelled heading, and their `--strict` runs exit 1. A requirement with no criteria section at all is one of them. (minor)
- `quire edit` exits 3 and writes nothing when more than one section answers to `--heading` or `--block-id`. It used to change the first one. (minor)
- `assurance` no longer exports a `verifies` relation from a test that never runs, such as an `#[ignore]` test. (minor)
- `coverage` and `matrix` JSON binders and `symbols` JSON records carry `gated: true` for a test that runs only under some condition, and a criterion's computed status can be `gated`. The field is left out when false. (minor)
- Where a module declares an `in_effect` test, on a required relation or a flow step, the results of `relations`, `validate --okf` and `assurance` depend on the current UTC day: the same files can pass one day and fail the next (PLAT-3195). (minor)
- A `<!--` inside inline code no longer opens a comment, so the headings after it are read. A `<!--` that follows other text on its line opens one only when a `-->` closes it. (patch)

### Clause module dependencies (PLAT-3194)

- `clauses evaluate` and `clauses diff` load the installed modules that a `--module` declares as dependencies, and name each missing one. (minor)
- A failed `clauses` module set load names each unregistered name, the installed module that declares it, and the loaded module versions and directories. (patch)

### Declared reference fields (quire-rs `dd581360`)

- `extract --semantic` resolves references to corpus members supplied from other repositories, matching `validate` (PLAT-3052). (patch)
- A frontmatter field that a module declares through
  `body_extraction.emit_edges`, such as `serves`, is read as a corpus edge.
  `extract` lists it, `assurance` exports it and reports a dangling target, and
  the registry-aware validation, coverage and relation commands read it, so a
  run can report findings it did not before. (minor)

### Unread pages, trace markers and shared schemas (quire-rs `35df3d45`)

- A TypeScript call in a helper that is assigned to a name or an object
  property, or in the constructor of an unnamed class, no longer backs the test
  around it. Coverage can drop, and `matrix --strict` or `coverage --strict`
  can fail where it passed: put the marker in the test body. 0.59.0 and earlier releases count
  such a call. (minor)
- A Python comment above the first statement of a class or block, or trailing a
  decorator, is read as part of that declaration, so a marker there backs its
  test. A comment above the first statement is not read by 0.54.3 through
  0.59.0. A comment trailing a decorator is not read by 0.59.0 alone. (patch)
- Where no module declares an `id_pattern`, a page without frontmatter that is
  named after a standard, of the kind `IEC`, `IEEE`, `ISO`, `ISO-IEC` or `RFC`
  such as `ISO-9001.md`, is no longer named as not read, so it no longer fails
  `--strict`, also where no loaded document has a numbered id. A page that states
  another id, such as `FR-002`, is still named, and so is one that states
  `SENSOR-1` where no loaded document has a numbered id. 0.59.0 is affected.
  (patch)
- A page without frontmatter is named when any id it states is of a kind the
  corpus uses, also when the first is not (`SHA-256-hashing.md` with the heading
  `FR-002`), so `--strict` can fail where it passed. `impact --check-tags` reports
  a link to any of these ids as unverifiable. 0.59.0 looks at the first only.
  (patch)
- `impact --check-tags` reports a link to a criterion, such as `FR-902-AC-1`, as
  `unverifiable_id` when its requirement is stated only by a page that was not
  read, also a page named after it such as `FR-902-title.md`. 0.59.0 reports
  `invalid_id`. (patch)
- Reading a large source file takes time in proportion to its size. (patch)
- A TypeScript marker that writes an id as a template literal, alone or in a
  list, binds it. 0.54.3 through 0.59.0 do not bind it. A list with a dotted
  name such as `Criteria.off` beside quoted ids binds those ids; 0.59.0 alone
  reads no marker there. (patch)
- `validate --okf` warns `unknown-type` for a document whose `type` differs from
  an archetype name only in letter case, such as `fr` for `FR`: trace targets
  and relations pass such a document over. `validate --okf --strict` can fail
  where it passed. 0.54.3 through 0.59.0 give no warning. (minor)
- The `trace-id-outside-marker` finding writes a comment marker with a bare id,
  so the line it gives binds, and names the marker for an id on a function that
  a `fuzz_target!` calls. 0.54.3 through 0.59.0 write a quoted id in a comment
  marker, which binds nothing. (patch)
- A `frontmatter_schema_ref` may name a file of another module of the same load,
  such as `../<module>/schemas/shared.json`. 0.59.0 refuses the module. `schema`
  reads one module and `relations --path-query` checks each module by itself, so
  both still refuse such a reference. (patch)

### Tool evidence kit

- Each release attaches the kit and its run record for each Linux target, beside
  the self-test runner archive.

## [0.59.0] — 2026-12-24

An entry that changes a flag, a subcommand or an exit code ends with its SemVer
label (NFR-006).

The `(major)` changes deviate from NFR-006, which asks for a major version and
a one-release deprecation warning for them. They ship in a minor version because
the version is still 0.x, and no earlier release warned about them.

### Go source and change impact (quire-rs `93d069f7`)

- `coverage`, `trace`, `matrix`, `symbols` and `impact` read `.go` files, and the
  marker calls and `//ix:implements` directives in them, under a module that
  declares `go` tag forms (PLAT-2648, FR-017). `symbols --language go` lists them.
- `impact` selects Go tests with the filter kind `go_test`, the arguments of
  `go test`, and follows callers in Go with `--caller-depth` (PLAT-2651,
  FR-049). A test that cannot be run as given has no filter, and `not_runnable`
  says why. The revision snapshots hold the `go.mod` files of the repository.
- A `.go` file with a syntax error is not read and is named as not read, so
  `coverage --strict` now exits 1 on it, where the file was ignored before.
  That holds for Go 1.26 `new(value)` and Go 1.27 generic methods too. (minor)

### Tool evidence kit

- `quire selftest --run --kit <path>` writes one Markdown document about the
  installed release: intended use, a result for each claimed function, a fault
  check for each, anomaly documents and limits (FR-053). (minor)
- The shipped tests now include eight fault checks, which need `/bin/sh`, `cat`,
  `chmod`, `head` and `sed`.

### Java source (quire-rs `aa7448c7`)

- `coverage`, `trace`, `matrix`, `symbols` and `impact` read `.java` files and the
  mark annotations in them, under a module that declares `java` tag forms
  (PLAT-2995, FR-017). `impact` selects Java tests with the filter kind
  `java_method`, `<package>.<class>#<method>`, and no longer lists a changed
  `.java` file as a language it does not cover.
- A `.java` file with a syntax error is not read and is named as not read, so
  `coverage --strict` now exits 1 on it, where the file was ignored before
  (FR-017-AC-34). Valid Java 25 with a statement before `super(...)` is also not
  read: it is reported as a syntax error, and `coverage --strict` exits 1. A
  module `source_exclude` glob is the way out for `coverage`, `trace` and
  `matrix`; `impact` does not apply it. (minor)
- The same engine revision reads a TypeScript interface with an optional
  property named `abstract`, and treats as unread a TypeScript file with an
  error in an `enum` or `interface` declared inside a function.

### Records without requirement documents, and Float32 and Float64 (quire-rs `a6e0e774`)

- `validate` and `coverage` no longer report `archetype-matches-nothing` for a
  corpus that holds no requirement or test document, so `validate --okf --strict`
  over such records exits 0 (PLAT-3039). An archetype that no loaded module
  declares is still reported. (patch)
- `Float32` and `Float64` are kernel scalar types and take a unit (PLAT-3040).

### C# source (quire-rs `f2f2a7da`)

- `coverage`, `trace`, `matrix`, `symbols` and `impact` read `.cs` files and the
  mark attributes in them, under a module that declares `csharp` tag forms
  (PLAT-2996, FR-017). `impact` selects C# tests with the filter kind
  `dotnet_test_filter`, the value of `dotnet test --filter`, and no longer lists
  a changed `.cs` file as a language it does not cover.
- `coverage --strict` now exits 1 on a `.cs` file that is not read whole, where
  the file was ignored before (FR-017-AC-33). (minor)

### JavaScript, `.mts` and `.cts` source (quire-rs `34619ce3`)

- `coverage`, `trace`, `matrix` and `impact` read `.js`, `.jsx`, `.mjs`, `.cjs`,
  `.mts` and `.cts` files as TypeScript (PLAT-1667). Tags in them now count, and
  `impact` no longer lists a change to one as a language it does not cover.
- Minified JavaScript (`*.min.js`, or a line longer than 50,000 bytes) is not
  read and is named as not read with the reason `source-kind-not-read`, so a
  strict run over such a tree now fails.
  A module `source_exclude` glob is the way out for `coverage`, `trace` and
  `matrix`; `impact` does not apply it, so a changed minified file is still
  listed as not analysed. (minor)

### Trace output identifies the traced content

- Every claim record of `trace --json` carries `sha256`, the SHA-256 of the
  source file it was read from, so the output changes when a traced test's body
  changes (FR-052).

### Inspection records, frontmatter keys and wrapped statements (quire-rs `7bd1e618`)

- `matrix` has a new status, `inspection-record`, for an untagged criterion that a
  `Pass` row of an `Inspections` document names and no `Fail` row does. It is not
  backing: `--strict` fails and counts these (FR-026-AC-19). (minor)
- Frontmatter `1:` beside `1.0:` is now a repeated key (FR-004-AC-31). (minor)
- A frontmatter key whose text does not fit its tag, such as `!!int x:`, now makes
  the frontmatter unreadable: `validate` fails, and `coverage` names the file as not
  read, failing under `--strict` (FR-004-AC-31). (patch)
- `validate` findings change: an EARS statement wrapped over several lines is read
  as one, and an `-ing` word between em dashes no longer opens the oracle span.
  (patch)
- A reference that names a metric row, such as `NFR-001-M-1`, is no longer
  reported as dangling where its declaration reads that document's archetype.
- `clauses` output carries a clause's `notExcludable` reason.

### Grouped coverage diagnostics

- The human form of `coverage` prints the diagnostics of one reason as one line
  per file, then one line with the total and the remedy, and groups
  `symbol-id-collision` the same way. Row and symbol findings print one line per
  kind, reference kind and document, with a count, the first one and a
  total. `--all-diagnostics` prints a line each, as before. JSON and TSV output,
  `--diagnostics-format json` and exit codes are unchanged (FR-017-AC-29 to
  AC-31). (minor: new flag)

### Module manifests that are not files (quire-rs `423bdbee`)

- A module in a search root whose `manifest.yaml` is a directory, a pipe, or a
  link to a directory or to nothing was skipped. The command now fails and names
  it (FR-004-AC-30). (patch)
- `properties` exits 3, not 4, when a discovered module's manifest cannot be
  read, as `validate` and `coverage` do. (major)
- `coverage`, `matrix`, `relations` and `properties` with a bad module root
  (`manifest.yaml` is a directory) beside a good one now exit 3; `validate` keeps
  FR-004-AC-26. (patch)
- A refused `$ref` under a module's schema base is quoted as the module wrote it.

### C and C++ macro marks and section bodies (quire-rs `fab1ef43`)

- A module can declare a `syntax: c_macro` trace form, a macro mark above a C or
  C++ definition, `IX_TRACE("FR-007-AC-1");` (PLAT-2994).
- A `section_body` value keeps its subsections, so `extract` and the rules of that
  locator see them (PLAT-2902).
- `validate` verdicts change with this pin: a required section with text only
  under deeper headings was `empty` and now passes, and a value that starts and
  ends with a `{{...}}` marker around real text now counts as content. (patch)

### Security

- A module can no longer make `quire` read a file outside its own root: a
  `frontmatter_schema_ref` that was absolute, held `..` or named a symbolic link
  leading out was read, and `schema` printed it (PLAT-2562, FR-005-AC-4). The fix
  is in the engine. `validate` and `properties` now say why the engine refused a
  type at load, after "unknown type". Shown on `quire` 0.54.3, a 0.58.0 build and
  a build of 0.59.0 made before the fix; releases up to 0.58.0 are affected, and
  this release has the fix. (patch)
- `relations --path-query` checked a module file's path and then opened it by
  name. A file that became a link during the query was read wherever it pointed.
  It is now opened through a handle on the module root (FR-005-AC-9).

- A `--scope` whose `manifest.yaml` was a directory, a pipe, or a link to a
  directory or to nothing was passed over without a word, and discovered
  modules were used in its place. It is now that one module, and the command
  says it failed to load (PLAT-2562, FR-004-AC-29). (patch)

### Input that was not read

A strict run can fail now that passed before: read the files it names. These
are exit-code changes (minor: exit 1 keeps its meaning).

- **Unread documents passed `--strict`** (PLAT-2550, shown on 0.54.3, a 0.58.0
  build and an earlier build of this release; other releases were not run).
  `coverage`, `matrix` and
  `relations` passed over a document or source file they could not read or parse.
  They name each one on stderr, and `--strict` exits 1 (FR-017-AC-27,
  FR-026-AC-18, FR-030-AC-31). `impact` lists them in `unread_documents`, its
  selection is incomplete and `--fail-on-tag-findings` exits 1 (FR-049-AC-27).
  `validate --strict` fails on a document its glossary scan or bundle cannot read
  (FR-004-AC-28), and `assurance` refuses (FR-020-AC-10).
- **JSON output:** the `coverage`, `matrix` and `relations` reports hold
  `unread_documents` and `unread_sources`, and the `relations` and `parse`
  reports hold `repeated_keys`. Each is absent when empty. (minor)
- **A path query said `complete` over input it had not read** (PLAT-2581,
  0.58.0, the first release with `--path-query`, is affected; 0.59.0 has the
  fix). It was reproduced on an earlier build of 0.59.0 and on the build at
  `d7eb315e`. A link or a submodule under `spec/`, a tracked document under an
  ignore rule, a `.MD` document and an unclosed frontmatter block were passed
  over. The ignored and `.MD` documents are read; the others are named and the
  report is `partial` (FR-050-AC-7 to AC-10).
- **A repeated frontmatter key was accepted without a word** (PLAT-2901, every
  release up to 0.58.0): the last value won. `parse`, `validate`, `coverage`,
  `matrix` and `relations` name the key and both lines. `validate` exits 3, with
  or without `--strict`. `coverage`, `matrix` and `relations` exit 1 with
  `--strict` (FR-002-AC-6, FR-004-AC-28).
- **A criteria row that no count holds now fails `--strict`** in `coverage`,
  `matrix` and `relations`, for example a row of a table whose id column has
  another header (FR-017-AC-27, FR-026-AC-18, FR-030-AC-31).

The engine move from `quire-rs` `80511330` to `fc22b71b` carries these, and its
own change to how a trace marker binds (PLAT-2556): a marker counts from the
syntax of its test and no longer from its text, so coverage and matrix numbers
can change.

- **Evidence can drop.** Up to 0.58.0, a Rust, Python or TypeScript marker that
  was commented out, quoted in a string or docstring, or written on a function
  nested in a test backed a criterion. It does not now, and `coverage --strict`
  can fail where it passed. Compare `coverage --json` before and after, and for
  each criterion that lost its backing write the marker on the test itself, as an
  attribute, a decorator or a call in its body. A comment form binds only from
  the comment block above a test, when its pattern or `template` writes the
  comment opener. (minor)
- A path-qualified attribute such as `#[ix_trace_rs::trace(..)]` now binds.

### Deeply nested source

- A deeply nested valid source file no longer ends the run with a stack overflow
  and no report for the repository (PLAT-2550, releases 0.33.0 to 0.58.0, in
  Rust, Python and TypeScript). A file with more than 4,096 declarations nested
  in one another is named as unread. (patch)

### Added

- `symbols`, `coverage`, `trace`, `matrix`, `relations` and `assurance` read Ada and
  SPARK sources (`.ads`, `.adb`) and the tags in the comment block above a declaration,
  under a module that declares `ada` tag forms (PLAT-2672, FR-017). An Ada file that is
  not read whole is named as unread. `impact` does not analyse Ada and lists a changed
  Ada file as `uncovered_language`. (minor)
- The engine moves to quire-rs `f997a612`, which also reads C and C++ files that have a
  macro name in a class head, in a class body or among the specifiers of a declaration,
  so coverage and matrix numbers for those trees can change, and refuses a module
  reference that leaves the module root (PLAT-2562).
- The `quire selftest --run` record carries `expectedTests`, every test the
  binary ships, also when `--case` picks some (PLAT-2719, FR-047).
- `quire impact` analyses TypeScript (`.ts`, `.tsx`), Python (`.py`), C and C++ as
  well as Rust (PLAT-2528, FR-049). A change in one language selects the tests in
  the others that verify the same id, and `--check-tags` reports a tag that names no
  requirement in each of them. Such a change was only listed as not analysed before.
- The JSON report has `changed_files`, with the language and the analysis status of
  each changed source file on each side, and `tag_check.not_checked`, the changed
  source that was not checked for requirement links, each with its reason. The human
  report names the languages it analysed.
- `quire impact` names each test tag it could not read for an id of the change, each
  language whose test tags the module does not declare, and each unchanged source file
  in a language it does not read that names such an id. The selection is then
  incomplete. A change of a fixture, suite or hook selects the tests found to run it
  (`shared_test_code`), and says to run the whole suite when others could use it.
- `quire impact` counts more endings as source it does not read (FR-049 has the list):
  test files such as `.bats`, `.robot` and `.feature`, C++ modules, `.h++` and `.inc`
  among them. A changed one is listed as not analysed and fails
  `--fail-on-tag-findings`. (minor)
- C (`.c`, `.h`) and C++ (`.cc`, `.cpp`, `.cxx`, `.hh`, `.hpp`, `.hxx`) files
  are now read as source (PLAT-1562). `quire symbols` lists their symbols, and
  `coverage`, `trace` and `assurance` read their trace tags. A module declares
  the tag forms for `c` or `cpp`, each with `syntax: comment`.
- A C function counts as a test when the file itself includes `unity.h` and
  `RUN_TEST` names the function directly in the body of `main` in the same file,
  between `UNITY_BEGIN()` and `UNITY_END()`. A runner in another file, or a
  `RUN_TEST` in a helper or a nested block, does not count.
- A C++ test counts when the file itself includes `gtest/gtest.h` (`TEST`,
  `TEST_F`, `TEST_P`, `TYPED_TEST`, `TYPED_TEST_P`) or
  `CppUTest/TestHarness.h` (`TEST`, `IGNORE_TEST`). An include through another
  header, `gmock/gmock.h` included, does not count, and neither does a test
  inside an `#if` or `#ifdef`. Such a test body gives an `uncounted-test`
  warning with its file, line and cause. There is no such warning for a Unity
  test.
- A data-schema member can be marked `x-quire-property-field-reference`
  (PLAT-1445). With `true`, a present value must be a string naming a row of the
  same record's `## Properties`; with `"list"`, that row must also hold a list.
  `quire validate` reports a failure as `semantic.record-invalid`. A module
  without a `semantic` block has no record, so its values are not checked.

### Changed

- **Exit codes** (PLAT-2731, FR-007). A finding exits 1: `impact
  --fail-on-tag-findings` (was 4) and a `fix` dry run with references to fix
  (was 3). A named input that cannot be read as text, whose path runs
  through a file, that is a symbolic link loop (`validate` gave 2) or whose
  name is too long exits 3 in every command (`properties` gave 4). A record
  `selftest --run` cannot write exits 4. (major)
- **Paths** (PLAT-2730, FR-005). A positional document and `--content` accept
  `..` in every command, `validate` and `lint` included, which used to refuse
  it. A script that relied on that refusal to filter foreign paths has to check
  them itself. `--module` and `--out` still refuse `..`, and `selftest --out`
  now does too. (major: `selftest --out` now refuses a path it accepted)
- The engine moves from quire-rs v0.73.1 to its main (`419fa77b`), which changes
  what `symbols`, `coverage`, `trace`, `matrix`, `relations` and `assurance`
  report for C and C++ sources (PLAT-2770).
  - A `.h` that the C grammar cannot read, or reads with a fault while the C++
    grammar finds a symbol C does not, is read as C++. Its symbols have the
    language `cpp`, so its trace tags need a `cpp` tag form, and their ids
    change.
  - Code disabled by a literal `#if 0`, or in the `#else` of a literal `#if 1`,
    gives no symbol, test or claim.
  - A Unity `RUN_TEST` of a function the file does not define exactly once gives
    an `unbound-registration` warning; the rest of the file is read.
  - A file-level macro call that reads like a definition gives an
    `unnamed-declaration` warning and is not listed, a pure virtual destructor
    is not listed, and operators and destructors inside a function body give a
    `definition-in-body` warning.
- `quire impact` treats each edit of a file on its own. Before, everything between the
  first and the last edit counted as changed, so that untouched functions were reported
  as changed, selected tests and failed `--fail-on-tag-findings`. An added empty file and
  a change of the file mode have no changed lines. `tag_check` has one `missing_link`
  entry for each symbol.
- The engine then moves to quire-rs `80511330`, which brings change impact analysis
  beyond Rust, reads every table of a section, names repeated frontmatter keys
  (PLAT-2873, PLAT-2901), names an unnamed typedef struct, union or enum after its
  typedef (PLAT-2832) and gives the reason a clause does not apply (PLAT-2669).
- **JSON output:** a selected test has a `filter_kind`. `filter` is for the runner of
  the test's own language, and is absent when no filter selects the test. Disabled
  GoogleTest tests and CppUTest tests have kinds of their own. A caller
  search has a `status`: callers are followed in Rust and Go source only.
- The tag check says `not checked` for each changed source file it did not check, and
  no longer says `no findings` beside one. `tag_check.coverage` names the languages of
  the files that were checked.
- **Exit code of `--fail-on-tag-findings` (minor):** it exits 1 for a changed file of
  which only a part could be read, and for one in whose language the module declares
  no form of a tag relation. It also fails for a changed Rust test with a tag that
  names no requirement. It passes for a TypeScript, Python, C or C++ change whose tags
  are right, which failed as not analysed before.
- An unchanged file that is not UTF-8 makes the selection incomplete in every language
  that impact analysis covers, not only in Rust.

- The engine is quire-rs 0.73.1 at `93d069f7`, with its `c-symbols`,
  `cpp-symbols`, `ada-symbols`, `csharp-symbols`, `java-symbols` and `go-symbols`
  features.
- A tree that holds C or C++ files can give different results than under 0.58.0,
  which ignored them: more symbols and tags, and new warnings. Where the
  specification declares trace rows and the only tests are C or C++ tests that
  bind no trace id, `coverage` now reports `hollow-denominator`, and
  `coverage --strict` fails. (minor)
- `quire validate` reports a finding on a nested frontmatter member at that
  member's own line, not at the line of its top-level key.
- A module that already used the name `x-quire-property-field-reference` can
  now fail to load. A mark that cannot be checked is refused: a value other than
  `true` or `"list"`, a mark in a schema position the check does not read, or a
  schema document that holds the name and uses a reference or identifier
  construct the loader cannot follow. A document that validated before can now
  report a marked value that names no suitable row. (minor)

### Fixed

- The README's `assurance` example and three other statements match the program
  (PLAT-2727).
- `quire edit --out`, `quire fix --write` and `quire selftest --run --out`
  replace a file in one step, so a write that fails part way leaves the file as
  it was (PLAT-2560, FR-051). A directory that allows no new file now refuses the
  write. `fix --write` names the files it wrote and did not write. The file is
  now a new one, so another hard link to it keeps the earlier content.
  Writing in place could lose a document in 0.54.3, 0.58.0 and an earlier
  build of this release, the versions it was run on. (patch: the write that is
  now refused exits nonzero)
- `quire impact` lists every changed path it does not analyse, with the reason
  (`not_analysed` in JSON, `Not analysed` lines in the human report), and reports
  the selection as incomplete while changed source is among them.
  `--fail-on-tag-findings` then fails. Before this, the tag check could pass over
  changed code that nobody analysed: a file that is not UTF-8, a path under
  `export-ignore`, `--repo` naming a subdirectory, or an extension outside the
  source list. Shown on 0.54.3, 0.58.0 and an earlier build of this release, the
  versions it was run on
  (PLAT-2603, FR-049). Source is what the engine reads as a language, plus the
  languages it does not read; a changed symbolic link that may lead to source
  counts; a tree entry that the running system does not read as plain path names, or two entries that
  are one file on the file system, stop the command (exit 3); a `--repo` that may
  not be read exits 2. A `--dependency-move` of a crate folder reports that
  folder's package. (major: exit codes 2 and 3 where the command ran before, and
  `--fail-on-tag-findings` now fails on source that was not analysed)
- `quire impact --dependency-move` marks every move `unresolved` when any changed
  source file is not Rust, analysed or not, because the move analysis reads Rust
  tests only; a gap in an upstream snapshot marks it too. Each move has a
  `not_analysed` key. (minor)
- `quire impact` reads revisions from Git's trees and blobs, so `export-ignore`
  and `export-subst` no longer change them, and `tar` is no longer needed.
- `quire impact` exits 3, not 4, for an unknown revision, two revisions naming
  one commit, or a `--repo` that is no Git repository. (major)
- `quire symbols` prints every diagnostic of its report on stderr in the human and TSV
  forms too, including those that only binding finds (PLAT-2760, FR-019).

### Known limits

For C and C++:

- A requirement can still look tested or implemented when it is not. Code under a
  conditional other than a literal `#if 0` or `#if 1` counts as code. At file
  level, `DEFINE(*check_led())(int x) { }`, or a guard macro before a call with a
  block, can be read as a function (FR-051-AC-67 of `quire-rs`).
- Many files cannot be read in full, mostly because of macros that the grammar
  does not know, such as an export macro before the return type. A file can also
  be unreadable where a conditional splits a brace; the usual `extern "C"` guard
  is read. Each such file is reported on stderr by name, and `coverage --strict`
  exits 1 on it.
- A definition whose own name cannot be read is left out with an
  `unnamed-declaration` warning.

## [0.58.0] — 2026-12-20

### Added

- Add `quire relations --path-query` over local Git snapshots. The report
  preserves distinct path witnesses, their source spans, joined evidence,
  and any gaps or traversal limits.

### Changed

- Adopt quire-rs 0.72.0 (tag `v0.72.0`) for typed path queries, resolved
  declaration locations, and scoped evidence joins (PLAT-2445).
- The engine includes enterprise domain profile 2.0.0 with the generic
  classification levels `public`, `internal`, `confidential` and
  `restricted` beside profile 1.0.0 (PLAT-2347).

## [0.57.0] — 2026-12-16

### Changed

- Adopt quire-rs 0.69.0 (tag `v0.69.0`), including support for
  `traceability.vocabulary_coverage.enabled_when_any` so requirement
  vocabulary checks remain inactive for governance-only corpora (PLAT-2185).

## [0.56.1] — 2026-12-12

### Added

- `quire validate --okf --vault` validates a vault of notes in place: the
  directory itself (positional, `--scope` or each `--repo` DIR) is the document
  root, notes whose frontmatter has a `type` or an `id` are validated wherever
  they sit, and prose notes with neither are skipped with no finding (FR-014 §D, PLAT-2182).

### Changed

- Adopt quire-rs 0.67.1 (tag `v0.67.1`). Modules that opt in to
  `located-relationships` extract format 2 with named, source-located
  relationships and separate bounds at both ends. Aggregate roots derive
  their members from admitted composite rows.
- Validation checks typed references against loaded corpus members and
  reports cycles in typed relationship rows. Frontmatter relationship targets
  contribute their declared edge without also being scanned as body links.

### Fixed

- Lock `serde_json` to the patched 1.0.157 release used by the engine.

## [0.56.0] — 2026-12-11

### Changed

- `quire trace --lean-traces <FILE>` reads theorem bindings from an
  `ix-trace-lean` compiler export for the selected repository's SHA-1 Git
  HEAD and source scope. An explicitly requested missing file warns and
  preserves the other trace results. Lean claims show exporter provenance
  and can have an absent source line.
- Adopt quire-rs 0.67.0 (tag `v0.67.0`), which retires the Lean source-comment
  format. Use the compatible `spec-artifacts-process` module from
  [spec-artifacts-process #202](https://github.com/agent-ix/spec-artifacts-process/pull/202)
  or later.

## [0.55.0] — 2026-12-11

### Added

- `quire trace` supports Lean 4 theorem links when the selected module declares
  a Lean marker form. Use `--repo ORG/REPO=DIR` for qualified criterion IDs and
  prefixes.

### Fixed

- `quire relations` human output now names each counterpart a relation's `to_where` rejected, with the field and its value (or `absent`), beneath the row, so a `GAP` row shows its reason. `--json` is unchanged.

### Changed

- Adopt quire-rs 0.66.1 (tag `v0.66.1`) for Lean theorem extraction and named
  criterion resolution in Lean and QSL.
- Adopt quire-rs 0.65.0 (tag `v0.65.0`). The checked semantic clause language is
  `filament`, not `quire` (engine #814). `quire impact --check-tags` entries for
  invalid, unverifiable and non-binding findings now carry the engine's changed
  `symbol` and revision `side` (`base` or `head`); `source_line` is removed and
  `line` is the engine's line, shown for non-binding attributes only. A symbol present on
  both revisions now gives one entry per side, including for invalid and
  unverifiable ids. The
  `--dependency-move` runner `filter` is the engine's.

## [0.54.4] — 2026-11-30

### Fixed

- Self-test run records no longer include the local output directory in
  `retainedLocation`; they carry only the record's file name. The record is
  still written to the chosen destination.

## [0.54.3] — 2026-11-29

### Fixed

- Self-test run records now carry the embedded intended-use and feature-risk
  rating documents, preserving their authored text for validation reports.
  Their tool identity is `quire-cli`, matching the ratings' repository namespace.
- Self-test version strings no longer retain surrounding whitespace; the
  anomaly-set producer version uses the same normalized value.

### Added

- Identified, unassessed anomaly records for the huge-exponent semantic-output
  validator panic, missing CI execution of real-converter checks, the real-tool
  target's build-wrapper prerequisite, and linked-engine qualification trace
  gaps and failed engine tag attestations. Existing engine anomaly documents
  remain included in run records.

## [0.54.2] — 2026-11-29

### Fixed

- `impact` no longer fails at random with `Broken pipe`. `tar` can exit at the
  end-of-archive marker before all of `git archive`'s output has been written to
  it; that is no longer an error. With `--dependency-move`, the same race could
  report a readable upstream as unavailable.
- When `git archive` or `tar` fails while `impact` reads a revision, the error
  names the command, the revision, its exit status and its stderr, and both
  processes are waited for before the temporary directory is removed.

## [0.54.1] — 2026-11-29

### Fixed

- Adopt quire-rs 0.64.1 (tag `v0.64.1`). A schema holding a number outside the
  finite `f64` range no longer panics `validate`; the schema is refused with the
  number and its JSON pointer.

### Removed

- FR-020-AC-10 and the release compatibility table in FR-020. The criterion
  only checked past releases' version strings and lockfiles; the reader's
  accept and refuse behaviour stays covered by FR-020-AC-9.

## [0.54.0] — 2026-11-29

### Fixed

- When `validate` finds no modules, it bootstraps them with
  `quoin module ensure-defaults` (Quoin 0.30.1 or newer) and names that command
  in its diagnostic, instead of the removed `quoin plugin ensure-defaults`.

### Added

- How-to guides for the newer commands, including running self-tests and where
  the Mermaid renderer and verify tools come from.

### Changed

- **`quire selftest` runs a configured subset of the normal test suite.** The
  embedded case set is gone. Each Linux release publishes
  `quire-selftest-runner-v<version>-<target>.tar.gz`; install it, then
  `quire selftest --run` runs the listed tests against the installed binary,
  offline. The `strace`/`bwrap` write sandbox, the `not-executed` status and
  the quire-rs embedded case are removed.
- Adopt quire-rs 0.64.0 (tag `v0.64.0`). Coverage output can carry the `waived`
  cause and a `waived` flag on an unbacked row.

## [0.53.5] — 2026-11-28

### Changed

- Adopt quire-rs 0.63.5 at revision `3c458cbb5e74bec9f491dd9c2f8cc79dc8926852` so `quire trace` can load current Process modules that declare `traceability.table_assertions`.

## [0.53.4] — 2026-11-26

### Added

- Opt-in semantic extraction exposes structured records and typed reference
  locations against explicit repository members and composed modules.

### Changed

- Update the engine to 0.63.3, including cross-repository source identity,
  process handoff receivers, and typed enterprise stage extraction.

## [0.53.3] — 2026-11-26

### Added

- **Analyze change impact from a source diff (PLAT-1890).** `quire impact`
  selects potentially affected tests and reports related code, findings,
  reason chains, and caller-search results in human or JSON form.

## [0.53.2] — 2026-11-26

### Added

- Updated the quire-rs dependency to 0.63.2.

## [0.53.1] — 2026-11-25

### Changed

- **Self-test records retain embedded anomaly documents (PLAT-1642, #246).** Run
  records include the exact raw anomaly documents embedded by quire-cli and
  quire-rs, with paths qualified by their source repository. The anomaly set
  contains no Quoin records, and its producer version matches the run's tool
  version.

### Known anomalies

- **CI and release publication are manually dispatched (AN-001).** CI and
  release workflows do not run automatically for pushes or pull requests.
  Release publication starts through manual dispatch. Tag attestation runs on
  `v*` tag pushes and is separate from CI validation of changes on `main`.


## [0.53.0] — 2026-11-24

### Added

- **Run self-tests from the installed binary.** `quire selftest --list` shows
  embedded quire-cli and quire-rs cases; `quire selftest --run` executes selected
  cases and records their outcomes. Linux execution uses a write sandbox and
  fails closed on unsupported operating systems.
- **Private vulnerability reporting.** `SECURITY.md` directs suspected
  vulnerabilities to GitHub's private reporting form.

### Changed

- **Export approval records are identified as unverified claims.** The approval
  table labels each verdict as an unverified claim, includes the SHA-256 of its
  source file and tag object, and states that verdicts are not re-verified.
  The default PDF table text is 9pt.
- **Exports use committed source and reproducible provenance.** Markdown exports
  read the input blob, commit, committer date, and attributes from the source Git
  repository. They include the running CLI and engine versions and preserve a
  declared producer identity. A release tag may name the source commit or a
  first-parent ancestor when the intervening changes are limited to files under
  the input directories. Output no longer depends on the wall clock, timezone,
  host, or output path.
- **Clause diffs include output-catalog changes.** Human, TSV, and JSON output
  report added, removed, and changed outputs and their producers.
- **Traceability commands name dropped declarations.** Commands that compute over
  a traceability model refuse when quire-rs drops part or all of the declaration
  and identify the dropped item. Coverage, matrix, relations, and JSON export
  also report dropped required relations as errors instead of silently omitting
  them.
- **Adopt quire-rs v0.63.1 (PLAT-1873).** This includes the v0.62.3 changes: root-scoped
  ignore files, symlink diagnostics without following sources, warning-level
  extraction diagnostics in coverage/assurance/symbols/trace, ignored-source
  coverage, qualified `verifies` resolution, and duplicate-key rejection in
  assurance JSON. PLAT-1873 adds declaration source spans for typed cross-module
  references. v0.63.1 resolves imported relationship targets, supports trace
  targets minted from frontmatter `id` values, and preserves scalar `owner`
  metadata during typed extraction.

### Known anomalies

- **Main CI and release verification are dispatch-only (AN-001).** CI does not
  run automatically for pushes or pull requests. The release workflow is also
  manually dispatched, and creates the GitHub Release and publishes npm only
  when `publish=true`. Tag attestation runs on `v*` tag pushes and fails closed
  because retained build evidence is unavailable.

## [0.52.1] — 2026-11-22

### Fixed

- `quire update --help` and `quire update -h` print the command help and exit 0 in an npm install. The npm launcher used to intercept them, print the npm update notice and exit 1.

## [0.52.0] — 2026-11-18

- **Explicit closed module sets for clause commands (PLAT-1684, #221).**
  `quire clauses evaluate` and `diff` accept repeated `--module` roots and load
  their edge and role vocabulary only from those roots.

## [0.51.0] — 2026-11-17

- **Adopts quire-rs v0.62.2 (PLAT-1769).** Flow-rule `any_of` validation now follows
  module-local schema references, checks referenced enum values, and reports the
  resolved enum vocabulary.

## [0.50.0] — 2026-11-17

- **Direct trace markers bind criteria without matrix rows (PLAT-1767).** A direct marker on a non-ignored test now tags its live criterion even when no declared matrix row cites it. Requires quire-rs v0.62.1.

## [0.49.0] — 2026-11-16

- **Preserve flow-rule load diagnostics (PLAT-1770).** `quire relations --flow` now reports the module path and invalid rule value or remediation when a module's flow rules cannot be loaded.

## [0.48.0] — 2026-11-16

- **Generic flow reports (PLAT-1479, #214).** `quire relations --flow` lists remediation names in human output; JSON preserves structured remediation names, descriptions and declared changes. Requires quire-rs 0.62.0.

## [0.47.0] — 2026-11-16

- **Health-data-flow relation mode (PLAT-1756).** `quire relations --health-data-flows` projects classified architecture connections into a deterministic health-data-flow report, including explicit gaps for incomplete records.

## [0.46.0] — 2026-11-15

Adopts quire-rs 0.61.0 (engine 0.61.0): `quire relations` now carries the engine's semantic record data.

- **Record-aware `quire relations --json` (PLAT-1441, FR-030-AC-26).** The relation report passes through the engine's FR-084 record data, so semantic records and reverse rows appear in the JSON output instead of being dropped.
- **`quire export --approval` accepts release-verify results (PLAT-1761, #208; FR-038, FR-040).** `--approval` takes an `engineering-assurance.release-verify-result/v1` document as well as an approval-verify result. An invalid release result is refused with exit 3 (previously not an accepted input).
- **`quire export` output changes (#200; FR-038, FR-035).** Approval-table cells may carry U+200B break points after every 16 characters, so extracted PDF/DOCX text can differ from the raw cell text. Approval-table columns are sized from the longest unbreakable run. A bundle's front matter no longer ends in a page break.
- PLAT-1418: `quire relations --design` renders the quire-rs design-element join (FR-041): per requirement the design elements that realize it, with their `realized_criteria`, and an explicit gap when there are none. It conflicts with `--relation` and `--strict`, and exits 3 when no loaded module declares `traceability.design_relations` or an entry names no declared relation.
- **`quire matrix` design column (PLAT-1587, PLAT-1589; FR-043).** `matrix` calls quire-rs `design_matrix`: a `Design` column between `Statement` and `Binders` (and `design`, `design_state` in TSV), `Design gap:` lines, `--format human`, and `--repo <ORG/REPO>=<DIR>` for sibling-repository elements (`repo:` lines, a TSV `repo` column; conflicts with `--scope`). `--strict` also exits 1 for each live requirement with an uncovered design block, naming `design gap: [<repo>:]<document> <check>` on stderr. Output is unchanged when no module declares `design_relations`.

## [0.45.0] — 2026-11-13

Adopts quire-rs 0.60.0: the FR-058 `when_any` selector on `required_relations` (PLAT-1674), `criticality_field` on obligation sources (PLAT-1597), `design_matrix` (PLAT-1587) and `carried_fields`/`field_consistency` (PLAT-1578).

- PLAT-1554: `quire relations (--scope <DIR> | --repo <ORG/REPO>=<DIR>...) [--relation <NAME>]... [--json] [--strict]` renders the quire-rs two-way relation coverage report (FR-030). `quire validate --okf --repo <ORG/REPO>=<DIR>...` validates the members as one corpus and names the member on each finding. `validate --okf` adapts to `Spec::with_bundle_package` returning a `Result`.
- **`validate --okf` loads `when_any` (PLAT-1573).** Adopts quire-rs 0.60.0 with the FR-058 `when_any` selector on `required_relations` (PLAT-1674): a module declaring it loads instead of failing with `unknown field when_any`, and only documents in scope of a condition are reported (FR-014-AC-17).
- **`quire export` (PLAT-1435).** Exports a Markdown artifact to PDF or DOCX. Pandoc (and Typst for PDF) run only through `engineering-assurance producer-execute`; exit 3 for a missing converter or invalid input, exit 4 for a converter failure.
- **`quire export` default template (PLAT-1606).** A Markdown export now reads the committed blob of its input from the source git repository in process (`--source-repo`, `--source-rev`, `--release`), refuses uncommitted or filtered input, and generates a title page (title, document id, version, release, source commit, committer date), a table of contents, and a header and footer with `Page N of M`, identically for PDF and DOCX.
- **`quire export` Mermaid diagrams (PLAT-1604).** Each `mermaid` block of a Markdown input is rendered to a PNG by `mmdr` (`--mmdr`, or PATH), one `engineering-assurance producer-execute` request per block before pandoc, and swapped for the image by a generated pandoc Lua filter. A block that fails to render is exit 4 naming the document, ordinal, line and section; a missing `mmdr` is exit 3. Block lines come from quire-rs `extract_diagrams` (PLAT-1682).

## [0.44.0] — 2026-11-12

Adopts quire-rs 0.59.1: the loader refuses an explicit null for several manifest keys (PLAT-1484), and the reference check scans every table under a declared section (PLAT-1491).

- PLAT-1421: `quire publish-check --module <dir> [--format human|json]` refuses a module whose clause sets carry restricted text. It exits 2 naming each `authority/id@version`, and 0 with `no restricted clause sets` otherwise (FR-029). The engine decides which sets are restricted.
- PLAT-1473: deleted the vendored `tests/fixtures/iso` copy of the quire-rs ISO module and the `make refresh-fixtures` target; tests and `make bench` use the repo's own `validate-mod` fixture.

## [0.43.0] — 2026-11-12

- **`validate --okf` renders `BundleFinding.line` (PLAT-1489).** A located bundle finding (`dangling-trace-reference`, `reference-kind-mismatch`, bridged document errors under `--strict`) prints `<path>: line <N>: <message> [<reason>]` and its JSON record carries `line`, `path` and `reason`; unlocated findings are unchanged (FR-014-AC-12..16).

## [0.42.0] — 2026-11-12

Adopts quire-rs 0.58.0: FR-058 `where` selector on `required_relations` (required-relation findings are advisory in both postures, PLAT-1477) and located engine findings (locator value lines, `BundleFinding.line`, `record_validation` with its own schema, PLAT-1478).

## [0.41.0] — 2026-11-12

Adopts quire-rs 0.57.0: kind-typed cell references (`reference-kind-mismatch`, FR-049-AC-10..18, PLAT-1472), `criticality` on each coverage-matrix requirement, and dangling-reference findings located at the source document path.

- **`validate --okf --strict` (PLAT-1408).** `--strict` runs the bundle under the Strict posture and exits 3 on any finding, so a dangling `mitigates` (or any edge) target prints the source document path, the edge type and the missing id (FR-014-AC-11).
- **`quire matrix` shows requirement criticality (PLAT-1413, FR-028).** The Markdown table gains a fifth column, `Requirement Criticality`, and the TSV a sixth, `requirement_criticality`, repeating the requirement's frontmatter value on each criterion row. A requirement with no value renders `unassigned`; `--format json` is unchanged apart from the engine's new optional `criticality` key on each `requirements[]` entry. Consumers that parse the Markdown or TSV by column count must accept the extra column. Adopts quire-rs with FR-082.

- **Adopt quire-rs 0.54.0 (PLAT-847, CR-215).** Only explicit markers bind a `verifies` relation. `quire trace --json` verifies records no longer carry `provenance`; `quire provenance` no longer lists the `binding_census.self_named` capability; the assurance golden drops the `provenance` field; `matrix`'s unmatched-tag warning says to write the declared marker form. `quire trace` refuses, naming the languages, when the build cannot read a language in the tree (quire-rs FR-077-AC-7). The quire-rs dependency tracks `branch = "main"`.

- **npm publishing moves to the shared `publish-native-npm` action (PLAT-1012).** `release.yml` now publishes `@agent-ix/quire-cli` and its four platform packages through `agent-ix/nodejs-actions/publish-native-npm` (`static-musl`, so the Linux packages carry no libc restriction). The repository-owned launcher `npm/quire-cli/bin/quire.js`, `quire-dist package-npm`, `verify-published`, `set-version` and `verify-release`, and the `make dist-package`, `dist-verify`, `dist-verify-published` and `set-version` targets are removed; `quire-dist verify-binary` stays. The documented local `npm.ix` publish path, which depended on those commands, is removed. FR-023, FR-024 and NFR-008 are removed, FR-022 and US-007 are rewritten, and ADR-0003 supersedes ADR-0002.

- **Breaking: digests and hashes removed from outputs.** `quire properties --json` no longer emits `statement_hash` on a criterion obligation. The `quire assurance` v1 export locator is `{path, line}` only (no `digest`), obligations carry no `statement_hash`, and symbol ids are JSON-array identity parts rather than SHA-256 hex. `quire clauses` human binding output no longer prints a clause-set digest. Follows quire-rs assurance-v1 edited in place.

## [0.40.1] — 2026-11-11

- **Adopt quire-rs 0.56.1.** `quire matrix` and `quire coverage` bind criterion tags again in a repository with no TestMatrix rows (PLAT-1392). Since 0.54.0, such a repository rejected every criterion tag as `criterion-tagged-outside-row`, which turned quire-spec-language `make ci` red. `quire trace` gives Rust trait-impl methods trait-qualified symbol ids, `<Type as Trait>::method`, so several `impl From<X> for T` no longer report `symbol-id-collision` (PLAT-1393).

## [0.40.0] — 2026-11-10

- **Breaking: `quire schema` and `quire validate` refuse a module manifest whose `semantic` block carries `semantic_core` (quire-rs PLAT-1369).** This reverses the 0.38.0 acceptance of `semantic_core` 0.3.2 and 0.3.3; remove the key from the manifest.

- **`quire coverage --strict` exempts planned, blocked and parked rows (PLAT-1386).** Adopts quire-rs FR-050-AC-64..66: the `--strict` verdict and an `error`-promoted `coverage:unbacked-row` count only non-exempt unbacked rows, so a repository whose only unbacked rows are `planned`, `blocked` or `parked` exits 0. The text census prints `strict-exempt unbacked rows (planned/blocked/parked): N` when N is nonzero. FR-017-AC-7 amended.

## [0.39.0] - 2026-11-09

- **Breaking: adopt quire-rs 0.55.0.** Trace binding is marker-only; a trace id written outside a marker no longer binds and is reported by a new trace-id-outside-marker advisory. A module that declares `trace_tags.legacy` is refused at load. The engine adds a shell source-symbol adapter and structural Python and TypeScript `implements` forms.

## [0.38.4] - 2026-11-08

- Adopt quire-rs 0.53.0 with the corrected matrix-row binding behavior for source trace tags.

## [0.38.3] - 2026-11-04

- Adopt quire-rs 0.52.1, which honors a declared raw `section_body` alongside a semantic model-table locator in the same heading.

## [0.38.2] - 2026-11-03

- Adopt quire-rs 0.52.0, which reads module-declared composition metadata for semantic relationship extraction.

## [0.38.1] - 2026-11-02

- Adopt quire-rs 0.51.0 for explicit module-declared retirement and separately reported historical coverage rows.
- Preserve explicitly retired coverage declarations and their withdrawal reasons without counting them as live unbacked rows. Strict coverage distinguishes an all-retired scope from a scope with no matched declarations; live and Planned gaps still fail.
- Show the separate retired count in the human coverage census, using `no live rows` for an all-retired denominator.

## [0.38.0] - 2026-11-02

- **Breaking:** align `quire assurance` with the current quire-rs assurance-v1 contract by removing `--repository` and `--revision` inputs and the `source` output premise.
- Keep `quire schema` loading current semantic module manifests that carry the legacy informational `semantic_core` field; the embedded bundle remains authoritative.
- Pin quire-rs 0.50.4, including the reviewed semantic-loader and matrix performance fixes, and align native/npm release package versions.

## [0.37.1] - 2026-10-28

- Update to quire-rs 0.50.3, which honors optional trace targets whose archetype is absent from the corpus.

## [0.37.0] - 2026-10-24

- **Added `quire check-lock` (IR-736, US-008).** Checks distributed Git `Cargo.lock` revision coherence across repositories under the normalized agent-ix policy; typed `Cargo.lock` intake, no network access.
- Adopt shared `ix-cli-kit` self-update and CLI helpers.

## [0.36.2] - 2026-10-07

- Update to quire-rs 0.50.2, which retires the ISO log archetype's special index handling.

## [0.36.1] - 2026-10-01

- **Engine: quire-rs 0.50.1** (semantic-schema 0.3.0, quire-code-parse 0.2.2).
- **Removed recorded versions, SHAs, measurements and pin copies** from specs, tests and comments (#115).

## [0.36.0] - 2026-10-01

- **Engine: quire-rs 0.50.0.** The pin moves forward to the v0.50.0 release. It embeds semantic-core 0.3.2 only: a module declaring semantic_core 0.3.0 is refused.
- **Removed recorded revisions, digests and pin copies.**

## [0.35.1] - 2026-10-01

- **Engine: quire-rs 0.49.1.** The pin moves forward to the v0.49.1 release.

## [0.35.0] - 2026-09-30

- **Engine: quire-rs 0.49.0.** The pin moves forward to the v0.49.0 release.
- **`schema_digest` removed from the assurance export (#107).** The assurance export no longer carries a `schema_digest` field.
- **The `data_schema` reference is `{ schema }` only.** A `data_schema` reference that also names a digest is rejected as ambiguous.

## [0.34.0] - 2026-09-28

- **Added `quire matrix` (PLAT-1078, FR-026).** Renders the engine's computed `CoverageReport.coverage_matrix` — requirement → criterion → binder symbols → computed status — on stdout as markdown (one `## <document>` table per requirement, statements cut to 80 characters, binders as `path:line:column` with ` (ignored)` markers), `--format json` (the engine's value verbatim plus the `engine` provenance block) or `--format tsv`. It never writes a file. `--strict` exits 1 on zero criteria or on any `untagged`/`tagged-by-ignored-test` criterion; `method-without-symbol` never fails it. `--scope`/`--module` resolve exactly as `coverage` resolves them, through the same shared computation. There is no `--severity` flag.
- **Engine: quire-rs 0.48.0 — changes what binds.** Adds `coverage_matrix` to `coverage --json` for modules declaring an `obligations:` source. **A range in any trace form now binds nothing.** Before 0.48.0 a legacy `// Trace: A..B` tag bound `A`, and a range inside a `verifies` or `implements` marker minted one relation keyed on the literal `A..B`. Now neither endpoint binds, and no `A..B` relation is minted. This holds for every range shape in all three forms. Each such range is reported once as a `range-in-trace-tag` diagnostic. A legacy list that continues past a range still binds the other ids it names. As a result, totals, `unbacked_rows` and `backed` can change for any repo that wrote ranges in its tags, so `quire coverage --strict` can go from pass to fail on such a repo. **Remedy:** write each id out in full (`FR-1-AC-1, FR-1-AC-2, …`). Separately, an obligation's own id (for example an NFR-metric `{document}-M-{row}` id, or one rendered from the module's `id_format`) now counts as declared, so a tag naming it no longer appears in `untracked_symbols` or `unmatched_tags`.

## [0.33.0] - 2026-09-22

- **Engine: quire-rs 0.47.1 (PLAT-974).** The pin moves to the v0.47.1 release, whose semantic layer embeds `@agent-ix/semantic-core` 0.3.0 and requires bundle artifacts to list their `operations`. This is what the default Filament modules now declare. IT-145 now checks the pin's shape (by `rev`, with an exact `=` version) rather than a SHA restated across the changelog and specification; `cargo --locked` checks that the lock agrees.
- **`package-npm` emits only the platforms actually built, and a post-publish resolvability gate closes the loop (PLAT-885).** The launcher's `optionalDependencies` is now derived from the artifacts present in a given run, never from a hardcoded four-platform list — a platform this run didn't build is simply absent, not pinned to a version that was never published. A new `quire-dist verify-published` command (`make dist-verify-published REGISTRY=<url>`) asserts, after publish, that every declared platform package actually resolves at its pinned version in the target registry; it fails on an unresolved package and on an empty dependency set. `0.32.1`–`0.32.3`'s already-published dangling pins are unchanged — this fixes the generator for future releases.
- Added the `quire trace` subcommand (PLAT-879): structural forward
  (`--id [--prefix]`) and inverse (`--symbol`/`--file`) lookup over the
  quire-rs trace-search index (upstream FR-077/PLAT-844). Claims
  (`verifies`/`implements`) and citations stay in separate JSON subtrees and
  separate human sections, the second headed `Citations (N) — NOT
  verification evidence`; a zero-match query returns `resolved: false` with
  exit code 0. Every claim/citation record carries `language` and
  `confidence` derived per-record from the engine's own
  `language_confidence`, never a hardcoded per-language table. Added the
  `skills/trace` agent skill.
- Bumped the `quire-rs` pin to `7efe616880610469f4577139c76856e18ef20fc6`
  (PLAT-844 merged), which carries `src/symbols/trace_search.rs` and the
  `SymbolGraph.mentions` field `quire trace` depends on.
- Bumped the `quire-rs` pin to `523e47f61ca5532c3c86064ed4872a1c5de3ed02`
  (PLAT-850), carrying the Python (PLAT-868) and TypeScript (PLAT-882)
  symbol adapters' port from hand-rolled scanners to tree-sitter via
  `quire-code-parse`. Still quire-rs 0.46.0: only the commit moves. The two
  ports change the symbols an extraction observes on Python/TypeScript
  sources but touch neither the `assurance-v1` schema nor this CLI's
  surface.

## [0.32.3] - 2026-09-20

No source change from `0.32.2` (`d61afb2`, PLAT-850) — this release exists
solely to republish that commit's artifact correctly. `0.32.2`'s npm.ix
package was built before the commit that produced it was finalized: `git
commit --amend` ran after the release build, not before, so the binary's own
`quire provenance` reported `cli.sourceRevision` as a commit (`e723b59`) the
amend then made unreachable from any branch, with `cli.sourceState: "dirty"`.
The engine leg was unaffected (it's read from `Cargo.lock` content, not live
git state), and the behavioral fix itself was never in question — only the
published artifact's self-reported identity was wrong.

This build was produced from `d61afb23e9a936658307ee2e49d8e627e096045c` with
a clean working tree confirmed before compiling, never after. Its own `quire
provenance --json` reports `cli.sourceRevision: "d61afb23e9a936658307ee2e49d8e627e096045c"`,
`cli.sourceState: "clean"`. The npm package version (`0.32.3`) does not match
the embedded `CARGO_PKG_VERSION` (`0.32.2`, from `d61afb2`'s `Cargo.toml`,
deliberately left unchanged so the verified binary and the published
artifact are the same bytes) — this is a registry-label bump only, not a
crate version bump. `0.32.1` and `0.32.2` are deprecated on npm.ix; do not
resolve `latest` or a range to either.

This build covers **linux-x64 only**. `@agent-ix/quire-cli@0.32.3`'s
`optionalDependencies` still declare `darwin-arm64`, `linux-arm64`, and
`win32-x64` at `0.32.3`, but no such versions exist on npm.ix for those three
platforms — the last version where all four platform packages exist is
`0.32.0`, so every release since `0.32.1` (including this one) carries three
dangling platform pins. `npm install` succeeds on those platforms (npm skips
a 404 on an optional dependency) and the launcher then exits 1 at every
invocation with "the prebuilt binary package ... is not installed." This
predates PLAT-850 and is **not** fixed here; see PLAT-885 for the gap and
fix options.

## [0.32.2] - 2026-09-20

**The npm.ix artifact published under this version was built dirty, from a
commit this repository's history no longer contains — see `## [0.32.3]`
above.** The source content described below is correct and is what actually
shipped in `d61afb2`; only the previously-published binary's own provenance
output was wrong. Deprecated on npm.ix in favor of `0.32.3`. Because both
`0.32.1` and `0.32.2` are deprecated, npm will not resolve `latest` or a
version range to either on any platform. On `linux-x64` that leaves a
working, verified `0.32.3` above `0.32.0`. On
`darwin-arm64`, `linux-arm64`, and `win32-x64` it does not — no platform
package exists above `0.32.0` for those three (PLAT-885), so deprecating
`0.32.1`/`0.32.2` leaves `0.32.0` as the newest install that actually runs
there, not merely the newest recommended one.

**First published build of everything below that had been sitting under
`## [Unreleased]`** — the npm distribution tooling, `quire clauses`, and the
`85dfe9d5` engine advance were all implemented and merged to `main` across
earlier PRs without a version cut. Moved here rather than left orphaned above
a released version, the same drift the Fixed entry below is about.

### Fixed

- **The 0.32.0 entry below claims an engine pin that release did not ship.** It
  records the pin advancing to `616a7e97` for explicit per-reference
  `status_column` selection (quire-rs#409/#410). The `v0.32.0` tag pins
  `a874fb64`, which predates that commit, so the published 0.32.0 binary
  rejects `status_column` as an unknown field. Downstream work stalled for a
  week against a capability the changelog said was available. The engine pin
  in this release (`acd1be6`, a descendant of `85dfe9d5`, #83) does carry it.
  The historical entry is left in place and corrected here rather than
  rewritten.

### Added

- **Rust-owned npm distribution tooling (FR-022..024, NFR-008, #61).** A
  non-published workspace tool now owns the four-target package catalog,
  binary-format checks, deterministic package generation, Cargo/npm version
  synchronization, and release assertions. Rust tests exercise a clean offline
  npm install plus missing, wrong-target, unsupported-host, chmod, spawn,
  stream, exit-status, and signal paths. The cross-platform npm package remains;
  its sole Node file is the owner-approved minimal host in ADR-0002.

- **`quire clauses` (FR-021, #72).** `clauses evaluate` resolves one exact
  authority/id/version clause set and returns its binding decision with the
  supplied context; `clauses diff` compares two exact versions and reports
  added, removed and changed clauses by stable id. Both are wholly local —
  no network socket is opened and no command is executed (IT-158). TSV output
  carries a stable five-column header. IT-154..IT-157.

### Changed

- `npm/build-packages.mjs`, `scripts/set_version.sh`, embedded Node/Perl
  mutators, and duplicated launcher target metadata are removed. The manually
  dispatched release workflow invokes `quire-dist`; it was not dispatched and
  no package was published by this change.

- **Engine pin advances to `85dfe9d5a937c52af6456f2e6aa3a6bc4c82db9f`**
  (quire-rs#422), which qualifies the engine on exact Rust 1.98.1 and contains
  quire-rs#381's `Registry::clause_sets()` / `clause_set()` API and rights-aware
  `ClauseSet` types. FR-020-CON-1 advances with it, so IT-145's six surfaces
  still agree. The `assurance_export.v1` capability and engine-owned assurance
  schema are unchanged.

- **Engine pin advances to `acd1be633a1a89cf5e21bc1abb9a91b7e2493838`**
  (PLAT-850), a descendant of `85dfe9d5` above that carries quire-rs's Rust
  AST port (PLAT-843, quire-rs#472, merged at `456f73f`), `0df4206`
  (quire-rs#407, bounded native unittest method recognition), `616a7e9`
  (quire-rs#409/#410, per-reference `status_column` selection), and PLAT-845
  (quire-rs#474, thread a function's own name into its body's container —
  changes 207 symbol ids across the measured corpus). quire-rs stays at
  semver **0.46.0**; only the commit moves. No CLI surface, exit code, or
  JSON schema changes.

## [0.32.1] - 2026-09-20

Superseded before merge, in-branch, once quire-rs main advanced to `acd1be6`
(quire-rs#474, PLAT-845) during PLAT-850's review. Pinned quire-rs
`456f73f557183fa38b55956c8698e97cc9fe7d79` (PLAT-843 only) and was briefly
published to the internal npm.ix registry for verification; the amend that
produced 0.32.2 rewrote this release's commit out of the branch's history, so
no commit in this repository corresponds to it. See `## [0.32.2]` above, which
carries the same change plus PLAT-845.

## [0.32.0] - 2026-09-06

### Added

- **Deterministic source-grounded assurance export (`quire assurance`, #74).**
  The new command exposes quire-rs's existing `assurance-v1` graph/export API
  without adding a second graph, schema, evidence envelope, execution path, or
  verdict. Repository/revision, exact module version, and the complete active
  schema-digest set are explicit and fail closed before stdout on drift.
  Compact output is the upstream byte sequence plus a newline; `--pretty`
  changes whitespace only. Diagnostics stay on stderr, empty success remains
  distinct from inability, and unreadable bounded inputs retain upstream's
  explicit `unknown` observation.

- **`--module` is repeatable, and the set it declares is closed
  (agent-ix/quire-rs#405, FR-017-AC-20/AC-21).** The flag took a single value.
  A repository whose `traceability:` model spans several modules could not name
  them all, so it fell back to discovery — and discovery re-admits the ambient
  install root.

  That fallback is the defect. `IX_FILAMENT_MODULES_PATH` **adds** roots to
  `~/.ix/filament/modules` rather than replacing them, so a module materialized
  at its pinned commit and also installed ambiently is loaded twice. Resolution
  is first-wins, so which copy answered a given document is not decided by the
  pin, and the ~90 `DuplicateModuleName` / `DuplicateArchetype` lines saying so
  precede every batch and read as noise. The run produces a verdict it cannot
  attribute to a contract revision.

  ```
  quire coverage --scope . --module ./spec-artifacts-iso --module ./spec-domain
  ```

  The roots are used **in the order given** and **replace** ambient discovery
  entirely: with any `--module` present, neither `IX_FILAMENT_MODULES_PATH` nor
  the default install root is consulted. `--help` states that order, because a
  caller cannot tell an adding flag from a replacing one by watching it succeed.

  `validate`, `properties` and `symbols` resolve module sets through the same
  helper and take the same flag shape — two resolution orders would let the
  commands disagree about which module is in scope for one invocation.

  Additive: a single `--module` behaves exactly as before, and omitting it still
  discovers.

### Changed

- **Engine pin advances to `616a7e97c0e8c84aedda71dc198e94e3de3d9da6`** for
  explicit per-reference `status_column` selection (quire-rs#409, merged as
  quire-rs#410), which also carries the canonical integration repair of four
  stale seeded validation-stack test pins. Global fallback on omission, the
  declared vocabulary, report-only defaults, strict unread-measurement gating,
  the assurance schema, and the QA7442 selector fixture are all unchanged.
  FR-020-CON-1 advances with it, so IT-145's six surfaces still agree.


- `coverage --strict` now rejects structured `status-column-matches-nothing`
  and `hollow-denominator` diagnostics, retaining JSON output and default
  report-only behavior (contract-core IR51-02).

- Pinned quire-rs **0.46.0** at assurance-export merge
  `e3352a0644abcfd5f0ebad348bc7aca235925ecc` (advanced again below, in the
  same release, to `a874fb6`) and added the compile-checked
  `assurance_export.v1` capability token. The assurance payload itself remains
  the closed upstream contract and therefore receives no added CLI provenance
  field. Version publication remains owned by the shared release/pin gate in
  `agent-ix/engineering-assurance#8`; this change records compatibility without
  publishing or dispatching hosted CI.

- **Engine pin advances to `a874fb641cb70da83c8c8b23f9fea0a44255b88a`** (still quire-rs 0.46.0, a descendant of
  the assurance-export merge above, so FR-020-CON-1 advances with it), which adds
  `Registry::load_module_set` — the closed constructor the flag above is built
  on — along with the semantic-extraction surface (quire-rs FR-072). A
  `semantic` validation reason now renders with a corrective remedy like every
  other typed reason rather than being unhandled.

## [0.31.0] - 2026-08-29

### Fixed

- **Cargo and private-dependency drift now fails at the point of cause.** Every
  canonical `cargo-deny` invocation asserts the committed lock, the drift
  audit covers all resolver commands instead of build alone, and CI requires
  `REGISTRY_TOKEN` by name before configuring private Quire access. The engine
  pin advances to the Quire revision whose own workflows apply the same
  all-surface policy.

### Added

- **Generic clause-set evaluation and diff.** `quire clauses evaluate` applies
  module-supplied context without collapsing missing or incomparable values to
  false; `quire clauses diff` compares two exact versions. Both provide human,
  JSON, and TSV output, and JSON carries the `clause_sets` capability. The CLI
  embeds no external publication content.

- **`--version` reports the engine, and every JSON payload carries provenance
  (#68, CR-104).** `quire --version` reported this crate's version alone. The
  engine is a git dependency pinned by tag in `Cargo.toml:20` and **no surface
  reported it at all**, so a current CLI could link a stale engine and still
  print a confident number.

  Measured: the installed CLI **0.29.0** pins engine **v0.42.0**, while
  `binding_census` — the only signal answering "did the trace binder read a
  single test?" — landed in **v0.43.0**. Four battle-testing passes reported
  ecosystem figures from a binary that could not emit it, and nothing in the
  output said so. Same shape as #52, where tags 0.24.0–0.28.0 all shipped
  binaries reporting 0.23.0.

  ```
  $ quire --version
  quire 0.30.2 (engine 0.45.0)
  ```

  ```json
  "engine": { "cli": "0.30.2", "engine": "0.45.0",
              "capabilities": ["binding_census", "metrics_envelope", "…"] }
  ```

  Carried by `coverage --json`, `properties --json` and `extract`. Upgrading a
  binary fixes one instance; putting provenance **on the payload** fixes the
  class, because it survives being saved to disk — and a saved payload is what
  a later reader actually reasons from.

  The engine version is read from `Cargo.lock` by `build.rs`, not from a
  constant: `quire-rs`'s own manifest says `0.33.0` while it ships `v0.45.0`, so
  a constant would report a number nobody runs. A `-<n>-g<sha>` describe suffix
  travels **verbatim** and is never rounded to the nearest tag.

  `capabilities` is a **token list, not version arithmetic**. A consumer asserts
  it needs `binding_census`, never that the engine is `>= 0.43.0` — a version
  comparison in a consumer is a second place the contract lives. Each token
  names an engine surface this binary calls, so a build linking an engine
  lacking one does not compile.

### Changed

- **FR-008-AC-5 narrowed (CR-104).** It banned "a CLI version string in JSON
  output", conflating two claims. A payload must still never carry a bare
  `version`/`schema_version`/`$schema` naming which contract revision it
  conforms to — that lets a payload assert its own conformance. Provenance under
  a named `engine` object is a different claim, and its absence was the defect.
  quire-rs FR-055-CON-2 is narrowed in the same terms, and its two published
  schemas define the optional `engine` object.

## [0.30.2] — 2026-08-22

**First release since 0.27.0 that actually publishes.** `Cargo.toml` sat at
0.29.0 while v0.28.0, v0.29.0, v0.30.0 and v0.30.1 were tagged, and the
release workflow is `workflow_dispatch`-only — so no tag ran it, and the one
dispatch that did run refused to publish a binary reporting a stale version.
Those four tags shipped nothing.

### Fixed

- **Engine bumped to `quire-rs` v0.44.1**, which corrects two checks v0.44.0
  shipped that were each measured against one corpus
  (`agent-ix/quire-rs#235`, `#229`).
  - `coverage` no longer reports `vacuous-under-guard` against TypeScript
    arrow functions. On `agent-ix/quoin` that was **549 suspicions from 551
    candidates**; it is now 0, and the genuine Rust positives are unchanged.
  - `coverage` no longer reports `hollow-denominator` for a count-shaped
    metric reading an honest zero. This repository's own
    `coverage.implements` reads 0 of 214 and was flagged as arithmetic over
    nothing.
  - Every metric in the `coverage --json` payload now carries a required
    `shape` (`ratio` | `count`), declared in `coverage-v1.schema.json`.

## [0.30.0] — 2026-08-22

Output-contract release. Part of the metric-integrity programme
(agent-ix/quoin#197).

### Changed

- **BREAKING (human surface): results go to stdout, diagnostics to stderr**
  (#59, #60, CR-012, FR-006-AC-5, FR-017-AC-1 amended). `quire coverage > out.txt`
  produced a **0-byte file** while 90,462 bytes went to stderr, and
  `Coverage: 1238/2390 rows backed (51%)` — a census — rendered in the same red
  as every finding.

  This corrects a contradiction rather than introducing a contract: FR-006 has
  required *primary result on stdout* since v0.1, and FR-017-AC-1 said the
  opposite. **`--json` and `--format tsv` are unaffected** — the census is
  emitted only in the human branch, so `| jq` is untouched and the #51 WONTFIX
  stands.

### Added

- **`properties --criteria`** (#59, FR-018-AC-10) renders one block per
  criterion — row id, `document:line`, shape, and the extraction spans. Those
  fields were `--json`-only, and `--json` on the pass-2 corpus is 597,636 bytes
  against an 869-byte census, so quoin's `spec-correctness` could not be driven
  from the compact surface at all. Defaults to the actionable set; `--all`
  includes `example` and `unclassified`.
- **The properties census carries the specific-shape split** (quire-rs CR-095),
  so `54%` no longer travels without the `8%` beside it.
- **Row ids in `validate`'s assert findings** (#58, engine CR-097). Was 15 of
  496 findings carrying an id, with one distinct line per document; now every
  row-scoped failure carries its own line and its declared `id_column` cell.
- **`suspicions` in the coverage payload** (engine FR-064): a property suite
  whose assertions may never run, and an oracle that copies the code it judges.

### Engine

- quire-rs **v0.44.0** (from v0.42.0): the metric provenance envelope, the
  binding census, the honest properties headline, the skeptic layer, the corpus
  benchmark and the cross-corpus overfit check.


## [0.29.0] — 2026-08-21

The first npm publish since 0.12.0. `release.yml` now asserts the built
binary's `--version` matches the version being released (#52) — the guard the
0.24.0–0.28.0 tags shipped without, every one of whose binaries reported
`0.23.0`.

### Added

- **`coverage` human findings are actionable lines (#51).** Every
  unbacked-row, status-lie, undeclared-status — and now no-symbol-row —
  census line leads with the row's own id and a clickable `document:line`
  locus (`TC-123 (spec/tests.md:9) has no backing symbol [traces-to]`),
  instead of the reference kind repeated identically per row. `no_symbol_rows`
  renders for the first time; what `source_exclude` subtracted is counted on
  the census, and `SymbolExtraction` diagnostics (refused glob list,
  unreadable source file) reach stderr instead of being dropped.
- **Agent-sized `coverage` output (#53).** A `coverage` severity pack —
  `--severity coverage:{unbacked-row|status-lie|untracked-symbol|undeclared-status}=<off|warning|error>`
  on the FR-048 machinery `validate` uses; `off` projects a kind out of every
  output surface (suppression announced with its count), `error` is a
  per-check gate. Totals and `--strict` always judge the full computation,
  never the projection. And `--format tsv`: one nine-column tab-separated
  record per line on stdout (~36% of the JSON size), the first rendered
  surface `no_symbol_rows`, `diagnostics`, `obligations` and `implements`
  have had. A typo'd coverage check in `--severity` is rejected, not silently
  ignored (#57).
- **`shared_trace_ids` and `vocabulary_coverage` pass through `--json`**
  (quire-rs v0.42.0 advisory lists), both absent when empty.

### Changed

- **quire-rs v0.40.0 → v0.42.0.** v0.41.0 brought `undeclared_statuses`
  reporting (CR-083) and `source_exclude` (CR-085), both wired to the command
  line in the same release; v0.42.0 adds 1-based `line` on the five finding
  record kinds, `excluded_source_files`, `shared_trace_ids` and
  `vocabulary_coverage`.
- **`coverage --json` honours the global `--pretty` (#53).** Compact
  single-line by default like every other JSON surface (FR-008-AC-1);
  `--pretty` restores the previous indented shape. Whitespace-only — the
  payload parses identically.

### Fixed

- npm launcher and platform packages had sat at 0.12.0 against a 0.23.0
  Cargo.toml; versions are staged in lockstep by `scripts/set_version.sh`
  and guarded in CI (#52).

## [0.24.0] – [0.28.0] — 2026-08-19 .. 2026-08-20

Tagged without CHANGELOG entries (and without `set_version.sh` — the defect
#52 closes; none of these reached npm). What each tag carried:

- **0.28.0** — quire-rs v0.41.0 capabilities reach the command line (#50):
  undeclared statuses on both surfaces, `source_exclude` wired to the walk.
- **0.27.0** — quire-rs v0.38.0 → v0.40.0 (#48).
- **0.26.2** — every published npm package declares AGPL-3.0, not MIT (#47).
- **0.26.1** — matrix trace/criterion bindings repaired (#44, #46).
- **0.26.0** — quire-rs v0.36.0 → v0.38.0 (#42).
- **0.25.1** — CI: bounded, retried musl toolchain install (#41).
- **0.25.0** — quire-rs v0.34.0 → v0.36.0 (#40).
- **0.24.0** — quire-rs v0.33.0 → v0.34.0 (#39).

## [0.23.0] — 2026-08-18

### Changed

- **quire-rs v0.30.0 → v0.33.0.** The engine had moved five releases ahead of
  this CLI, so **every capability added by ADR-0011 Phase 2 waves A–D was
  unreachable from any command line**:

  | Engine FR | What was unreachable |
  |---|---|
  | FR-057 | per-check corpus severity (`trace:`/`refs:`/`edges:`/`bundle:` keys) |
  | FR-058 | upward-trace completeness — orphan requirements and unimplemented needs |
  | FR-059 | declared-vocabulary coverage — which values no document claims |
  | FR-060 | `from_vocabulary` / `column_vocabularies` in body-extraction asserts |
  | FR-061 | combinatorial obligations from declared configuration dimensions |

  Nothing in this crate changed to expose them: `validate` already routes the
  corpus packs and `coverage` already emits the obligation contract, so the
  bump *is* the fix. That is also why it went unnoticed — the CLI kept working,
  and simply answered from an older engine.

## [0.22.0] — 2026-08-17

### Changed

- Engine bumped to **quire-rs v0.30.0** — the post-merge review follow-ups for
  the ADR-0011 P1 wave (agent-ix/quire-rs#150–#153, CR-063..CR-065). Reaching
  this CLI:
  - `coverage --json` gains two diagnostic reasons:
    `obligation-row-states-nothing` (a row whose statement cell is empty — the
    diagnostic FR-053-AC-8 always promised and never emitted) and
    `uncatalogued-verification-method` (a `Verification` cell naming neither a
    catalog method id nor a catalog class, which nothing reported before).
    `diagnostics[].reason` is a deliberately open vocabulary, so neither is a
    contract break for a consumer that pins the published schema.
  - `statement_hash` now normalizes to **NFC** before trimming, so an editor
    rewriting a decomposed accent no longer reads as a reworded requirement.
  - The `obligations` list is ordered by source **declaration** order rather
    than source name.

- **`properties --json` and `validate --summary` now pass each document's
  scope-relative path to the engine** (new **FR-018-AC-7**, IT-098). quire-rs
  FR-053-AC-14 makes an obligation source's `exclude:` globs bind the
  classification surface as well as the coverage rollup, and it can only do so
  if this crate hands over the path. Before, a criterion in an excluded fixture
  stated no obligation in `coverage --json` and stated one here — and this
  payload is what `spec-correctness` generates property tests from, so the
  asymmetry became a generated test carrying a trace tag for an id nothing
  mints. Stdin passes no path, having no location a glob could match.

### Fixed

- `make fmt-check` was red on `main`: `tests/output_contract.rs` landed
  unformatted in v0.21.0 (#37). The same class of miss as
  agent-ix/quire-rs#150, found by the same review.

## [0.21.0] — 2026-08-17

### Changed

- Engine bumped to **quire-rs v0.29.0** — the ADR-0011 engine surface
  (agent-ix/quire-rs#81 P1: FR-053 obligation record, FR-054 verification-method
  catalog, FR-055 published output contract, FR-056 requirement-quality lints).
  Reaching this CLI:

  - **`properties --json` records gain `obligation`** (quire-rs FR-053).
    `null` for a module declaring no `traceability.obligations:` source, so a
    corpus that has not adopted them sees the key with a null rather than a
    shape change. The nested object carries `source`, `statement_hash`,
    `method`, `criticality` and optional `parameters` — and deliberately **not**
    `id`, `statement` or `document`, because the record and its enclosing object
    already carry all three.
  - **`coverage --json` gains `obligations`**, absent when the model declares no
    sources — so the payload is byte-identical for every module that has not
    adopted them.
  - **`validate` gains the `quality:*` grammar** (quire-rs FR-056):
    `ambiguous-term`, `agentless-passive`, `mixed-modal`. All **advisory**, and
    each addressable by `--severity quality:<check>=off|warning|error` like any
    other check. **Report change**: measured across 239 repositories,
    20.2% of FR/NFR/StR documents gain at least one warning.

### Added

- **Output-contract conformance tests** (IT-095, IT-096) validating the emitted
  `properties --json` envelope against quire-rs's published
  `properties-v1.schema.json`. The engine publishes both schemas and gates the
  parts it emits; it never constructs this envelope, so without a test here the
  published schema would describe a shape nothing checked. The schema is read
  from the resolved quire-rs source rather than vendored — a copy is a second
  artifact that drifts.

## [0.20.0] — 2026-08-17

### Changed

- Engine bumped to **quire-rs v0.28.0** — archetype-only trace binding
  (quire-rs CR-062). Behavior reaching this CLI:
  - **A module declaring `document:` on a trace target or a document reference
    no longer loads.** The key is retired and the nested structs are
    `deny_unknown_fields`, so `quire validate` / `quire coverage` fail loudly
    against a stale module rather than silently minting nothing. Pair this CLI
    with `spec-artifacts-process` **v0.14.0** or later, which ships the matching
    collapse of nine declarations to three.
  - **`coverage --json` reaches nested matrices.** Path binding enumerated one
    target per filename convention and could not see
    `spec/<module>/matrix/tests.md`; archetype binding types the document
    instead. **Report change**: repositories authoring nested module matrices
    gain minted ids and backed rows — measured across 238 repositories, dead
    trace tags fall 1,401 → **1,207** occurrences, and `filament-ide-rs` alone
    goes 17/850 → **473/2,184** rows backed.
  - **A mistyped matrix now mints nothing**, where under path binding
    frontmatter was irrelevant. **Report change**: a repository whose Test
    Matrix declares the wrong `type:` sees its test-case ids disappear — the
    fix is to correct the frontmatter, and the six ecosystem cases were
    corrected before quire-rs cut the release.
  - The `unreadable-declared-document` and `absent-declared-document` machine
    reasons are **withdrawn** — v0.19.0 shipped them for the code path CR-062
    deletes. `archetype-matches-nothing` is the surviving reason. Anything
    keying on the two withdrawn tokens must migrate.

  Cut now because the ADR-0011 verification program (agent-ix/quire-rs#81)
  works against the installed CLI: an engine-before-module release ordering is
  unverifiable if the CLI the modules are validated with lags the engine.

## [0.19.0] — 2026-08-16

### Changed

- Engine bumped to **quire-rs v0.27.0** — the SR-007 blockers
  (quire-rs CR-059..CR-061). Behavior reaching this CLI:
  - `coverage --json` distinguishes an **absent** declared auxiliary
    `document:` from an **unreadable** one: `absent-declared-document` is a new
    machine reason, and `unreadable-declared-document` narrows to the
    always-wrong case (quire-rs FR-050-AC-19). A fleet module shipping an
    optional declaration across many repositories no longer reports a fault
    where there is none.
  - a model-level `traceability.exclude:` scopes the criteria walk as well as
    every declaration (quire-rs FR-050-AC-13/15). **Report change**: a
    repository declaring the new key with criteria under those paths sees
    smaller `totals.criteria` / `totals.property_shaped`.
  - trace tags on **benchmarks** and **fuzz targets** now bind — a
    `criterion_group!`-registered function or a `fuzz_target!` invocation is
    leaf evidence, where before it minted no binding (quire-rs FR-051-AC-17).
    **Report change**: coverage rises for repositories whose benches or fuzz
    targets carry tracking tags, and correspondingly fewer tags land in
    `untracked_symbols`.

  This last one is why the bump is cut now rather than batched: the corpus
  measurements on agent-ix/quire-rs#75 and #78 must run on an engine that binds
  leaf evidence, or their numbers are stale on arrival.

## [0.18.0] — 2026-08-16

### Changed

- Engine bumped to **quire-rs v0.26.0** — the SR-006 review follow-up program
  (quire-rs CR-050..CR-058). Behavior reaching this CLI:
  - a declared `document:` that cannot be read, a declared archetype no
    document has, and a model with no trace targets are now **reported** in
    `coverage --json` under a new `diagnostics` key instead of failing open
    (quire-rs FR-050-AC-19). The key is absent when empty, so a healthy
    repository's report is byte-identical to before.
  - the malformed-frontmatter warning carries its own machine reason,
    `malformed-frontmatter`, distinct from `no-frontmatter`
    (quire-rs FR-024-AC-12).
  - `## 3.2 Ubiquitous Language` and other ISO-numbered headings contribute
    glossary terms again (quire-rs FR-044-AC-8).
  - the code walk's document-root exclusion is compared by canonicalized
    identity, so a case-insensitive filesystem or a symlinked `spec/` no
    longer ingests every spec document a second time as source.

### Fixed

- **`--diagnostics json` emitted non-fatal bundle warnings with
  `"severity": "error"`.** Every `validate --okf` warning took the error path,
  which hardcodes error severity, so the machine surface contradicted the exit
  code — which was correctly 0. Warnings now carry `"severity": "warning"` and
  `"kind": "ValidationWarning"`.
- **A symlinked `spec/` produced a silent empty corpus.** `spec_root_of` gated
  on `is_dir()`, which follows symlinks, while the corpus walker does not — so
  the check passed and the run reported `total: 0` and exit 0. The derived root
  is now canonicalized, which also makes `coverage` and `validate --okf` resolve
  the same document root for the same repository; they previously differed,
  since only `validate` canonicalized.
- **The missing-document-root error was a formatted string.** It is now a typed
  `DocumentRootError` carrying a stable `MissingDocumentRoot` kind into
  `--diagnostics json`, so a consumer can branch on it instead of matching prose.
- `coverage` now applies the same path-safety guard to its derived document root
  that `validate` has always applied to its bundle root.

### Added

- **[FR-017](spec/functional/FR-017-coverage-subcommand.md)** and
  **[FR-018](spec/functional/FR-018-properties-subcommand.md)** — `coverage` and
  `properties` shipped in v0.13.0 with no owning requirement, no acceptance
  criteria and no matrix rows. Both are now specified from working code, with
  IT-086..IT-097 covering them. Writing them down corrected two documented
  claims: the human census renders on **stderr** (stdout carries only the
  `--json` payload), and the `properties` payload is a
  `{documents: [{document, archetype, criteria}]}` envelope.
- `fix`'s default-root behavior has coverage for the first time (IT-080), as
  does the code walk's exclusion of `spec/` (IT-087).


## [0.17.0] — 2026-08-15

### Changed

- Engine bumped to **quire-rs v0.25.0**: lazy document bodies, declaration-driven
  body selection, and the frontmatter-less warning inversion (quire-rs CR-046..049).
- A markdown file under the document root with **no frontmatter block** is no
  longer silently ignored: it emits one non-fatal warning naming its path
  (quire-rs FR-024-AC-10). Silence was justified only by tolerating a
  repository-root walk, which 0.16.0 removed — what remains inside `spec/` is
  almost certainly an authoring mistake.
- `validate --okf` now calls `quire_rs::validate_bundle` with the document root
  and the reference root stated separately (quire-rs FR-049-AC-9), so a module's
  `document:`/`exclude:` declarations keep resolving against the repository
  scope.

## [0.16.0] — 2026-08-15

### Changed

- **BREAKING (traversal).** `coverage`, `validate --okf` and `fix` derive **two
  roots from one `--scope`**: the corpus is walked from `<scope>/spec`, while
  the code walk and the module's path-bound declarations keep using `<scope>`
  (quire-rs CR-045, FR-050-AC-17). Engine bumped to **quire-rs v0.24.0**.
- A `--scope` with no `spec/` directory now **exits non-zero** with a diagnostic
  naming the missing document root, instead of silently walking the scope.
  `quire validate --okf --scope path/to/bundle` therefore fails unless
  `path/to/bundle/spec` exists — pass a self-contained bundle as the
  **positional** argument instead, which is honored as given.
- Repository-root files (`README.md`, `CHANGELOG.md`, `plan/*.md`) are no longer
  read as spec documents. **[RAN]** this removed 9,172 `required 'type' is
  missing` errors across 223 repositories — because those files are never
  visited, not because they were classified away.
- The minted-id set over a compliant repository (documents under `spec/`) is
  **byte-identical** to a pre-split run: `--scope` remains the relativization
  base for every emitted path.

## [0.15.0] — 2026-08-14

### Changed

- Engine bumped to **quire-rs v0.21.0**. A legacy trace comment carrying a
  comma-separated list now binds every id it names rather than only the first
  (quire-rs FR-051-AC-16). Paired with `spec-artifacts-process` v0.13.0, which
  widens the declared patterns so there is a list to split — **[RAN]** 205 ids
  across 17 repos start binding with no source edit. Closes agent-ix/quire-rs#68.

## [0.14.0] — 2026-08-14

### Changed

- Engine bumped to **quire-rs v0.20.0**, which brings the traceability model two
  declarations it could not express and stops the symbol adapters losing whole
  files:
  - `exclude:` path globs on trace targets and document references, and
    `archetype` + `document` declared together (FR-050-AC-15).
  - `vocabularies.no_source_symbol` — verification methods that mint no source
    symbol, so `coverage` explains an eval row rather than accusing it
    (FR-050-AC-16). `CoverageReport` gains `no_symbol_rows`, absent when the
    active module declares no such vocabulary, so existing output is unchanged.
  - Rust and TypeScript source scanning is string-aware in one lexer pass
    (FR-051-AC-14/15). 33 files in quire-rs alone had been rejected as
    `unbalanced braces` and yielding zero symbols, so every trace tag in them
    bound to nothing.

This release is what unblocks `spec-artifacts-process` declaring
`no_source_symbol`: a manifest key fails module load outright against an engine
that does not know it, so the CLI has to ship first.

> No changelog entry was written for 0.13.0; this entry does not attempt to
> reconstruct it.

## [0.12.0] — 2026-08-08

### Added
- **`quire properties`** — per-criterion property-shape classification
  (quire-rs FR-052). Emits `row_id`, `statement`, `line`, `shape`, `property`,
  `extractable`, `extraction`, the `{domain, precondition, oracle}` spans and
  the `signals` audit trail, as JSON under `--json` or a census otherwise.
  `quire coverage --json` emits only per-document counts, so the per-criterion
  records a property-test generator reads had no CLI surface before this.
  Never a finding: classification carries no severity and no check id and is
  not addressable by the FR-048 `grammar_severity` registry (FR-052-CON-1).
- **`quire validate --summary`** now also prints the property-extractable
  ratio and the candidate count. Computed by calling the engine directly, not
  by reading a warning message back — classification emits no message, and
  routing it through one would make it a finding.

### Changed
- Pinned to quire-rs **v0.18.0**.

### Fixed
- **`release.yml` could never publish.** The workflow is `workflow_dispatch`
  only by policy, but both publish steps were gated on
  `github.event_name == 'push'`, so a dispatch built four binaries and skipped
  the GitHub Release and the npm publish alike — which is why npm sat at 0.4.1
  against a 0.11.0 `Cargo.toml`. Publishing is now an explicit `publish` input,
  defaulting to false, and the release tag is derived from the resolved version
  rather than from `GITHUB_REF_NAME`.

## [0.2.4] — 2026-06-15

### Added
- `quire validate` now accepts one or more document paths/globs and a scoped
  validation mode: `quire validate --scope <dir> <glob> [glob...]`.
- Scoped validation resolves relative globs under `--scope`, loads repo/module
  search roots, and validates each document using frontmatter `artifact_type`.

### Changed
- `--module` remains available as the exact single-module compatibility path,
  while scoped validation is the ergonomic default for changed spec files.

## [0.2.3] — 2026-06-14

### Added
- Prebuilt binaries for four targets published on each tag: `x86_64`/`aarch64`
  Linux (musl, static), `aarch64` macOS, and `x86_64` Windows.
- npm distribution: `@agent-ix/quire-cli` (GitHub Packages) with per-platform
  optional dependencies carrying the prebuilt binary — no source build or access
  to the private `quire-rs` repo required to install.
- `scripts/set_version.sh` single-sources the release version across `Cargo.toml`,
  the npm packages, and this changelog.

### Changed
- Release profile now strips symbols and uses `panic = "abort"`, so a panic
  SIGABRTs to exit 134 as documented in FR-007.

## [0.2.1] — 2026-06-12

### Changed
- Bump `quire-rs` to v0.4.2 (CR-007: escaped pipes in table cells).

## [0.2.0] — 2026-06-11

### Added
- `quire lint` subcommand — evaluate a module's advisory lint rules against a
  document (FR-013).

### Changed
- Surface module eager-load failures instead of deferring them (FR-004 CR).

## [0.1.1] — 2026-06-06

### Changed
- Depend on `quire-rs` via a pinned git tag instead of a sibling path dependency.

## [0.1.0] — 2026-05-28

### Added
- First release. `quire` binary with `parse`, `extract`, `lookup`, `edit`,
  `validate`, and `schema` subcommands over `quire-rs`. (The render subcommand
  was removed upstream before this line stabilized — see `spec/spec.md` §2bis.)
- Path-safety guard, stdin/stdout/stderr contract, exit-code contract, and JSON
  output encoding (FR-005..008).
- Static-binary, zero-unsafe, no-network, and CLI-stability gates (NFR-002..006).

[Unreleased]: https://github.com/agent-ix/quire-cli/compare/v0.56.0...HEAD
[0.56.0]: https://github.com/agent-ix/quire-cli/compare/v0.55.0...v0.56.0
[0.53.0]: https://github.com/agent-ix/quire-cli/compare/v0.52.1...v0.53.0
[0.2.4]: https://github.com/agent-ix/quire-cli/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/agent-ix/quire-cli/compare/v0.2.1...v0.2.3
[0.2.1]: https://github.com/agent-ix/quire-cli/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/agent-ix/quire-cli/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/agent-ix/quire-cli/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/agent-ix/quire-cli/releases/tag/v0.1.0
