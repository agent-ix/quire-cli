---
id: SR-967175026302197768900474181941935084900
title: "Code review — quire-cli PLAT-2182 validate --okf --vault"
type: SpecReview
analysis: code-review
scope: "agent-ix/quire-cli branch plat-2182-okf-vault-mode vs origin/main 07976ed; src/commands/corpus_input.rs, src/commands/validate.rs, src/commands/export.rs, src/commands/export/bundle.rs, tests/cli_okf.rs, spec/functional/FR-014-validate-okf-bundle.md, README.md, CHANGELOG.md; other Corpus::from_repos callers (relations, matrix, extract semantic, trace) read"
review_set: subset
---

## Summary

Reviewed the PLAT-2182 change with the code-review Rust lane (rust-review, rust-style).
`validate --okf --vault` reads a directory of notes in place: the directory is the
document root, notes with frontmatter `type` or `id` are documents wherever they sit,
and prose notes are skipped. Two findings in the first round, both fixed on the branch
before the PR opened.

## Verdict

**PASS** after the fix round: no finding is open. Gates at the reviewed head:
`make fmt-check` and `make lint` (clippy `-D warnings`) exit 0;
`cargo test --test cli_okf` gives 18 passed, including the three new tests. The full
`cargo test --no-fail-fast` run fails only in `cli_export` (112, need
`engineering-assurance` on PATH), `nfr010_mmdr_network` and
`tc_fr035_pdf_diagram_width` (need `engineering-assurance` and `typst`), and one
`cli_check_lock` permission test that cannot hold as root; none of these touch the
changed code. `cargo deny` was not run (not installed); `Cargo.lock` is unchanged. The
CI workflow is unchanged.

Duplication: the rule for which files are documents in a vault lives once, in
`vault_notes`; the choice of document root lives once, in `Layout::document_root`; and
the flag-to-layout choice lives once, in `layout_of`, used by both the positional and
the `--repo` path. The Spec layout keeps the existing `spec_root_of` and `load_repo`, so
`Spec::from_repo(Layout::Spec.load(root))` is the former `Spec::from_path(root)`.

Alignment: counterparts are the engine walk (`load_repo`, which already loads any
frontmatter file and reports frontmatter-less files as `DocumentWithoutFrontmatter`),
the base concept contract in `validate_bundle` (unchanged; it still refuses a present
but empty or non-string `type`), the bundle package declaration from the `origin`
remote (FR-014-AC-10, unchanged), and the other `Corpus::from_repos` callers, which keep
the spec layout because they take no `--vault`. FR-014's CR note made "no flag for the
document root" a deliberate choice; §D records `--vault` as an explicit opt-in exception
and why skipping untyped notes removes the reason for that rule.

## Findings

| ID | Severity | Summary | Refs |
| --- | --- | --- | --- |
| FND-001 | medium | A note with an `id` but no `type` would be skipped as prose, so a typed note that lost its `type` would drop out of the bundle with no finding, and only the references to it would show the loss. | src/commands/corpus_input.rs |
| FND-002 | low | The `--repo` help text still stated the roots as `(<DIR>/spec, <DIR>)` with no mention of `--vault`, so the help contradicted the new behaviour. | src/commands/validate.rs |

## Dispositions

| FND | Outcome | Reason |
| --- | --- | --- |
| FND-001 | fixed | A note is a document when its frontmatter has `type` or `id`; an id-only note is refused by the base contract (FR-014 §D, asserted in FR-014-AC-18). |
| FND-002 | fixed | The help now gives `(<DIR>, <DIR>)` under `--vault`. |
