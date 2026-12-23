---
id: AN-003
title: "Real-converter checks have no CI lane"
type: Anomaly
status: identified
safety_impact: unassessed
---
# [AN-003] Real-converter checks have no CI lane

## Description

The real-converter checks remain ignored in the ordinary test suite. The
0.54.2 release verification ran 22 of these checks successfully, but no CI
workflow runs the explicit real-converter lane. A normal CI result therefore
does not establish that the converter-dependent export behavior was checked.

The affected matrix rows are FR-031-AC-1, FR-032-AC-7, FR-035-AC-3,
FR-036-AC-1, FR-037-AC-2, FR-037-AC-5, FR-039-AC-1, FR-039-AC-2,
FR-042-AC-1, FR-042-AC-7, FR-042-AC-10, FR-042-AC-14, FR-042-AC-15 and
NFR-011-AC-5. The 2026-11-29 matrix review reported these as
`tagged-by-ignored-test`; the separate release run does not change that
structural status.

## Source

The explicit lane is `make test-export-real`, implemented by
[`quire-qualify real-tools`](../../tools/quire-qualify/src/real_tools.rs).
The [CI workflow](../../.github/workflows/ci.yml) runs the ordinary suite.
