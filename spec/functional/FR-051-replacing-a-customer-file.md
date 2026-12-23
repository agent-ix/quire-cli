---
id: FR-051
title: "Replacing a file without losing it"
type: FR
relationships:
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-012"
    type: "references"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-cli/spec/functional/FR-015"
    type: "references"
    cardinality: "1:1"
---

## Description

A `quire` command that writes a file the caller owns SHALL leave that file
holding either its earlier content or the complete new content, whatever stops
the write. This covers `quire edit --out`, `quire fix --write` and
`quire selftest --run --out`.

## Behavior

1. The command SHALL write the complete new content to a temporary file in the
   directory of the target, sync it, and then rename it over the target. It
   SHALL NOT truncate or write the target in place, and a failure SHALL NOT
   make it fall back to doing so.
2. A target that exists keeps its permission mode. A target that does not exist
   is created with the mode any new file gets from the process.
3. A target that is a symbolic link stays a link, and the file it names receives
   the content.
4. A target the caller may not write is refused and left unchanged.
5. When the directory of the target does not allow a new file, the command
   fails, names the directory, and leaves the target unchanged.
6. After a failure the command leaves no temporary file behind. A process that
   is killed runs no cleanup and can leave the temporary file, named
   `.quire-*.tmp`; the target is still unchanged.
7. A target that exists and is not a regular file, such as a device or a pipe,
   holds no content to lose and is written directly.
8. When `quire fix --write` fails on one of several files, its error names the
   files written before the failure and the files not written, and it exits
   non-zero.

These rules hold on Linux, macOS and Windows.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-051-AC-1 | `quire edit <doc> --out <doc>` whose write fails part way leaves `<doc>` byte-identical, adds no file to its directory and exits non-zero | Test |
| FR-051-AC-2 | `quire fix <DIR> --write` whose write fails part way leaves the document byte-identical, adds no file to its directory and exits non-zero | Test |
| FR-051-AC-3 | A replaced file keeps its permission mode, and a new `--out` file gets the mode a new file gets from the process | Test |
| FR-051-AC-4 | An `--out` that is a symbolic link stays a link and the file it names holds the new content | Test |
| FR-051-AC-5 | A target without write permission is refused: it is unchanged and the exit code is non-zero | Test |
| FR-051-AC-6 | A writable target in a directory that allows no new file is left unchanged, and the command exits non-zero with a diagnostic that names the directory | Test |
| FR-051-AC-7 | `quire fix <DIR> --write` that fails on one of several files exits non-zero with a diagnostic naming the files written and the files not written | Test |
| FR-051-AC-8 | An `--out` naming a device receives the content and stays a device | Test |

## Dependencies

- **Upstream**: none.
- **Downstream**: [FR-012](./FR-012-edit-subcommand.md), [FR-015](./FR-015-fix-subcommand.md), [FR-047](./FR-047-quire-selftest.md).
