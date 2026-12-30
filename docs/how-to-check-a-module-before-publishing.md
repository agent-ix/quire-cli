---
title: Check a module before publishing
type: how-to
description: Check whether a module contains restricted clause or crosswalk text before release.
---

Run `quire publish-check` before publishing a module to check the restrictions on the text of its clause sets and crosswalk sets.

## Before you start

Install Quire CLI 0.53.5 and make `quire` available on `PATH`. Run the example from the Quire CLI repository root.

## Steps

1. **Check the module.** The example module contains no restricted sets.

   ```sh
   quire publish-check \
     --module docs/examples/flow-mode/module \
     --format json
   ```

2. **Read the result.** An empty `restricted` array means the check found no restricted clause set and no restricted crosswalk set. A module with a restricted set exits 2 and names each one. In JSON, `kind` is `clause_set` or `crosswalk_set`.

   ```json
   {"restricted": []}
   ```

## Result

The command exits 0 when the module has no restricted clause set and no restricted crosswalk set. Human output says `no restricted clause sets`.

## Next steps

- [Report required relations](how-to-report-relations.md)
