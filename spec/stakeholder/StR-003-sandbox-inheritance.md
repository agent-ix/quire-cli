---
id: StR-003
title: "Sandbox guarantees inherited from quire-rs and FR-035"
type: StR
---

> **CR note (render removal — 2026-06-04):** Templates are removed (mirrors
> quire-rs render retirement), so the template-sandbox half of this
> need (`{% include %}`/`{% extends %}` / template FS reads) no longer applies. The
> surviving, load-bearing need is **process-boundary path safety** on `--module` and
> the document/data path arguments. The need and AC-3 are revised accordingly.

## Stakeholder Need

Agent-supplied paths and document/data flow into a process that loads schemas and module manifests from disk. Without explicit sandboxing, a malicious or malformed `--module` argument could escape the intended module root via symlinks or `..`.

The CLI MUST add **process-boundary path safety** on `--module` and on `edit` write targets, canonicalizing the module root and refusing to follow symlinks that resolve outside it.

This matches the FR-035 manifest contract.

## Rationale

Agent-supplied paths flow into a process that loads schemas and module manifests
from disk. Without explicit sandboxing, a malicious or malformed `--module`
argument could escape the intended module root via `..` or symlinks and
read arbitrary files. Canonicalizing the module root and refusing to follow links
out of it contains that blast radius at the process boundary.

## Validation Criteria


A document may lie anywhere the user can read, so a document argument may hold
`..`.

This need is considered satisfied when path-escape attempts via `..` on
`--module` or a write target are rejected with a structured path-safety
diagnostic and symlinks under `--module` are not followed past the canonicalized
root:

| ID | Criteria | Validation |
|----|----------|------------|
| StR-003-VC-1 | **StR-003-AC-1**: `quire validate doc.md --module ../escape` exits 2 with a structured "path safety violation" diagnostic on stderr. | Demonstration |
| StR-003-VC-2 | **StR-003-AC-2**: `quire edit doc.md --heading A --content c.md --out ../escape.md` exits 2 with the same class of diagnostic. | Demonstration |
| StR-003-VC-3 | StR-003-AC-3 (RETIRED): A template containing `{% include "/etc/passwd" %}` is rejected at archetype load time by the upstream `quire-rs` [FR-004](../functional/FR-004-validate-subcommand.md) strict environment (verified via IT). | Demonstration |
| StR-003-VC-4 | **StR-003-AC-4**: Symlinks under `--module` are not followed past the canonicalized root. | Demonstration |

## Priority

Must-Have
