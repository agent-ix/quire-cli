---
title: Run the self-tests
type: how-to
description: Install quire's matching offline self-test runners and retain a run record.
---

`quire selftest --run` runs a set of quire's own command tests against the
installed binary and retains their outcomes in a JSON record. The command makes
no network request. Install the runner files for the exact quire version and
Linux target before running the tests.

## What the tests cover

The tests are a configured subset of the normal test suite, listed in
[`selftest-tests.txt`](../selftest-tests.txt). Each one writes its own inputs or
carries them in the runner, so no source checkout, installed module, Git
repository or other tool is needed.

| Feature | Commands exercised |
| --- | --- |
| Version and self-test | `quire --version`, `quire selftest` |
| Parse and edit | `quire parse`, `lookup`, `edit`, `fix` |
| Validation | `quire validate`, including `--okf` bundles |
| Traceability | `quire coverage --strict`, `matrix`, `symbols`, `trace` |

A pass says these commands behaved as the tests state. It does not cover every
command or option; `export`, `impact` and `assurance`, for example, are not run.

Each function of the tool evidence kit also has a fault check: a test that runs
one of its tests against a script that alters one thing the installed program
does, and passes only when that test notices.

## Before you start

Install quire on Linux x86_64 or aarch64 and make sure `quire` is on `PATH`.
The steps use `curl`, `tar` and `jq`. The fault checks need `/bin/sh`, `cat`,
`chmod`, `head` and `sed`. Other platforms can list the tests but
cannot run them.

## Install the matching runner files

1. Read the installed version and the target.

   ```sh
   version=$(quire --version | cut -d' ' -f2)
   target="$(uname -m)-unknown-linux-musl"
   ```

   Release binaries are built for the `musl` targets. A quire you build from
   source reports its own target in the message `quire selftest --run` prints
   when no runner is installed.

2. Download the release asset and extract it into the cache.

   ```sh
   cache=${XDG_CACHE_HOME:-"$HOME/.cache"}/quire/selftest/v$version/$target
   asset="quire-selftest-runner-v$version-$target.tar.gz"
   mkdir -p "$cache"
   curl --fail --location \
     "https://github.com/agent-ix/quire-cli/releases/download/v$version/$asset" \
     | tar -xzf - -C "$cache"
   ```

   The archive holds one executable for each group of tests. To keep them
   elsewhere, set `QUIRE_SELFTEST_CACHE_DIR`; the command then looks in
   `$QUIRE_SELFTEST_CACHE_DIR/quire/selftest/v$version/$target`.

## Run and inspect the record

```sh
quire selftest --list
quire selftest --run --out selftest.json
jq '{toolVersion, results: [.results[] | {id, status, criteria}]}' selftest.json
```

`--run` runs every listed test. Add `--case <test-name>`, once or more, to run
only those. Each test has 60 seconds. A test that fails or errors makes the
command exit with code 1, and the record keeps each result's status, detail and
standard error.

The record's `expectedTests` names every listed test, also with `--case`, so a
reader can tell which tests have no result.

With `--out`, the record is written to that file only. Inside a repository with
a `spec/evidence/` directory, the record is also retained under it, and without
`--out` it is printed to standard output.

## Write the tool evidence kit

Add `--kit` to write one Markdown document about the installed release, for your
safety assessor:

```sh
quire selftest --run --out selftest.json --kit evidence-kit.md
```

The kit states the intended use, each claimed function with the result of its
tests and fault check, the anomaly documents the release embeds and the limits.
The tool classification places are blank for your assessor. The kit is not a
certificate.

Name a new file: an existing file, or the `--out` file, is refused before any
test starts. The kit is written after the run record, also when a test fails.

Each release also attaches the kit and run record that its build wrote on each
Linux target, `quire-evidence-kit-v<version>-<target>.md` and
`quire-selftest-record-v<version>-<target>.json`. They describe the run on the
build machine; run the command above for evidence about yours.

To see that a kit covers every shipped test, compare the record's
`expectedTests` with `selftest-tests.txt` at the release tag.
