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
- Each archive SHALL hold that manifest, at the release version, and `bin/quire`.
- The platforms are `linux/x86_64`, `linux/aarch64` and `macos/aarch64`.
- The release SHALL carry the catalog entry of the release, with each archive's
  digest and the requirements in `module/dependencies.json`.
- An `ix` install and a standalone install SHALL each update only itself.
  `quire update` from an `ix` install names `ix update` and runs nothing.
- The `quire` name, the npm and Cargo packages, settings and release channel
  SHALL stay as they are.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-054-AC-1 | The checked-in manifest parses as a module manifest and claims `quire` with one passthrough route to `bin/quire` at the root. | Test |
| FR-054-AC-2 | The `module-archive` command writes an archive whose manifest carries the release version, and `module-entry` names the digest of each archive given. | Test |
| FR-054-AC-3 | `quire update` of a copy in the `ix` content store names `ix update` and starts no package manager. | Test |
