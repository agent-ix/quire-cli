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
| INSP-004 | NFR-002-AC-2 | Release owner and PLAT-2765 verification lane | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | On 2026-12-27 UTC, the verification lane repeated the install in a fresh `debian:stable-slim` x86_64 container with `ca-certificates`, `gcc`, `libc6-dev` and Rust 1.101.0 (minimal profile). Cargo fetched the source without a Git executable. The candidate installed and `quire --version` printed `quire 0.59.0 (engine 0.73.1)`. The [original release report](../../releases/0.59.0/release-report.md) records the failure under the earlier rustc-only requirement, before NFR-002-AC-2 named the additional prerequisites. |
| INSP-007 | NFR-002-M-2 | Release owner and PLAT-2765 verification lane | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | The clean install and version check in INSP-004 supply the result for this measure. |
| INSP-005 | NFR-006-AC-1 | Claude Sonnet 5.6 (release owner) and an independent reviewer subagent | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | Compared the 0.59.0 changelog entry with `git diff v0.58.0..c28f5227` of `src`, `tests/snapshots`, `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. The reviewer found missing entries and labels at ebf2f7c4; they were added before the candidate. This is also the measure NFR-006-M-1. |
| INSP-006 | NFR-006-M-1 | Claude Sonnet 5.6 (release owner) and an independent reviewer subagent | c28f5227a9b99a8945eb98154c8c44b76774e597 | Pass | The changelog review of INSP-005, recorded for the measure: no surface change since v0.58.0 was left without a labelled entry. |
| INSP-008 | NFR-002-AC-2 | Codex release lane | 2e9e14c7d60e07aad61c29157dc802f2462a1955 | Pass | A fresh x86-64 `rust:1.100.0-slim-trixie` container provided the Rust toolchain, CA certificates, GCC and libc headers. No Git executable was present. `cargo install --git` fetched the immutable candidate and `quire --version` returned `quire 0.60.0 (engine 0.73.1)`. ix-build `r44386` exited 0. |
| INSP-009 | NFR-002-M-2 | Codex release lane | 2e9e14c7d60e07aad61c29157dc802f2462a1955 | Pass | The fresh install and executable version check in INSP-008 supply the result for this measure. |
| INSP-010 | NFR-006-AC-1 | Codex release lane | 2e9e14c7d60e07aad61c29157dc802f2462a1955 | Pass | Compared the candidate with v0.59.0 in `src`, `tests/snapshots`, `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`, and checked the existing v0.59.0 inspection against the v0.58.0 publication boundary. The v0.60.0 release notes add the missing semantic extraction entry and supply the missing SemVer labels for changed exit codes and output. |
| INSP-011 | NFR-006-M-1 | Codex release lane | 2e9e14c7d60e07aad61c29157dc802f2462a1955 | Pass | INSP-010 supplies the changelog review for this measure. The release notes record the changes from the unpublished v0.59.0 candidate and the corrections since it was tagged. |
