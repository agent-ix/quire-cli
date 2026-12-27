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

2. **Install on a clean machine.** Use a fresh Linux x86_64 machine or container that has only what NFR-002-AC-2 names: the Rust toolchain (as `rustup` installs it), a C compiler with its linker and the libc headers, and CA certificates. On `debian:stable-slim` these are `ca-certificates`, `gcc` and `libc6-dev`. Install no other development tool or library.

   ```sh
   cargo install --git https://github.com/agent-ix/quire-cli --rev <commit> quire-cli
   quire --version
   ```

   If the install needs anything else, record `Fail` and name what was missing. An install on a machine that already had more than that is not this act: record nothing for it.

3. **Review the changelog.** Compare the changelog entry with every change of a subcommand, flag, exit code or JSON output since the previous release tag. Each needs an entry with its SemVer label.

   ```sh
   git diff <previous-tag>..<commit> -- src tests/snapshots Cargo.toml Cargo.lock CHANGELOG.md
   ```

4. **Record what was done.** Add one row for each act to [the inspection record](../spec/evidence/inspections.md): `FR-022-AC-6` for the report, `NFR-002-AC-2` for the install and `NFR-006-AC-1` for the changelog review. Add a row for the measure of an act too, `NFR-002-M-2` for the install and `NFR-006-M-1` for the review, so that the matrix links it. Name who did it and the candidate commit. Record a failed act as `Fail`. Add no row for an act that did not happen. Commit the report and the rows to `main`. They come after the candidate and are not part of the released commit.

5. **Tag the candidate and dispatch the release.** The workflow publishes only when the tag `v<version>` exists. Push the tag on the candidate commit, not on the commit that holds the records. Then dispatch the workflow on that tag, first as a dry run.

   ```sh
   git tag v<version> <commit>
   git push origin v<version>
   gh workflow run release.yml --ref v<version> -f version=<version> -f publish=false
   gh workflow run release.yml --ref v<version> -f version=<version> -f publish=true
   ```

   Run the second command after the dry run succeeds. Then attach the report to the GitHub release:

   ```sh
   gh release upload v<version> releases/<version>/release-report.md
   ```

6. **Propose the `ix quire` module.** The release carries a module package for each platform and `ix-index.json`, which lists them. In a checkout of `agent-plugins` next to this one, record the release on a new branch:

   ```sh
   gh release download v<version> --pattern ix-index.json --pattern 'quire-<version>-*-*.tar' --dir /tmp/quire-module
   cargo run --manifest-path tools/ix-module-release/Cargo.toml -- propose \
     --index /tmp/quire-module/ix-index.json \
     --source-list ../agent-plugins/catalog.json
   ```

   `propose` copies the packages to `packages/quire/<version>/` in `agent-plugins`; commit them with `catalog.json`. Keep the packages of earlier versions: `propose` does not remove them, and an index generated before this release still names them. The new index does not, and `agent-plugins` grows with each release. Run `ix module validate` and `ix module test` on the package of your platform. Then generate the index as the `agent-plugins` contributing guide says and open the pull request.

   If the step "Build the ix module packages" failed, the release has no module files. Fix the cause and propose the next release.

The workflow also runs the self-test of each Linux binary and attaches the tool evidence kit and its run record, so a failing self-test stops the release.

## Result

The released commit is the tagged candidate. `main` holds the release report and one inspection row for each act, each naming that commit.
