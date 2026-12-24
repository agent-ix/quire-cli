---
id: FR-005
title: "Path-safety guard on --module, positional doc paths, and edit write targets"
type: FR
object_type: middleware
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-003"
    type: "implements"
    cardinality: "1:1"
---

> **CR note (render removal — 2026-06-04):** `--data`/`--out` belonged to the
> removed `render` subcommand (mirrors quire-rs render retirement).
> The path-safety rule itself is unchanged and generic; it now applies to the
> surviving path arguments — positional `<DOC>` and `--module` (`validate`/`parse`/
> `extract`/`lookup`/`schema`) and `--out`/`--in-place` targets of `edit`. AC
> examples are rephrased onto `validate`; the `--data` AC is retired. The
> path-safety semantics (reject `..`, canonicalize, no symlink escape, stdin `-`
> exempt) are preserved verbatim.
>
> **CR note (PLAT-2562, 2026-12-23):** AC-4 named a `PathSafetyViolation` that no
> code raises and covered only a symbolic link. The refusal is a module load
> failure from the engine (quire-rs FR-013-AC-24 to AC-28), and it covers every
> form of schema reference that leaves the root.
> A `frontmatter_schema_ref` into another module of the load is the engine's
> exception (quire-rs FR-013-AC-32, AC-33). `schema` reads one module, and the
> path query checks each module by itself, so both refuse it.
> AC-9 covers the path query's own reader, which judged a path and then opened it
> by name.

## Description

Before any I/O, the CLI SHALL validate every user-supplied filesystem path
argument, so that a `--module` or `--out` argument cannot escape through `..`
or a symbolic link.

## Behavior

Before any I/O:

1. A positional document and `edit`'s `--content` accept `..` segments in every
   command that takes them: a document may lie anywhere the invoking user can
   read. A positional directory of documents that `validate` reads is a
   document argument too.
2. **Reject `..`** literal segments in `--module`, `--out` and the `--kit`
   path of `selftest`. The other path
   options that are not documents (`--scope`, a `--repo` root, the `fix`
   directory, a `check-lock` lock file, `--path-query`, `--lean-traces`) reject
   them too.
3. **Reject paths that, after `std::fs::canonicalize`, escape the parent of the
   user-supplied `--module` root.** `--module` is canonicalized once and the
   engine operates only on paths within it.
4. **Reject symlinks under `--module`** that resolve outside the canonicalized
   module root. The Registry loader SHALL refuse to follow such links.
5. Path traversal refusals exit 2; missing or wrongly typed paths exit 3. The
   diagnostic on stderr names the offending argument. No partial I/O is
   performed; no module load is attempted.

The check SHALL run **before** any file is opened.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-005-AC-1 | `quire validate doc.md --module ../escape` exits 2 with a diagnostic naming `--module` | Test |
| FR-005-AC-2 | Withdrawn: a `..` segment in a positional document is no longer refused; see FR-005-AC-7 (id not reused). | Withdrawn |
| FR-005-AC-3 | Withdrawn: `quire render` was removed; the `--out` rule is FR-005-AC-8 (id not reused). | Withdrawn |
| FR-005-AC-4 | A schema reference in a `--module` manifest that is absolute, holds `..`, or ends outside the module root through a symbolic link is refused when the module loads: `schema` and `validate` fail, name the reference on stderr and print nothing of the outside file. A link that ends inside the root is read. One exception: `validate` reads a `frontmatter_schema_ref` that names a file inside another module given to the same command | Test |
| FR-005-AC-5 | A positional `-` (stdin) is never subject to path-safety checks; it cannot escape the filesystem | Test |
| FR-005-AC-6 | `quire trace --repo ORG/REPO=DIR --module ../escape` rejects the explicit module path before probing or reading `DIR/spec`, including when `DIR/spec` is absent. | Test |
| FR-005-AC-7 | A positional document or `--content` holding `..` is read by `parse`, `lookup`, `edit`, `extract`, `validate`, `lint` and `properties` | Test |
| FR-005-AC-8 | `--module`, `--out` and `--kit` holding `..` exit 2 in every command that takes them, the diagnostic names that option, and nothing is written | Test |
| FR-005-AC-9 | A module file that is replaced by a link to a file outside the module root while a command reads it never gives that command the content of the file, in `relations --path-query` as in every other module load | Test |

## Dependencies

- **Upstream**: [StR-003](../stakeholder/StR-003-sandbox-inheritance.md) sandbox inheritance; FR-035 manifest contract.
- **Downstream**: [FR-004](./FR-004-validate-subcommand.md) validate, [FR-003](./FR-003-extract-subcommand.md) extract, [FR-009](./FR-009-schema-subcommand.md) schema, [FR-011](./FR-011-lookup-subcommand.md) lookup, [FR-012](./FR-012-edit-subcommand.md) edit (all apply path-safety).
