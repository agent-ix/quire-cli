---
id: NFR-001
title: "End-to-end render latency budget p95 ≤ 50 ms"
type: NFR
quality_attribute: performance_efficiency
relationships:
  - target: "ix://agent-ix/quire-cli/spec/stakeholder/StR-002"
    type: "traces_to"
    cardinality: "1:1"
  - target: "ix://agent-ix/quire-rs/spec/non-functional/NFR-001"
    type: "depends_on"
    cardinality: "1:1"
---

> **RETIRED (render removal — 2026-06-04):** There is no render path to bench
> (mirrors quire-rs [NFR-001](ix://agent-ix/quire-rs/NFR-001) retirement). The per-artifact latency
> need is retained at the stakeholder level for the surviving subcommands
> (`validate`/`parse`/`extract`/`lookup`/`edit`); see the revised [StR-001](../stakeholder/StR-001-static-binary-hot-path.md). This
> render-latency NFR is kept for history only. Only its three acceptance-criterion
> rows are withdrawn (explicit `Withdrawn` tombstones below). The metric rows
> NFR-001-M-1..3 stay listed until the engine can retire metric rows: quire 0.53.5
> still computes them as untagged even with Method `Withdrawn`
> ([PLAT-2059](https://linear.app/agent-ix/issue/PLAT-2059)). IDs are never reused.
> Recorded in `spec.md` §2bis.

## Statement

End-to-end wall-time for `quire render <archetype> --module <path> --data <json>`
SHALL satisfy **p50 ≤ 20 ms, p95 ≤ 50 ms, p99 ≤ 100 ms**, measured cold-start, on
a modern dev workstation (≥ 8 cores, NVMe, ≥ 16 GB RAM, Linux x86_64), against the
`spec-artifacts-iso` `FR` archetype with a representative context object (~2 KB
JSON). This requirement is RETIRED with the render path (2026-06-04) and kept for
history only.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|--------|--------|-----------|--------|
| Render p50 latency (cold-start) | 20 ms | 20 ms | hyperfine benchmark |
| Render p95 latency (cold-start) | 50 ms | 50 ms | hyperfine benchmark |
| Render p99 latency (cold-start) | 100 ms | 100 ms | hyperfine benchmark |

## Verification

A `hyperfine --warmup 3` benchmark over `quire render FR --module $ISO --data
ctx.json` measured the percentile latencies against the thresholds above. The
benchmark is retired with the render path; verification is no longer performed.

## Rationale

Per the parent plan, the **process boundary** is the cost driver — not template render speed. `quire-rs` is fast in-process (sub-millisecond render); the budget exists to bound argv parsing, file I/O, Registry load, and process startup. The 50 ms p95 figure matches the parent plan's design target and the upstream `filament-core` generation-performance NFR.

## Acceptance Criteria

The Measurement and Evaluation table above is the acceptance-criteria equivalent.
The following compliance checks are RETIRED (render removal — 2026-06-04); ids are
retained and immutable, dropped from the required-coverage tally:

| ID | Criteria | Verification |
|----|----------|--------------|
| NFR-001-AC-1 | Withdrawn: the `quire render` command was removed, so no render-latency measurement or 50 ms render target remains (id not reused). | Withdrawn |
| NFR-001-AC-2 | Withdrawn: CI no longer runs or gates the removed render benchmark; there is no render path whose p95 regression can block a merge (id not reused). | Withdrawn |
| NFR-001-AC-3 | Withdrawn: the release-profile constraint was part of the retired render-latency requirement and is no longer an obligation of this CLI NFR (id not reused). | Withdrawn |
