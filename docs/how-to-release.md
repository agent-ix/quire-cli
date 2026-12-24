---
title: Release quire-cli
type: how-to
description: Prepare the release report, the clean-machine install record and the changelog review, then dispatch the release.
---

A release owner prepares three records at the release candidate commit, then dispatches the release workflow.

## Before you start

Set the version in `Cargo.toml`, run `cargo update --workspace`, move the `[Unreleased]` changelog entries under the version and commit. That commit is the release candidate. Keep its worktree clean.

## Steps

1. **Write the release report.** List the known defects in a file outside the worktree, or write that none is known.

   ```sh
   make release-report KNOWN_DEFECTS=/path/to/known-defects.md
   ```

   The command runs `make test` and writes `releases/<version>/release-report.md` with the commit, the test results, the requirement coverage, the uncovered requirements, the known defects and the `quire` and `quoin` versions. `QUIRE` and `QUOIN` select other executables. A failing test run writes a failed report and exits nonzero.

2. **Install on a clean machine.** Use a Linux x86_64 machine or container that has a Rust toolchain and no checkout, build output or Cargo cache of this project.

   ```sh
   cargo install --git https://github.com/agent-ix/quire-cli --rev <commit> quire-cli
   quire --version
   ```

3. **Review the changelog.** Compare the changelog entry with every change of a subcommand, flag, exit code or JSON output since the previous release tag. Each needs an entry with its SemVer label.

   ```sh
   git diff <previous-tag>..<commit> -- src tests/snapshots CHANGELOG.md
   ```

4. **Record what was done.** Add one row for each act to [the inspection record](../spec/evidence/inspections.md): `FR-022-AC-6` for the report, `NFR-002-AC-2` and `NFR-002-M-2` for the install, `NFR-006-M-1` for the changelog review. Name who did it and the commit. Record a failed act as `Fail`. Add no row for an act that did not happen. Commit the report and the rows.

5. **Dispatch the release.** Run `.github/workflows/release.yml` with `publish` false, then with `publish` true. Attach the report to the GitHub release.

## Result

The repository holds the release report and one inspection row for each act, at the commit that was released.
