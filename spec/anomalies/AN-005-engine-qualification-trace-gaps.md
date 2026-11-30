---
id: AN-005
title: "Linked engine qualification checks lack matrix trace evidence"
type: Anomaly
status: identified
safety_impact: unassessed
---
# [AN-005] Linked engine qualification checks lack matrix trace evidence

## Description

The 2026-11-29 matrix review of quire-rs 0.64.1 found qualification rows that
do not bind to a tagged test or source symbol. This record is maintained by
the CLI to disclose gaps in its linked engine; it is not an engine-authored
assessment.

- NFR-011-AC-2, NFR-011-M-2 and NFR-011-M-3 have no tagged fuzz target. All
  twelve fuzz targets passed in the 0.64.1 release run; this does not supply
  the missing matrix tags.
- FR-023-AC-6, NFR-016-AC-3 and NFR-016-M-3 have no tagged test for the abi3
  import check. The 0.64.0 wheels run passed on CPython 3.12 and 3.13.
- NFR-018-M-1 and NFR-018-M-2 have no tagged test for sanitizer execution.
  The 0.64.0 sanitizer jobs passed.
- FR-013-CFG-1 has no source symbol binding the build-configuration obligation.

These facts describe missing trace evidence. They do not claim that a check
which passed failed, or that the older runs verify a later version.

## Source

The affected requirements and verification lanes are in
[quire-rs v0.64.1](https://github.com/agent-ix/quire-rs/tree/v0.64.1).
The run versions above are retained separately from matrix trace status.
