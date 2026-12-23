---
type: how-to
description: Select tests affected by source changes and inspect dependency moves.
---

# Analyze change impact with Quire

Use `quire impact` to see which tests and related implementations may be affected by a local source change. The command reads Git snapshots and trace markers; it does not build or run the analyzed project.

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

   The report includes changed symbols, selected test filters, related implementations, uncovered changes, and whether analysis was complete. The test filters are suggestions for your test runner; Quire does not execute them.

2. **Inspect requirement links when needed.**

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" \
     --format json --check-tags
   ```

   The report then includes missing, invalid, unavailable, and non-binding link findings. In JSON they are listed in `tag_check.entries`, each with its `kind` (`missing_link`, `invalid_id`, `unverifiable_id` or `non_binding_attribute`), path, the changed `symbol` and its `side` (`base` or `head`) from the engine (not on `missing_link`), a `line` for `non_binding_attribute` only, and a `reason_chain`. A symbol present on both revisions gives one entry per side. The human report prints one block per finding under the same four names. The check covers Rust sources only. To make any such finding fail the command, add `--fail-on-tag-findings`; it then also fails when a changed source file, submodule, or symbolic link that may lead to source was not analysed. That option requires `--check-tags`.

3. **Compare a dependency move.** Pass the local upstream repository and the old and new revisions for each dependency move:

   ```sh
   quire impact --repo "$REPO" --base "$BASE" --head "$HEAD" \
     --format json \
     --dependency-move /path/to/quire-rs "$OLD_ENGINE_REV" "$NEW_ENGINE_REV"
   ```

   Repeat `--dependency-move` to compare more than one dependency. Quire reports each move separately, including changed upstream files and items, local references, selected tests with their reason chains, and uncovered changes. If an upstream repository or revision cannot be read, the report marks that side unavailable instead of treating it as having no impact.

## Expected output

The default JSON report contains `changed_symbols`, `selected_tests`, `related_implementations`, `findings`, and `selection_complete`. With `--dependency-move`, it also contains one `dependency_moves` entry for each requested comparison, including its revisions, upstream changes, local references, selected tests, and uncovered changes.

## Verify the report

Check `selection_complete` before relying on the selected tests, and read `not_analysed`. It lists each changed path the command did not analyse, with its `reason`: not a source file, an unsupported language, content or a name that is not UTF-8, a symbolic link, a submodule, or failed extraction. Source is what the engine reads as a language, the endings FR-049 lists, and a script without an ending that starts with `#!`. Every other changed file, `Makefile` and `CMakeLists.txt` for example, is listed with `its ending is not that of a known source language` and does not fail the check. It also lists unchanged Rust files that are not UTF-8. The human report prints one `Not analysed` line for each. For dependency moves, inspect each entry in `dependency_moves`; an empty `selected_tests` list is meaningful only when the report is resolved and its upstream inputs are available. Use the emitted `filter` values with your project's test runner when you decide to run the suggested tests. Each dependency-move row has a `filter`: the engine's runner filter, a name path inside its file. A test runner treats it as a substring and it carries no crate or target, so also read the row's `test_path` and select the package with `-p` or `--workspace`. The JSON `selected_tests` holds one row per chain from an upstream item to a test, so the same test appears in many rows; deduplicate on `filter` and `test_path`. The human report lists the test once with one `Reason:` line for each way the move reaches it. Upstream changes with no local reference are shown as unmatched. A test that is not listed is not shown to be unaffected.
