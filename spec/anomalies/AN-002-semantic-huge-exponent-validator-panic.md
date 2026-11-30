---
id: AN-002
title: "Huge-exponent semantic extraction output can panic a validator"
type: Anomaly
status: identified
safety_impact: unassessed
---
# [AN-002] Huge-exponent semantic extraction output can panic a validator

## Description

The 2026-11-29 validation review identified a panic when a JSON Schema
validator consumes `quire extract --semantic` output containing a number with
a huge exponent. This is a known defect for Quire CLI 0.54.2 with quire-rs
0.64.1. A consumer cannot rely on a normal validation result for this input.

The module-schema number refusal added in quire-rs 0.64.1 does not establish
that this semantic-output path is fixed. This record makes no claim of a fix
or of an independent acceptance result.

## Source

The observed command surface is defined by [FR-003](../functional/FR-003-extract-subcommand.md).
The linked engine is [quire-rs v0.64.1](https://github.com/agent-ix/quire-rs/tree/v0.64.1).
