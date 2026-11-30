---
id: AN-006
title: "Linked engine tag attestation failed"
type: Anomaly
status: identified
safety_impact: unassessed
---
# [AN-006] Linked engine tag attestation failed

## Description

The 2026-11-29 release review recorded failed quire-rs tag-attestation workflow
runs for v0.64.0 and v0.64.1. The CLI links quire-rs 0.64.1; a successful
engine test run does not establish that its separate tag attestation passed.
This CLI-maintained record discloses the known engine release-evidence gap.

This record does not assign a cause to the failures or claim that the release
was independently accepted. The engine's dispatch-only CI anomaly describes
a different gap and does not record these failed tag runs.

## Source

The affected engine tags are
[v0.64.0](https://github.com/agent-ix/quire-rs/tree/v0.64.0) and
[v0.64.1](https://github.com/agent-ix/quire-rs/tree/v0.64.1).
The separate workflow is
[tag attestation](https://github.com/agent-ix/quire-rs/actions/workflows/tag-attestation.yml).
