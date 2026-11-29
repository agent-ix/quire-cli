#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Agent-IX

"""Run ignored real-converter export tests and retain their outcomes."""

from __future__ import annotations

import datetime as dt
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
TEST_SOURCES = {
    "cli_export": ROOT / "tests/cli_export.rs",
    "nfr010_mmdr_network": ROOT / "tests/nfr010_mmdr_network.rs",
    "tc_fr035_pdf_diagram_width": ROOT / "tests/tc_fr035_pdf_diagram_width.rs",
}
SUITE = "SUITE-004"
FOCUSED_TESTS = {
    "cli_export": {"real_exports_give_equal_text_and_structure_across_directories_and_zones"},
    "tc_fr035_pdf_diagram_width": {
        "real_pdf_scales_a_wide_diagram_to_the_text_area_and_keeps_a_narrow_one"
    },
    "nfr010_mmdr_network": {
        "real_mmdr_completes_without_opening_network_sockets_for_each_guaranteed_type"
    },
}
TRACE_ID = re.compile(r'"([A-Z]+-[0-9]+-AC-[0-9]+)"')
TEST_RESULT = re.compile(r"^test\s+(\w+)\s+\.\.\.\s+(ok|FAILED)$")
VERSION_ARGS = {
    "pandoc": ["--version"],
    "typst": ["--version"],
    "mmdr": ["--version"],
    "pdfimages": ["-v"],
    "pdfinfo": ["-v"],
    "pdftotext": ["-v"],
    "unzip": ["-v"],
    "bwrap": ["--version"],
    "strace": ["--version"],
    "python3": ["--version"],
    "engineering-assurance": ["--version"],
    "git": ["--version"],
    "cargo": ["--version"],
    "quoin": ["--version"],
}
REQUIRED_TOOLS = tuple(VERSION_ARGS)


def version(tool: str, executable: str) -> tuple[str | None, str | None]:
    try:
        result = subprocess.run(
            [executable, *VERSION_ARGS[tool]], capture_output=True, text=True, check=False, timeout=10
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return None, str(error)
    output = (result.stdout or result.stderr).strip()
    if result.returncode != 0 or not output:
        return None, f"{tool} version command exited {result.returncode}: {output}"
    return output.splitlines()[0], None


def test_groups() -> tuple[list[dict[str, object]], list[dict[str, object]]]:
    """Read ignored and explicitly focused live-tool tests with their trace IDs."""
    ignored_tests: list[dict[str, object]] = []
    focused_tests: list[dict[str, object]] = []
    ignored_by_target: dict[str, list[dict[str, object]]] = {}
    focused_by_target: dict[str, list[dict[str, object]]] = {}
    for target, source in TEST_SOURCES.items():
        if not source.is_file():
            raise ValueError(f"missing test source: {source}")
        lines = source.read_text(encoding="utf-8").splitlines()
        ignored_by_target[target] = []
        focused_by_target[target] = []
        trace_ids: list[str] | None = None
        ignored = False
        is_test = False
        index = 0
        while index < len(lines):
            line = lines[index].strip()
            if line.startswith("#[trace("):
                attribute = line
                while not attribute.endswith(")]") and index + 1 < len(lines):
                    index += 1
                    attribute += "\n" + lines[index].strip()
                trace_ids = sorted(set(TRACE_ID.findall(attribute)))
            elif line.startswith("#[ignore"):
                ignored = True
            elif line == "#[test]":
                is_test = True
            elif line.startswith("fn ") and "(" in line:
                name = line[3 : line.index("(")].strip()
                record = {
                    "name": name,
                    "target": target,
                    "source": str(source.relative_to(ROOT)),
                    "symbol": f"{target}::{name}",
                    "trace_ids": trace_ids or [],
                }
                if ignored and is_test:
                    if not trace_ids:
                        raise ValueError(f"ignored test {name} has no trace IDs in {source}")
                    ignored_by_target[target].append(record)
                elif name in FOCUSED_TESTS.get(target, set()) and is_test:
                    if not trace_ids:
                        raise ValueError(f"focused test {name} has no trace IDs in {source}")
                    focused_by_target[target].append(record)
                trace_ids = None
                ignored = False
                is_test = False
            elif line and not line.startswith(("#[", "//", "/*", "*")):
                trace_ids = None
                ignored = False
                is_test = False
            index += 1
    ignored_tests = [test for tests in ignored_by_target.values() for test in tests]
    focused_tests = [test for tests in focused_by_target.values() for test in tests]
    if not ignored_tests:
        raise ValueError("no ignored real-tool tests found")
    missing = {
        f"{target}::{name}"
        for target, names in FOCUSED_TESTS.items()
        for name in names - {str(test["name"]) for test in focused_by_target[target]}
    }
    if missing:
        raise ValueError(f"focused live-tool tests missing or ignored: {sorted(missing)}")
    return ignored_tests, focused_tests


def resolve_locked_build() -> str | None:
    configured = os.environ.get("LOCKED_BUILD", "locked-build.sh")
    candidate = Path(configured).expanduser()
    if candidate.is_file() and os.access(candidate, os.X_OK):
        return str(candidate.resolve())
    found = shutil.which(configured)
    if found:
        return found
    default = os.environ.get("LOCKED_BUILD_DEFAULT") == "1" or "LOCKED_BUILD" not in os.environ
    fallback = Path.home() / "dev/worktrees/locked-build.sh"
    if default and fallback.is_file() and os.access(fallback, os.X_OK):
        return str(fallback)
    return None


def app_version() -> str:
    """The version of the quire-cli under test, from its package manifest."""
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version = "([^"]+)"$', manifest, re.MULTILINE)
    if match is None:
        raise ValueError("Cargo.toml states no package version")
    return match.group(1)


def timestamp() -> str:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def source_commit() -> str:
    try:
        result = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=False, timeout=10
        )
    except (OSError, subprocess.TimeoutExpired):
        return "unavailable"
    return result.stdout.strip() if result.returncode == 0 else "unavailable"


def entry(test: dict[str, object], outcome: str, config: dict[str, object]) -> dict[str, object]:
    return {
        "symbol": test["symbol"],
        "traceIds": test["trace_ids"],
        "outcome": outcome,
        "config": config,
    }


def main() -> int:
    try:
        ignored, focused = test_groups()
    except (OSError, ValueError) as error:
        print(f"real-tool-test configuration error: {error}", file=sys.stderr)
        return 2
    tests = ignored + focused

    tool_versions: dict[str, str] = {}
    missing: list[str] = []
    for tool in REQUIRED_TOOLS:
        configured_executable = (
            os.environ.get("CARGO", "cargo")
            if tool == "cargo"
            else os.environ.get("QUOIN", "quoin")
            if tool == "quoin"
            else tool
        )
        executable = shutil.which(configured_executable)
        if executable is None:
            tool_versions[tool] = "unavailable"
            missing.append(f"{configured_executable} is unavailable on PATH")
            continue
        resolved, error = version(tool, executable)
        if error:
            tool_versions[tool] = "unavailable"
            missing.append(error)
        else:
            tool_versions[tool] = resolved or "unknown"

    locked_build = resolve_locked_build()
    if locked_build is None:
        missing.append("LOCKED_BUILD does not resolve to the locked-build.sh wrapper")

    base_config: dict[str, str] = {
        "tool_versions": json.dumps(tool_versions, sort_keys=True),
        "source_commit": source_commit(),
        "fixtures": "tests/fixtures/export",
    }
    entries: list[dict[str, object]] = []
    failed = False
    if missing:
        reason = "; ".join(missing)
        for test in tests:
            config = {
                **base_config,
                "test_source": test["source"],
                "command": "not run: required live-tool prerequisites unavailable",
                "execution_state": "not-executed",
                "error": reason,
            }
            entries.append(entry(test, "error", config))
        failed = True
    else:
        ignored_by_target: dict[str, list[dict[str, object]]] = {}
        for test in ignored:
            ignored_by_target.setdefault(str(test["target"]), []).append(test)
        command_groups = [
            (["cargo", "test", "--locked", "--test", target, "--", "--ignored"], group)
            for target, group in ignored_by_target.items()
        ]
        command_groups.extend(
            (
                [
                    "cargo",
                    "test",
                    "--locked",
                    "--test",
                    str(test["target"]),
                    "--",
                    "--exact",
                    str(test["name"]),
                ],
                [test],
            )
            for test in focused
        )
        for cargo_args, group in command_groups:
            command = [
                locked_build,
                str(ROOT / "target"),
                os.environ.get("CARGO", "cargo"),
                *cargo_args[1:],
            ]
            print("Focused command: " + " ".join(command), flush=True)
            try:
                result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=False)
            except OSError as error:
                result = None
                output = str(error)
            else:
                output = result.stdout + result.stderr
            print(output, end="" if output.endswith("\n") else "\n")
            observed: dict[str, str] = {}
            for line in output.splitlines():
                match = TEST_RESULT.match(line.strip())
                if match:
                    observed[match.group(1)] = match.group(2)
            if result is None:
                failed = True
            for test in group:
                state = observed.get(str(test["name"]))
                config = {
                    **base_config,
                    "test_source": test["source"],
                    # The wrapper and target paths are local to the machine and
                    # this record is committed, so keep only the cargo command.
                    "command": " ".join(["cargo", *cargo_args]),
                    "execution_state": "executed" if state else "not-executed",
                }
                if result is None:
                    outcome = "error"
                    config["error"] = output
                elif state == "ok":
                    outcome = "pass"
                elif state == "FAILED":
                    outcome = "error"
                    config["error"] = "real-tool test failed; see focused command output"
                    failed = True
                else:
                    outcome = "error"
                    config["error"] = f"test produced no result line; cargo exit={result.returncode}"
                    failed = True
                entries.append(entry(test, outcome, config))
            if result is not None and result.returncode != 0:
                failed = True

    results = tempfile.NamedTemporaryFile(prefix="quire-cli-real-tool-", suffix=".json", delete=False, mode="w", encoding="utf-8")
    with results:
        json.dump({"entries": entries}, results, sort_keys=True)
        results.write("\n")

    quoin = shutil.which(os.environ.get("QUOIN", "quoin"))
    if quoin is None:
        print("cannot record SUITE-004: quoin is unavailable on PATH", file=sys.stderr)
        return 2
    recorded = subprocess.run(
        [
            quoin,
            "evidence",
            "record",
            "--suite",
            SUITE,
            "--tool",
            # `quoin evidence record` takes a name followed by one exact version.
            f"quire-cli test-export-real {app_version()}",
            "--adapter",
            "entries",
            "--kind",
            "Integration",
            "--repo",
            str(ROOT),
            "--results",
            results.name,
            "--timestamp",
            timestamp(),
        ],
        cwd=ROOT,
        check=False,
    )
    if recorded.returncode != 0:
        return recorded.returncode
    if failed:
        print("real-tool-test recorded an error or not-executed entry; no passing live-tool result is claimed", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
