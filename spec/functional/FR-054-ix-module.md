---
id: FR-054
title: "Ship quire as the ix quire module"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli/FR-138"
    type: "depends_on"
  - target: "ix://agent-ix/ix-cli/FR-116"
    type: "depends_on"
  - target: "ix://agent-ix/ix-cli-kit/FR-018"
    type: "depends_on"
  - target: "ix://agent-ix/ix-module/FR-001"
    type: "depends_on"
---

# FR-054: Ship quire as the ix quire module

## Description

When a release is built, the release tooling SHALL write one `ix` module package
per platform that `ix` supports, from the same binary as the npm and Cargo
release, so that `ix quire <arguments>` runs that binary.

## Behavior

- `module/ix-module.toml` SHALL claim the `quire` root with one passthrough
  route, so that `ix` passes every argument, stream and the exit code through.
  Two commands differ. `ix quire --help` shows the module's help, which is the rule of
  the host, and `ix quire update` names `ix update`.
- The platforms are `linux/x86_64`, `linux/aarch64`, `macos/x86_64` and
  `macos/aarch64`. The lowest host is `ix` 0.1.0, the first version of the Rust host.
- `tools/ix-module-release` SHALL write each package and its `ix-index.json` with
  the packager of ix-cli ([ix-cli FR-138](ix://agent-ix/ix-cli/FR-138)), so that one
  package format and one digest exist.
- Each package SHALL hold the manifest at the release version, `bin/quire`, and
  `ix-module-test.toml` with one case for the route, so that `ix module test` runs
  on the exact package that the catalog names.
- `package --beside <name>` SHALL add a program that the binary starts from its own
  directory, such as a helper launcher. It is read beside the binary of each
  platform and packaged beside the entrypoint, executable. A missing program or a
  value that is not a file name fails. Quire has none.
- `ix` reserves the `flow` root and lets only `agent-ix/flow` claim it.
- `package` SHALL accept the `flow` root from `agent-ix/flow` alone.
- `package` SHALL refuse any other root in the reserved list of the pinned ix-module
  contract. The host has more assignments, such as `quire` to `agent-ix/quire`, and
  checks them at installation. `package` does not check those.
- The index SHALL carry the requirements of `module/dependencies.json`. Quire runs
  no other module, so it has no requirement.
- When packaging the module fails, the release workflow SHALL publish the release of
  quire without the module files. The run shows the failed step.
- The `propose` command SHALL record the release in the source list of an
  `agent-plugins` checkout, as the `ix.published` member of the one item that names
  the module, and change nothing else in the list. The release owner opens the pull
  request from that checkout. The command takes the index of any module.
- The packages stay in the GitHub release, and `ix` gets each one there by its
  location ([ix-cli FR-116](ix://agent-ix/ix-cli/FR-116)). `propose` SHALL
  therefore record the name of the release asset as the location, with no
  directory, and the digest of the release. It copies no package.
- `propose` SHALL read each package beside the release index and write nothing when
  a package is missing, when its bytes differ from the release digest, or when its
  location is not one file name.
- A published version never changes. If the list already has the version with
  another digest for a platform, then `propose` SHALL fail and write nothing.
- The tool SHALL stay outside the quire-cli workspace, with its own lock, because
  the packager links an HTTP client that [NFR-004](../non-functional/NFR-004-no-network.md)
  keeps out of quire.
- An `ix` install and a standalone install SHALL each update only itself.
  `quire update` from an `ix` install names `ix update` and runs nothing.
- The release SHALL keep the `quire` name, the npm and Cargo packages, settings
  and release channel as they are.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-054-AC-1 | The checked-in manifest parses as a module manifest and claims `quire` with one passthrough route to `bin/quire` at the root. | Test |
| FR-054-AC-2 | `package` writes one package per platform and one index that lists each with the requirements of the module. A package holds the manifest at the release version, the binary and the test cases. | Test |
| FR-054-AC-3 | `quire update` of a copy in the `ix` content store names `ix update` and starts no package manager. | Test |
| FR-054-AC-4 | `propose` writes the version and release under the item of the module, replaces an earlier release, keeps every other member and its order, and refuses a module that the list does not name exactly once. | Test |
| FR-054-AC-5 | The release workflow runs `package` with the release version for exactly the platforms of the manifest, each with the released binary of its target, before the release files are checksummed. When it fails, the release goes on without any module file. | Test |
| FR-054-AC-6 | On the command test cases of Quire, `ix quire <arguments>` and `quire <arguments>` give the same output, streams and exit code, except for a help flag before any subcommand, which shows the module's help, and `update` (FR-054-AC-3). | Demonstration |
| FR-054-AC-7 | Each location that `propose` records is the file name of the package in the release, with the release digest, and no package is copied. A missing or changed package, a location with a directory, and another digest for a platform of a version that the list already has fail and write nothing. | Test |
| FR-054-AC-8 | With `--beside`, each package also holds the named program of its platform, executable, beside the entrypoint. A program missing beside a binary, the entrypoint's own name and a name with a directory are refused. | Test |
| FR-054-AC-9 | `package` accepts the `flow` root from `agent-ix/flow`. It refuses that root from another module, and another root of the ix-module reserved list from `agent-ix/flow`. | Test |

## Dependencies

- **Upstream**: `ix-cli` FR-138 (the package and index) and FR-116 (where `ix` gets a package), `ix-cli-kit` FR-018 (the `ix` install source), `ix-module` FR-001 (the manifest contract)
- **Downstream**: `agent-plugins`, whose source list the release is proposed to; `quoin` and the other Agent IX tools that release with the same tool
