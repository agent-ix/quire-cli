// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The fault checks of the shipped tests (FR-053).

use std::process::Command;

use ix_cli_kit::evidence_kit::{require_noticed, SeededFault};

/// Require that `test` of this executable passes on the `quire` under test and
/// fails with `because` in its report against an altered one, so that a broken
/// script does not count. `script` is a POSIX shell script in which `$REAL` is
/// the program under test.
pub fn require_failure(test: &str, because: &str, script: &str) {
    let noticed = require_noticed(&SeededFault {
        program: &super::quire_binary(),
        program_variable: "QUIRE_SELFTEST_BINARY",
        test,
        because,
        script,
    });
    assert_eq!(noticed, Ok(()));
}

/// A script that runs the program for `command` and replaces `from` with `to`
/// in its standard output, keeping its exit status. Without the replacement
/// the output is the program's own.
pub fn altered_output(command: &str, from: &str, to: &str) -> String {
    format!(
        r#"[ "$1" = {command} ] || exec "$REAL" "$@"
out=$("$REAL" "$@")
code=$?
altered=$(printf '%s\n' "$out" | sed 's/{from}/{to}/g') || altered=
printf '%s\n' "${{altered:-$out}}"
exit $code"#
    )
}

/// Require that every test this executable ships as `target` fails against a
/// program that says nothing, whether that program exits 0 or 1.
pub fn require_silent_programs_fail(target: &str) {
    let shipped = include_str!("../../selftest-tests.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(of, test)| (of == target).then_some(test))
        .collect::<Vec<_>>();
    assert!(!shipped.is_empty(), "{target} ships no test");
    let executable = std::env::current_exe().expect("this test executable");
    for program in ["/bin/true", "/bin/false"] {
        let output = Command::new(&executable)
            .arg("--exact")
            .args(&shipped)
            .env("QUIRE_SELFTEST_BINARY", program)
            .output()
            .expect("the shipped tests start");
        let report = String::from_utf8_lossy(&output.stdout);
        for test in &shipped {
            assert!(
                report.contains(&format!("test {test} ... FAILED")),
                "{test} did not fail against {program}: {report}"
            );
        }
    }
}
