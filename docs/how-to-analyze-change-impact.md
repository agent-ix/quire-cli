---
type: how-to
description: Select tests affected by source changes and inspect dependency moves.
---

# Analyze change impact with Quire

Use `quire impact` to see which tests and related implementations may be affected by a local source change. The command reads Git snapshots and trace markers; it does not build or run the analyzed project.

## Languages it reads

Impact analysis reads Rust, TypeScript, JavaScript, Python, C#, Java, Go, C and C++, headers included. A changed function in one language selects the tests in the others that verify the same requirement id. Source in another language, shell for example, is listed as not analysed. Ada and SPARK (`.ads`, `.adb`) are among them: `coverage`, `trace` and `matrix` read their tags, but a changed Ada file is listed with the status `uncovered_language` and selects no tests. Caller following (`--caller-depth`) reads Rust and Go only, and dependency moves read Rust only.

A `.go` file with a syntax error anywhere is not read, and neither are Go 1.26 `new(value)` and Go 1.27 generic methods, which the grammar does not know: a changed one is listed as not analysed. A Go file that the `go` command ignores (under `vendor`, `testdata` or a name that starts with `_`) is not read either.

A `.java` file with a syntax error anywhere is not read: a changed one is listed as not analysed, and `selection_complete` is false. Valid Java 25 with a statement before `super(...)` is also not read: it is reported as a syntax error, and `coverage --strict` exits 1. A module `source_exclude` glob takes such a file out of `coverage`, `trace` and `matrix`, but `impact` does not apply the glob.

Minified JavaScript (`*.min.js`, or a line longer than 50,000 bytes) is not read. A module `source_exclude` glob takes such a file out of `coverage`, `trace` and `matrix`, but `impact` does not apply the glob: a changed minified file is still listed as not analysed.

Tags are read in the forms that the traceability module declares for each language. A changed file in a language without a declared form is listed as not checked by `--check-tags`.

## Before you start

Install Quire CLI and make sure the repository has the requested commits locally. The head snapshot must contain the specification files and traceability module used by the analysis.

Set the repository and revisions you want to compare:

```sh
REPO=/path/to/repository
BASE=$(git -C "$REPO" rev-parse HEAD^)
HEAD=$(git -C "$REPO" rev-parse HEAD)
```

## Steps

1. **Select tests for the source change.**

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" --format json
   ```

   The report includes changed symbols, selected test filters, related implementations, uncovered changes, and whether analysis was complete. Quire does not run the tests. Each selected test has a `filter` for the test runner that `filter_kind` names:

   | `filter_kind` | Use `filter` with |
   |---|---|
   | `rust_test_name` | `cargo test <filter>` |
   | `pytest_node_id` | `pytest <filter>` |
   | `title_pattern` | `-t <filter>` of vitest or jest, with the test's `path`; it can match more tests |
   | `google_test_name` | `--gtest_filter='<filter>'` of the GoogleTest program; for a parameterized or typed test it holds `*` and can match more tests |
   | `disabled_google_test_name` | the same, with `--gtest_also_run_disabled_tests` |
   | `cpputest_arguments` | the CppUTest program, as its arguments |
   | `dotnet_test_filter` | `dotnet test --filter <filter>`; it can match more tests |
   | `java_method` | `mvn test -Dtest='<filter>'` of Maven Surefire; with Gradle, `gradle test --tests '<filter>'` with `.` in place of `#` |
   | `go_test` | `go test <filter>`, run at the repository root; the filter is already quoted for a shell. Put your own flags after it: `go` requires `-C` to be first |
   | `inexpressible` | no `filter` is given. For a Unity test, and for a Java test of an abstract class or an interface, run the whole file. A Go test that no `go test` argument can run is of this kind too: `not_runnable` says why, and running its file as it is does not run it |

   A Go filter names the package and the test, with `-C` for a module below the root or in a repository with several modules, `-tags` for a build constraint, and `-bench` for a benchmark, for example `-C tools ./gauge -run '^TestRead$'`.

   A Java filter is `<package>.<class>#<method>`, with `$` before the name of a nested class, so keep the quotes. For `plant.PumpTest#starts`:

   ```sh
   mvn test -Dtest='plant.PumpTest#starts'
   gradle test --tests 'plant.PumpTest.starts'
   ```

   Each test has its `reasons`: it changed itself (`direct_test_change`), it verifies an id that changed code implements (`implemented_id`), it runs a fixture, suite or hook that changed (`shared_test_code`), or it was reached through callers (`caller_following`).

2. **Inspect requirement links when needed.**

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" \
     --format json --check-tags
   ```

   The report then includes missing, invalid, unavailable, and non-binding link findings. In JSON they are listed in `tag_check.entries`, each with its `kind` (`missing_link`, `invalid_id`, `unverifiable_id` or `non_binding_attribute`), path, the changed `symbol` and its `side` (`base` or `head`) from the engine (not on `missing_link`, which has one entry for each symbol), a `line` for `non_binding_attribute` only, and a `reason_chain`. A symbol present on both revisions gives one entry per side. The human report prints one block per finding under the same four names. To make any such finding fail the command, add `--fail-on-tag-findings`. That option requires `--check-tags`.

   `tag_check.coverage` names the languages of the changed files that were checked. `tag_check.not_checked` lists every changed source path that was not checked, with its `reason`: it was not analysed, only a part of it was read, or the module declares no tag form for its language. The human report prints a `Tag check: not checked` line for each, and says `Tag check: no findings` only when there is none. `--fail-on-tag-findings` also fails while a path is not checked.

3. **Compare a dependency move.** Pass the local upstream repository and the old and new revisions for each dependency move:

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" \
     --format json \
     --dependency-move /path/to/quire-rs "$OLD_ENGINE_REV" "$NEW_ENGINE_REV"
   ```

   Repeat `--dependency-move` to compare more than one dependency. Quire reports each move separately, including changed upstream files and items, local references, selected tests with their reason chains, and uncovered changes. If an upstream repository or revision cannot be read, the report marks that side unavailable instead of treating it as having no impact.

## Expected output

The default JSON report contains `changed_files`, `changed_symbols`, `selected_tests`, `related_implementations`, `findings`, and `selection_complete`. With `--dependency-move`, it also contains one `dependency_moves` entry for each requested comparison, including its revisions, upstream changes, local references, selected tests, and uncovered changes.

## Verify the report

Check `selection_complete` before relying on the selected tests. When it is false, a test could be missing, and the report says why:

- `not_analysed` lists files that were not read in full. An unchanged source file in a language that impact analysis does not read is listed when it names an id that the selection looks up.
- `unmapped_changes` lists changed lines that lead to no test and no requirement link. Such a line can be inside a symbol, for example a constant in a C++ namespace.
- An `unread_test_tag` finding is a test that names a looked-up id in a form that binds nothing. An `unread_language_tags` finding is a language with tests for which the module declares no `verifies` form. The human report prints them on `Unread test tag` and `Unread test tags` lines.
- A `shared_test_code_changed` finding is a changed suite, fixture or hook that tests outside the selection could use. The human report prints `Shared test code changed`. Run the whole suite.

`--fail-on-tag-findings` checks changed files only: an unchanged file in `not_analysed`, an unmapped change, an unread test tag and changed shared test code do not fail it.

Read `not_analysed` in any case. It lists each changed path the command did not analyse in full, with its `reason`: not a source file, a language that impact analysis does not cover, content or a name that is not UTF-8, a symbolic link, a submodule, failed extraction, or a file of which only a part was read. `changed_files` gives the `language` and `status` of each changed source file on each revision side, and the human report starts with the languages it analysed. Source is what the engine reads as a language, the endings FR-049 lists, and a script without an ending that starts with `#!`. Every other changed file, `Makefile` and `CMakeLists.txt` for example, is listed with `its ending is not that of a known source language` and does not fail the check. It also lists unchanged source files that are not UTF-8. The human report prints one `Not analysed` line for each. For dependency moves, inspect each entry in `dependency_moves`; an empty `selected_tests` list is meaningful only when the report is resolved and its upstream inputs are available. Each dependency-move row has a `filter`: the engine's runner filter, a name path inside its file. A test runner treats it as a substring and it carries no crate or target, so also read the row's `test_path` and select the package with `-p` or `--workspace`. The JSON `selected_tests` holds one row per chain from an upstream item to a test, so the same test appears in many rows; deduplicate on `filter` and `test_path`. The human report lists the test once with one `Reason:` line for each way the move reaches it. Upstream changes with no local reference are shown as unmatched. A test that is not listed is not shown to be unaffected.
