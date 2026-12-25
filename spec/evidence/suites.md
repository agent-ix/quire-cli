---
id: SUR-001
title: Real-tool integration checks
type: SuiteRegistry
---

## Suites

| ID | Name | Command | Tool | Evidence Kind |
|---|---|---|---|---|
| SUITE-004 | Real-converter export tests | `make test-export-real` | quire-cli real-tool-test lane | Integration |

`SUITE-004` runs the repository's ignored real-converter export tests. The
lane records each test's result, trace IDs, exact versions of the converter
and support tools, and the source commit used by the run. If a required tool
is unavailable, every test is recorded as
`outcome: error` with `config.execution_state: not-executed`; the target exits
nonzero and does not claim a passing live-tool run.

Each retained SUITE-004 run entry carries the `traceIds` parsed from the
authoritative `#[trace]` attributes on the tests in `tests/cli_export.rs`,
`tests/nfr010_mmdr_network.rs` and `tests/tc_fr035_pdf_diagram_width.rs`. The
suite does not duplicate those mappings in `spec/evidence/bindings.json`.

The lane uses `quoin` from `PATH` by default. Set the `QUOIN` Make variable to
select another Quoin executable when validating against a different installed
evidence-record schema.

Recording the run needs an installed module that declares a traceability model;
`quoin module ensure-defaults` installs one.
