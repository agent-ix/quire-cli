---
id: FR-004
title: "quire validate subcommand"
type: FR
object_type: cli_command
relationships:
  - target: "ix://agent-ix/quire-cli/spec/usecase/US-003"
    type: "implements"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-032"
    type: "consumes"
    cardinality: "1:1"
---

> **CR note (markdown-only — render removal, 2026-06-04):** `validate` is now
> **markdown-only**. The `--json` context/data mode (which dispatched to quire-rs
> `validate(&compiled_archetype, &data)` / [FR-002](./FR-002-parse-subcommand.md) over a context JSON object) is
> **removed** — no backward-compatibility layer, mirroring the quire-rs render
> retirement. The engine `validate` fn still exists in quire-rs to
> back `validate_document`, but it is no longer reachable from the CLI. The
> consumed-[FR-002](./FR-002-parse-subcommand.md) relationship is dropped from this FR's frontmatter for that reason.
> The CLI remains a thin wrapper ([StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md)) — no validation logic lives here.

> **CR note (closed module set, 2026-09-06, agent-ix/quire-rs#405):** `--module`
> becomes **repeatable**, resolving through the same closed-set helper
> [FR-017](./FR-017-coverage-subcommand.md)-AC-20 states: the roots are used in
> the order given and replace discovery rather than adding to it (the AC-32
> `depends_on` check reads installed modules and adds none). The existing
> criteria are unaffected — a single `--module` behaves exactly as before, and
> omitting it still discovers — so no AC changes here; the flag's shape is
> shared rather than restated, because two resolution orders would let
> `validate` and `coverage` disagree about which module is in scope for the
> same invocation.

> **CR note (`--repo` corpus input, PLAT-1520):** `validate --okf` accepts the
> repeatable `--repo <ORG/REPO>=<DIR>` corpus input, defined and verified in
> [FR-030](./FR-030-relations-subcommand.md) so that `validate` and `relations`
> cannot disagree about how a multi-repository corpus is built. No AC changes
> here.

> **CR note (`--module` is REQUIRED):** Markdown validation always needs a module
> registry to resolve the archetype and its `body_extraction` asserts, so `--module`
> is mandatory (not bracketed/optional) in the implementation.

> **CR note (eager module-load failure, 2026-06-11):** the tolerant engine load
> reports a missing/unloadable `manifest.yaml` as an `ArchetypeLoadFailure` while
> returning an EMPTY registry (quire-rs [FR-013-AC-13](ix://agent-ix/quire-rs/FR-013-AC-13)). The CLI previously ignored
> `Registry::failures()` and died later with a misleading
> `UnknownArchetype: 'FR' is not registered`. All module-loading subcommands
> (`validate`, `extract`, `schema`, `lint`) now share a loader helper that fails
> fast — exit 3 with the real reason, e.g.
> `module load failed: manifest.yaml not found in module root (<path>/manifest.yaml)`
> — whenever the load yields zero modules and at least one failure. Surfaced by the
> spec-objects format walkthrough (issue #5). Verified by
> `tests/cli_lint.rs::missing_manifest_reports_real_reason_not_unknown_archetype`.

> **CR note (`type` discriminator rename, 2026-06-16):** OKF adoption renamed the
> archetype discriminator frontmatter key from `artifact_type` to `type`. All
> prose and ACs below (notably the archetype-resolution paths and AC-4/AC-5) now
> read `type`; the implementation reads it via `quire_rs::concept_type(&parsed)`.
> The new `--okf` bundle posture is specified separately in
> [FR-014](./FR-014-validate-okf-bundle.md); the default per-file strict path here
> is unchanged. The base concept contract (`type` required + non-empty, optional
> `description`/`tags` typed) is now enforced upstream in quire-rs for every
> validated document — see [FR-014](./FR-014-validate-okf-bundle.md) §B.

> **CR note (composed type+object validation + `--strict`, 2026-06-16):** The
> per-file `validate` path now dispatches to quire-rs
> `validate_document_in_registry(&registry, archetype, doc_text)` (FR-032-AC-11..13),
> which composes the `type` archetype with the frontmatter `object:` archetype.
> The result carries both `errors` (exit-failing) and `warnings` (advisory). The
> CLI surfaces BOTH on stderr: warnings are clearly marked (`warning:` prefix in
> human format; a distinct `severity`/`kind` field in `--diagnostics-format json`)
> and distinct from errors. A new boolean `--strict` flag escalates warnings to
> exit-failing. Exit code: **1 if any error**; with `--strict`, **also 1 if any
> warning**; otherwise **0** (warnings alone, no `--strict` → exit 0, still
> printed). The CLI remains a thin wrapper ([StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md)) — all validation/composition
> logic lives in quire-rs.

> **CR note (scoped discovery roots + lazy-init, 2026-06-19):** Scoped
> validation now also searches the canonical install root
> `~/.ix/filament/modules` (the same default `quire-rs`
> `loader::paths::default_module_root()` reads, where `quoin` materializes the
> default module set) and the `IX_FILAMENT_MODULES_PATH` env var (preferred;
> `IX_SCHEMA_PATH` retained as the legacy alias). These additions are pure
> filesystem discovery — no network. Additionally, when scoped discovery finds
> **zero** modules, `validate` lazy-installs the default set by shelling out
> once to `quoin plugin ensure-defaults` and reloading the registry one time
> before failing; if `quoin` is absent or fails, it falls through to an
> actionable error. The lazy-install delegates all network I/O to the `quoin`
> child — quire links no network crate — and is the documented exception to
> [NFR-004](../non-functional/NFR-004-no-network.md). See
> [ADR-0001](../assets/adr/0001-validate-lazy-init-module-bootstrap.md).

## Description

The CLI SHALL expose a single-mode (markdown-only) `validate` subcommand that
structurally validates committed markdown artifacts against their archetype,
delegating all validation and composition to `quire-rs`. It is a fast CI /
authoring gate that writes nothing to stdout. The behavioral surface is
specified below.

## Behavior

The CLI SHALL expose a single-mode (markdown-only) `validate` subcommand:

```
quire validate <DOC.md|GLOB|->... [--scope <DIR>] [--module <PATH>]... [--archetype <NAME>] [--strict]
                                  [--summary] [--severity <GRAMMAR>:<CHECK>=<LEVEL>]...
```

When the positional argument is a document path, glob, or `-`:
1. Path-safety ([FR-005](./FR-005-path-safety.md)) on each document path, `--scope`, and optional `--module`; a document path may hold `..`. A positional `-` is path-safety-exempt (stdin); the document text is read to EOF.
2. Resolve the archetype: read frontmatter `type` (a string) unless `--archetype <NAME>` overrides it.
3. Dispatch to quire-rs `validate_document_in_registry(&registry, archetype, doc_text)` (FR-032-AC-11..13): composed structural validation over the `type` archetype AND the frontmatter `object:` archetype. The result carries `errors` (exit-failing) and `warnings` (advisory — today only the unknown-`object:` case).
4. Surface BOTH errors and warnings on stderr (line-numbered, structured). Warnings are clearly marked: a `warning:` prefix in the human format; a distinct `severity`/`kind` field under `--diagnostics-format json`. Errors keep their existing shape.
5. Exit code: **1** if any **error**; with `--strict`, **also 1** if any **warning**; otherwise **0** (warnings alone, no `--strict`, still printed). On a clean success: exit 0, no stdout.

Scoped validation resolves relative document globs under `--scope`. When
`--scope` is omitted and named document paths identify one Git repository,
that repository is the default scope for module and project-glossary discovery.
For documents outside Git, Quire uses their common named parent unless it is
an ancestor of the caller's current directory, which would broaden the search.
This includes a named parent on a separate filesystem branch from the caller.
The default scope walk respects ignore files; ignored nested worktrees stay
out of discovery. If no bounded scope can be inferred (for example, stdin or
paths spanning repository boundaries), the current directory remains the
default. Relative document paths still resolve from the current directory
unless `--scope` was explicit. An explicit
`--scope` always takes precedence. If the scope itself holds an entry named
`manifest.yaml`, whatever that entry is, it is loaded as one exact module
(AC-29); otherwise
Quire loads module search roots from the scope, `--scope/.ix/modules`, the
`IX_FILAMENT_MODULES_PATH` / `IX_SCHEMA_PATH` env vars, and the default install
root `~/.ix/filament/modules`. If that search yields **zero** modules, `validate`
lazy-installs the default module set by shelling out once to
`quoin module ensure-defaults` and reloading the registry a single time; Quoin
0.30.1 or newer is required for this command. An older installed Quoin is
identified by version and Quire reports the minimum version and upgrade action; only
this child performs network I/O (the [NFR-004](../non-functional/NFR-004-no-network.md)
exception, [ADR-0001](../assets/adr/0001-validate-lazy-init-module-bootstrap.md)).
When the set is still empty (e.g. `quoin` not installed), it exits 3 with an
actionable diagnostic. `--module` remains the exact-module path and never
triggers discovery or lazy-init; it is **repeatable**, and the roots it declares
are used in the order given and REPLACE discovery rather than adding to it
(upstream [FR-013](ix://agent-ix/quire-rs/FR-013) closed module set). The one
thing read outside an exact module set is the `depends_on` check (AC-32): it
reads installed modules to decide whether a dependency is met and loads none of
them, so `validate` knows the same types as `coverage` and `properties` for the
same `--module` set or module scope.

**Archetype-resolution failure paths** (all exit 3, structured diagnostic on
stderr, no stdout):
- No frontmatter block at all → error that the document has no frontmatter from which to resolve the archetype (and `--archetype` was not supplied).
- Frontmatter present but no string `type` key (absent, or non-string) and no `--archetype` → error directing the author to add `type` or pass `--archetype`.
- The resolved (or `--archetype`-overridden) name is unknown to the loaded module → quire-rs `UnknownArchetype`.

**Requirement-grammar reporting (`--summary`).** The CLI SHALL accept an
optional `--summary` flag that, after validation completes, emits one
`GrammarSummary` diagnostic reading
`<clean>/<scanned> docs grammar-clean (<pct>%); <n> grammar finding(s): <check>=<count> …`,
plus the property-extractable ratio (quire-rs FR-052). The histogram SHALL group
findings by the generic `[<grammar>:<check>]` prefix carried in the finding
message, so every grammar active in the loaded bundle appears — not only `ears`.
`--summary` is **advisory**: it SHALL NOT change the exit code, and the findings
it tallies are printed inline as warnings whether or not it is passed.

**Per-check severity override (`--severity`).** The CLI SHALL accept a
repeatable `--severity <grammar>:<check>=<level>` argument, `level` ∈ {`off`,
`warning`, `error`}, and SHALL merge the entries over the loaded module's
`grammar_severity` map before any document is validated. An entry SHALL take
precedence over a module-declared entry for the same `<grammar>:<check>` key;
the merge itself is quire-rs `grammar::merge_severity_overrides`
(upstream FR-048), not CLI logic ([StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md)
thin boundary). `off` SHALL suppress the check entirely — no warning, no error,
and no row in the `--summary` histogram. `error` SHALL promote the check so a
run that would otherwise exit 0 exits 3 on it, a per-check lever `--strict`
cannot express. The CLI SHALL reject a malformed entry before it reads any
document, so a mistyped override is a usage error rather than a run that
silently ignored the flag.

`validate` SHALL NOT render or write any artifact body. It is a fast CI / authoring gate.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-004-AC-1 | `quire validate valid-fr.md --module $ISO` exits 0 with no output (frontmatter valid, all required structure present) | Test |
| FR-004-AC-2 | `quire validate broken-fr.md --module $ISO` exits 3; stderr contains a line-numbered diagnostic naming the failing section/assert | Test |
| FR-004-AC-3 | `quire validate fr.md --module $ISO --archetype FR` overrides frontmatter-derived archetype resolution | Test |
| FR-004-AC-4 | A document with **no frontmatter** and no `--archetype` exits 3; stderr names the missing frontmatter / `type` and points at `--archetype` as the remedy. No stdout | Test |
| FR-004-AC-5 | A document whose frontmatter is present but has **no string `type`** (key absent, or a non-string value) and no `--archetype` exits 3; the diagnostic names `--archetype` (or `type`) as the way to resolve the archetype. No stdout | Test |
| FR-004-AC-6 | When the resolved or `--archetype`-overridden name is unknown to the loaded module, `validate` exits 3 with quire-rs `UnknownArchetype` on stderr; empty stdout | Test |
| FR-004-AC-7 | A `..` segment in `--module` exits 2 ([FR-005](./FR-005-path-safety.md)) with a diagnostic that names `--module`; a document argument may hold `..` | Test |
| FR-004-AC-8 | `quire validate - --module $ISO` reads the document from stdin and is **not** subject to path-safety on the document argument (stdin is path-safety-exempt, [FR-005-AC-5](./FR-005-path-safety.md)); the markdown is still validated structurally | Test |
| FR-004-AC-9 | All validation logic is delegated to quire-rs; an audit confirms the CLI crate contains no structural-validation logic of its own ([StR-004](../stakeholder/StR-004-thin-boundary-over-quire-rs.md) thin boundary) | Inspection |
| FR-004-AC-10 | A document that is otherwise conformant but declares a frontmatter `object:` the registry cannot resolve produces a quire-rs **warning**. Without `--strict`, `validate` exits **0** and prints the warning to stderr, clearly marked (`warning:` prefix in human format) and distinct from any error; stdout stays empty | Test |
| FR-004-AC-11 | With `--strict`, the same unknown-`object:` warning becomes exit-failing: `validate` exits **3**, the warning still appears on stderr; stdout stays empty. A document with NO warnings and no errors still exits 0 under `--strict` | Test |
| FR-004-AC-12 | Under `--diagnostics-format json`, a warning is emitted as a distinct JSON object carrying a `severity`/`kind` field marking it a warning (not an error), so machine consumers can tell warnings from errors. An error retains its error `kind` | Test |
| FR-004-AC-13 | Scoped validation discovers modules from the default install root `~/.ix/filament/modules` and from `IX_FILAMENT_MODULES_PATH` (in addition to `--scope`, `--scope/.ix/modules`, and the legacy `IX_SCHEMA_PATH`) with no env var required and no network: a document validates against a module provided only via the default-root/env discovery path, and the run opens no inet socket | Test |
| FR-004-AC-14 | When scoped discovery finds zero modules and `quoin` is not available on PATH, `validate` exits 3 with an actionable diagnostic naming `quoin module ensure-defaults` (and `IX_FILAMENT_MODULES_PATH`); empty stdout. When Quoin 0.30.1 or newer is available, the empty-discovery path shells out to `quoin module ensure-defaults` once and reloads before validating. An older version is named in an actionable minimum-version diagnostic and the install command is not run. This path uses the [NFR-004](../non-functional/NFR-004-no-network.md) network exception and [ADR-0001](../assets/adr/0001-validate-lazy-init-module-bootstrap.md) | Test (quoin-absent and version-gate paths) + Demonstration (lazy install) |
| FR-004-AC-15 | With `--summary`, a run over a bundle whose documents emit findings from two different grammars prints a histogram containing a row for **each** grammar (`[ears:*]` and `[ac:*]` both appear), and the exit code is identical to the same run without `--summary` | Test |
| FR-004-AC-16 | `--severity <grammar>:<check>=off` suppresses that check entirely: the warning disappears from stderr AND its row disappears from the `--summary` histogram, while every other check's row is unchanged | Test |
| FR-004-AC-17 | `--severity <grammar>:<check>=error` promotes that check: a run that exits 0 without the override exits 3 with the override, and the finding is reported as an error rather than a warning | Test |
| FR-004-AC-18 | A malformed `--severity` entry (no `<grammar>:<check>=<level>` shape, an unknown level, or an empty grammar/check segment) exits non-zero with a usage diagnostic **before any document is read**, never a silently ignored flag | Test |
| FR-004-AC-19 | A **relative document path** given with `--scope <DIR>` resolves under that scope and validates against the module the scope itself carries — the `--scope`-contains-`manifest.yaml` exact-module branch, not the search-root discovery branch, which is AC-13's — with no `--module` argument: a conformant document exits **0** with empty stdout and empty stderr | Test |
| FR-004-AC-20 | A **relative glob** given with `--scope <DIR>` expands under that scope, and a matching non-conformant document exits **3** with a line-numbered diagnostic on stderr naming the offending file; stdout stays empty | Test |
| FR-004-AC-23 | `--scope` decides where a relative path or glob resolves **regardless of `--module`**. Passing `--module` pins the module set and never moves document resolution to the process directory; a run with and without it selects the same documents, and a decoy file of the same relative name in the current directory is not read. | Test |
| FR-004-AC-24 | When `--scope` is omitted, named files in one Git repository use that repository as the module and project-glossary scope. For files outside Git, their common named parent is used unless it is an ancestor of the current directory; a disjoint parent still bounds discovery. The walk respects ignore files, including ignored nested worktrees. Relative document paths remain current-directory-relative; explicit `--scope` controls both path resolution and discovery. Stdin and paths spanning repository boundaries retain the current-directory scope. | Test |
| FR-004-AC-21 | Requirement-**grammar** findings are advisory, distinct from the `object:` warning of AC-10: a structurally valid document carrying grammar violations exits **0**, and each finding appears on stderr under its `[<grammar>:<check>]` label; stdout stays empty | Test |
| FR-004-AC-22 | `--strict` escalates grammar findings the same way it escalates the AC-11 `object:` warning — the same document that exits 0 without it exits **3** with it. This is the per-repo promotion lever: a converted repo flips its grammar to blocking in CI without a module change | Test |
| FR-004-AC-25 | If loading a module rejects an unknown key in its `semantic:` block, `validate` exits **3** before validating the document, with stderr identifying the semantic failure key and the module's `manifest.yaml` path; stdout is empty. This diagnostic takes precedence over an unknown document type. | Test |
| FR-004-AC-26 | When one of two explicit `--module` roots has a missing or unloadable manifest, `validate` reports its manifest path and load reason on stderr in either argument order, including in JSON diagnostics. The reason and path match the failure reported when that root is supplied alone. The mixed run still validates documents with the successfully loaded root and uses the resulting validation exit status. The failing root supplied alone exits **3**. | Test |
| FR-004-AC-27 | When a module with a `semantic` block marks a data-schema member `x-quire-property-field-reference` (quire-rs [FR-069](ix://agent-ix/quire-rs/FR-069)), `validate` exits **3** with `semantic.record-invalid` naming the member when its value names no `## Properties` row, and, for the value `"list"`, when the named row holds no list; a record whose marked members name suitable rows exits **0**. A mark with any other value refuses the archetype at load: `validate` exits non-zero and reports `semantic.invalid-value`. | Test |
| FR-004-AC-28 | A repeated frontmatter key fails `validate` and `validate --okf` with exit **3**, naming the file, the key and its lines. With `--strict`, a file or directory that the project glossary scan or the bundle walk cannot read is named and fails the run, with exit **2** for no read permission and **3** otherwise. | Test |
| FR-004-AC-29 | A scope that holds an entry named `manifest.yaml` is that one module, whatever the entry is or ends at. Where the entry is a directory, a pipe, or a link to a directory or to nothing, `validate`, and `coverage` and `properties`, which resolve the scope's module the same way, exit **3** with `module load failed` naming the scope's `manifest.yaml` on stderr and empty stdout; the scope is not passed over in favour of discovered modules | Test |
| FR-004-AC-30 | A module that discovery finds in a search root and whose `manifest.yaml` entry is a directory, a pipe, or a link to a directory or to nothing is not skipped: `validate`, `coverage` and `properties` without `--module` exit **3** naming that `manifest.yaml` on stderr with empty stdout, also when another module in the same root would satisfy the command | Test |
| FR-004-AC-31 | Frontmatter keys `1:` and `1.0:` in one mapping are one repeated key, reported as AC-28 says. A key whose text does not fit its tag, such as `!!int x:`, makes the frontmatter unreadable: `validate` exits **3** naming the file, and `coverage` names it as not read on stderr, exiting **0** without `--strict` and **1** with it. | Test |
| FR-004-AC-32 | `validate` refuses an unmet module `depends_on`, whether the module is named by `--module`, is the scope itself, or is discovered among the installed modules. Each name is judged by its first module only, in `--module` order and then search order: a later copy neither meets a range nor has its own `depends_on` checked. With `--module` or a module scope, installed modules (followed transitively) can meet a dependency but are not loaded, so they add no types. When a dependency is unmet, `validate` exits **3** with empty stdout, naming the requiring module, the missing dependency, the version range, the version in use when there is one, and the `--module <path>` remedy. The check follows the module load, so a module that does not load is reported with its path and reason. A `depends_on` that is not a list of `name` and `version_range` entries is refused the same way, naming the module. A module set whose dependencies are all met, or that declares none, validates as before. | Test |
| FR-004-AC-33 | (PLAT-3357) When `quire trace --scope DIR --id ID --json` discovers a Rust verification form with `syntax: rust_attribute` under `DIR/.ix/modules`, the claim from an attached native test attribute names that form in `claims.verifies`. The same attribute on a helper without `#[test]` yields no claim. | Test |

> PLAT-3357 uses the shared scope discovery for `trace`. The engine's
> binding rule is [FR-051-AC-116](ix://agent-ix/quire-rs/FR-051-AC-116).

## Dependencies

- **Upstream**: [US-003](../usecase/US-003-ci-validates-archetype-conformance.md) CI validates archetype conformance; quire-rs [FR-032](ix://agent-ix/quire-rs/FR-032) (`validate_document_in_registry`), [FR-047](ix://agent-ix/quire-rs/FR-047) (generic requirement-grammar summary), [FR-048](ix://agent-ix/quire-rs/FR-048) (per-check severity overrides), [FR-052](ix://agent-ix/quire-rs/FR-052) (property classification, the `--summary` extractable ratio), [FR-069](ix://agent-ix/quire-rs/FR-069) (semantic module contract, marked field references).
- **Downstream**: [FR-010](./FR-010-required-section-validation.md) structural-validation surfacing; [FR-014](./FR-014-validate-okf-bundle.md) `--okf` bundle posture.


> **CR-011 note (2026-08-22):** `agent-ix/quire-cli#63`. `--module` silently
> moved relative glob resolution off `--scope` and onto the **process
> directory**.
>
> `run` computed `let scoped = args.module.is_none()` and threaded it into
> `scoped_path`, so the two flags fought and the undocumented one won.
> Measured: `quire validate --scope <clean 2-document corpus> --module <m>
> "spec/*.md"`, run from a repository root, reported **7 failures belonging to
> that repository** — exit 3, well-formed line-numbered diagnostics, and
> nothing anywhere saying which tree had been read. The same command without
> `--module` was silent, correctly.
>
> This is the failure class the metric-integrity programme exists to end, in
> the tool that reports it: a result computed over the wrong population and
> published with nothing saying so. Any `properties` or `validate` measurement
> taken with both flags described the caller's cwd, which is also why
> `agent-ix/quoin#219` could not read a criterion — the runner kept scoring the
> wrong repository.
>
> **`--scope` now always wins**, matching `coverage`, and the `scoped`
> parameter is gone rather than defaulted — a flag two call sites can disagree
> about is one that will disagree again. `--scope` defaults to `.`, so the
> documented `--module`-without-`--scope` form in the READMEs is byte-for-byte
> unaffected; a sweep of `~/dev` found no executable caller passing `--scope`,
> `--module` and a relative glob together.
>
> The AC text and both `--scope` help strings previously *documented* the
> footgun ("resolved under --scope when --module is omitted"). Documenting a
> silent wrong answer does not make it a contract.

> **CR note (2026-11-26, PLAT-1939):** A named document outside Git whose
> common parent was on a separate filesystem branch from the caller fell back
> to the current directory, causing glossary discovery to walk a much larger
> workspace. For such documents, the common parent is now the scope unless it
> contains the caller's current directory. This preserves the current-directory
> fallback when no bounded scope can be inferred while avoiding a broad
> recursive walk for an external named file.

> **CR note (2026-10-02, PLAT-111):** Scoped roots use ix-cli-kit::config::SearchPath: scope first unconditionally, scope/.ix/modules if a directory, both module-path environment variables unioned in order with directory filtering, then the default root even before it exists. First-seen path deduplication remains lexical; engine classification policy stays downstream.

> **CR note (semantic module-load failures, 2026-11-26):** A tolerant registry
> load may retain a module name while rejecting that module's `semantic:`
> block and registering none of its archetypes. `validate` must surface that
> semantic load failure, including its unknown key and manifest path, before
> document validation; otherwise an unknown document type can hide the module
> defect. This CLI diagnostic ordering is specified by AC-25.
