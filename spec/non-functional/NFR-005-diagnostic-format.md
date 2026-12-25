---
id: NFR-005
title: "Diagnostic format on stderr"
type: NFR
quality_attribute: usability
relationships:
  - target: "ix://agent-ix/quire-rs/spec/functional/FR-017"
    type: "depends_on"
    cardinality: "1:1"
---

## Statement

Every line the CLI writes to stderr SHALL be one of three shapes:

1. A diagnostic record: `kind`, `message` and `severity` (`error` or
   `warning`), with the optional fields `reason`, `path`, `line`, `subject`,
   `change_target` and `remedy`. Human output is the message, with `warning: `
   before a warning; `--diagnostics-format=json` writes one JSON object per
   record. A `quire-rs::Diagnostic` that the CLI reports is a record too.
2. The `PathQueryError` of `relations --path-query` under
   `--diagnostics-format=json`: the engine's `Diagnostic` JSON with `kind`,
   `code`, `subject` and `candidates`. Its human output is a record.
3. The argument parser's text for an argument error, in either format.

`kind` is a non-empty name of the class of finding, which a consumer matches
on: the engine diagnostic's kind, the code of a module or semantic finding, or a
name the CLI gives its own findings and failures.

The installer that `quire update` runs (npm or cargo) writes its own output on
the stderr it inherits. That output is not the CLI's and has none of these
shapes.

## Rationale

A consumer of JSON diagnostics branches on `kind` without parsing prose, and
finds one object per line.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|--------|--------|-----------|--------|
| stderr writes in `src/` other than a diagnostic record, the path-query diagnostic and the argument parser's print | 0 | 0 | Source audit |
| Known failure modes whose JSON stderr lines have shape 1 or 2 | all | all | Integration test |

## Verification

A source audit lists every line of `src/` that writes to stderr other than by
emitting a diagnostic record. Integration tests collect stderr from the failure
modes under `--diagnostics-format=json` and parse each line.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| NFR-005-AC-1 | The only writes to stderr in `src/` are the emit of a diagnostic record, the two writes of the path-query diagnostic and the argument parser's print | Test |
| NFR-005-AC-2 | Under `--diagnostics-format=json`, each stderr line of each known failure mode parses as JSON with shape 1 or 2 of the statement; argument errors are excepted | Test |
