---
id: INS-001
title: "Inspection, analysis and demonstration record"
type: Inspections
---

## Inspections

| ID | Obligation | Who | Commit | Verdict | Note |
|----|------------|-----|--------|---------|------|
| INSP-001 | FR-027-AC-8 | IR-736 reviewer | 2005e457edf9485a0b84f4f30e929a5297f61caa | Pass | Recorded in `reviews/ir-736-check-lock-code-review.md`: the three original consumer AWK checkers returned 0 on the retained split input and the command returned 2. The reviewer read the retained receipts and did not run the demonstration. The commit is the pull request candidate, which was squash-merged and is not on main. |
| INSP-002 | NFR-010-AC-2 | Claude Sonnet 5.6 (coder, PLAT-2764) | 154819d88061c5e55f280bdea989895059b17fc1 | Pass | Listed the tracked files at the commit and the five published `@agent-ix/quire-cli` 0.58.0 packages: no pandoc, typst or mmdr binary, template file, font, Mermaid theme file or reference document. This is also the measure NFR-010-M-3; an inspection row cannot name a metric row. |
| INSP-003 | FR-022-AC-6 | Claude Sonnet 5.6 (release owner) | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | `make release-report` ran on macOS aarch64 with `QUIRE` set to the candidate build. `make test` passed and `releases/0.59.0/release-report.md` was written. |
| INSP-004 | NFR-002-AC-2 | Claude Sonnet 5.6 (release owner) | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | Fresh `debian:stable-slim` x86_64 container with only `ca-certificates`, `gcc` and `libc6-dev` added and rustc 1.101.0 installed by `rustup-init --profile minimal`; no git. `cargo install --git ... --rev <commit>` built and installed `quire 0.59.0 (engine 0.73.1)`, and `quire --version` ran. |
| INSP-007 | NFR-002-M-2 | Claude Sonnet 5.6 (release owner) | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | The clean install of INSP-004, recorded for the measure. |
| INSP-005 | NFR-006-AC-1 | Claude Sonnet 5.6 (release owner) and an independent reviewer subagent | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | Compared the 0.59.0 changelog entry with `git diff v0.58.0..c28f5227` of `src`, `tests/snapshots`, `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. The reviewer found missing entries and labels at ebf2f7c4; they were added before the candidate. This is also the measure NFR-006-M-1. |
| INSP-006 | NFR-006-M-1 | Claude Sonnet 5.6 (release owner) and an independent reviewer subagent | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | The changelog review of INSP-005, recorded for the measure: no surface change since v0.58.0 was left without a labelled entry. |
