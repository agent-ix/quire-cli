---
type: how-to
description: Select tests affected by source changes and inspect dependency moves.
---

# Analyze change impact with Quire

Use `quire impact` to see which tests and related implementations may be affected by a local source change. The command reads Git snapshots and trace markers; it does not build or run the analyzed project.

## Languages it reads

Impact analysis reads Rust, TypeScript, Python, C and C++, headers included. A changed function in one language selects the tests in the others that verify the same requirement id. Source in another language, plain JavaScript and shell for example, is listed as not analysed. Two parts read Rust only: caller following (`--caller-depth`) and dependency moves.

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
   | `google_test_name` | `--gtest_filter=<filter>` of the GoogleTest program |
   | `inexpressible` | no `filter` is given: run the whole file. Unity and CppUTest tests are of this kind |

2. **Inspect requirement links when needed.**

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" \
     --format json --check-tags
   ```

   The report then includes missing, invalid, unavailable, and non-binding link findings. In JSON they are listed in `tag_check.entries`, each with its `kind` (`missing_link`, `invalid_id`, `unverifiable_id` or `non_binding_attribute`), path, the changed `symbol` and its `side` (`base` or `head`) from the engine (not on `missing_link`), a `line` for `non_binding_attribute` only, and a `reason_chain`. A symbol present on both revisions gives one entry per side. The human report prints one block per finding under the same four names. To make any such finding fail the command, add `--fail-on-tag-findings`. That option requires `--check-tags`.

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

Check `selection_complete` before relying on the selected tests, and read `not_analysed`. It lists each changed path the command did not analyse in full, with its `reason`: not a source file, a language that impact analysis does not cover, content or a name that is not UTF-8, a symbolic link, a submodule, failed extraction, or a file of which only a part was read. `changed_files` gives the `language` and `status` of each changed source file on each revision side, and the human report starts with the languages it analysed. Source is what the engine reads as a language, the endings FR-049 lists, and a script without an ending that starts with `#!`. Every other changed file, `Makefile` and `CMakeLists.txt` for example, is listed with `its ending is not that of a known source language` and does not fail the check. It also lists unchanged source files that are not UTF-8. The human report prints one `Not analysed` line for each. For dependency moves, inspect each entry in `dependency_moves`; an empty `selected_tests` list is meaningful only when the report is resolved and its upstream inputs are available. Each dependency-move row has a `filter`: the engine's runner filter, a name path inside its file. A test runner treats it as a substring and it carries no crate or target, so also read the row's `test_path` and select the package with `-p` or `--workspace`. The JSON `selected_tests` holds one row per chain from an upstream item to a test, so the same test appears in many rows; deduplicate on `filter` and `test_path`. The human report lists the test once with one `Reason:` line for each way the move reaches it. Upstream changes with no local reference are shown as unmatched. A test that is not listed is not shown to be unaffected.
