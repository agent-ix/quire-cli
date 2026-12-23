---
id: AN-004
title: "Real-tool target requires a contributor build wrapper"
type: Anomaly
status: identified
safety_impact: unassessed
---
# [AN-004] Real-tool target requires a contributor build wrapper

## Description

Up to 0.59.0, the documented contributor command `make test-export-real` exits 2 when its
`LOCKED_BUILD` executable cannot be resolved. The target defaults to
`locked-build.sh` and the runner also checks a contributor-specific fallback.
A checkout with the converter tools installed can therefore fail before any
export test runs when this build wrapper is absent.

The present runner starts Cargo directly and needs no build wrapper.

This is a contributor verification prerequisite gap. The record does not
claim that ordinary `quire export` requires this wrapper.

## Source

The command is documented in
[Export a document bundle](../../docs/how-to-export-a-document-bundle.md).
The runner is
[`quire-qualify real-tools`](../../tools/quire-qualify/src/real_tools.rs).
