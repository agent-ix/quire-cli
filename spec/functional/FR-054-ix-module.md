---
id: FR-054
title: "Ship quire as the ix quire module"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/FR-023"
    type: "depends_on"
  - target: "ix://agent-ix/ix-cli-kit/FR-018"
    type: "depends_on"
  - target: "ix://agent-ix/ix-module/FR-001"
    type: "depends_on"
---

# FR-054: Ship quire as the ix quire module

## Description

When a release is built, the release tooling SHALL write one `ix` module archive
per platform that `ix` supports, from the same binary as the npm and Cargo
release, so that `ix quire <arguments>` runs that binary.

## Behavior

- `module/ix-module.toml` SHALL claim the `quire` root with one passthrough
  route, so that `ix` passes every argument, stream and the exit code through.
- Each archive SHALL hold that manifest, at the release version, `bin/quire`, and
  `ix-module-test.toml` with one case for the route, so that `ix module test` runs
  on the exact archive that the catalog names.
- The platforms are `linux/x86_64`, `linux/aarch64` and `macos/aarch64`.
- The release SHALL carry the catalog entry of the release, with each archive's
  digest and the requirements in `module/dependencies.json`. Quire runs no other
  module, so it has no requirement. The lowest host is `ix` 0.1.0, the first
  version of the Rust host.
- The `module-proposal` command SHALL record a catalog entry in the source list
  of an `agent-plugins` checkout, as the `ix.published` member of the one item
  that names the module, and change nothing else. The release owner opens the
  pull request from that checkout. The command takes the entry of any module.
- An `ix` install and a standalone install SHALL each update only itself.
  `quire update` from an `ix` install names `ix update` and runs nothing.
- The release SHALL keep the `quire` name, the npm and Cargo packages, settings
  and release channel as they are.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-054-AC-1 | The checked-in manifest parses as a module manifest and claims `quire` with one passthrough route to `bin/quire` at the root. | Test |
| FR-054-AC-2 | The `module-archive` command writes an archive whose manifest carries the release version, and `module-entry` names the digest of each archive given. The archive holds the test cases. | Test |
| FR-054-AC-3 | `quire update` of a copy in the `ix` content store names `ix update` and starts no package manager. | Test |
| FR-054-AC-4 | `module-proposal` writes the version and release of an entry under the item of its module, replaces an earlier release, keeps every other member and its order, and refuses an entry whose module the list does not name exactly once. | Test |

## Dependencies

- **Upstream**: `ix-cli-kit` FR-023 (the archive and entry writer) and FR-018 (the `ix` install source), `ix-module` FR-001 (the manifest contract)
- **Downstream**: `agent-plugins`, whose source list the entry is proposed to
