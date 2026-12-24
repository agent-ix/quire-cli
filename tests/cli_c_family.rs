//! C and C++ source tags through the built binary (FR-017, upstream quire-rs
//! FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use serde_json::Value;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: c-family
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  trace_tags:
    markers:
    - name: rust-trace-attribute
      language: rust
      pattern: '#\[trace\(((?:\s*"[^"]*"\s*,?)+)\)\]'
      template: '#[trace({ids})]'
    - name: c-comment
      language: c
      syntax: comment
      pattern: '//\s*trace:\s*(FR-[0-9]+-AC-[0-9]+)$'
    - name: cpp-comment
      language: cpp
      syntax: comment
      pattern: '//\s*trace:\s*(FR-[0-9]+-AC-[0-9]+)$'
    implements:
    - name: c-implements
      language: c
      syntax: comment
      pattern: '//\s*implements:\s*(FR-[0-9]+-AC-[0-9]+)$'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n\
    | FR-001-AC-3 | The lamp dims. | Test |\n";

/// Write each file under `dir`; the fixtures hold `module/` and `scope/`.
fn write_tree(dir: &TempDir, files: &[(&str, &str)]) -> (String, String) {
    for (path, content) in files {
        let target = dir.path().join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
        fs::write(target, content).expect("write");
    }
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    (path("scope"), path("module"))
}

/// A tagged Rust test beside a Unity test in `.c`, an `implements` comment in
/// `.h` and a GoogleTest case in `.cpp`.
fn tree(dir: &TempDir) -> (String, String) {
    let files = [
        ("module/manifest.yaml", MANIFEST),
        ("scope/spec/FR-001.md", REQUIREMENT),
        (
            "scope/src/lib.rs",
            "#[trace(\"FR-001-AC-1\")]\n#[test]\nfn lamp_on() {}\n",
        ),
        (
            "scope/src/lamp.h",
            "// implements: FR-001-AC-2\nstatic inline void lamp_off(void) {}\n",
        ),
        (
            "scope/tests/lamp.c",
            "#include \"unity.h\"\n\n// trace: FR-001-AC-2\nvoid check_off(void) {}\n\n\
             int main(void) { UNITY_BEGIN(); RUN_TEST(check_off); return UNITY_END(); }\n",
        ),
        (
            "scope/tests/dim.cpp",
            "#include <gtest/gtest.h>\n\n// trace: FR-001-AC-3\nTEST(Lamp, Dims) {}\n",
        ),
    ];
    write_tree(dir, &files)
}

fn json(args: &[&str]) -> Value {
    let out = quire().args(args).output().expect("run");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("json")
}

#[trace("FR-017-AC-25")]
#[test]
fn coverage_and_trace_count_c_and_cpp_tags() {
    let dir = TempDir::new().expect("tempdir");
    let (scope, module) = tree(&dir);

    let report = json(&["coverage", "--scope", &scope, "--module", &module, "--json"]);
    let census = report["binding_census"].as_array().expect("binding_census");
    for language in ["c", "cpp", "rust"] {
        let record = census
            .iter()
            .find(|record| record["language"] == language)
            .unwrap_or_else(|| panic!("no {language} census record: {report}"));
        assert_eq!(record["bound"], 1, "{language}: {report}");
    }

    for (id, language, symbol) in [
        ("FR-001-AC-2", "c", "check_off"),
        ("FR-001-AC-3", "cpp", "Lamp.Dims"),
    ] {
        let found = json(&[
            "trace", "--scope", &scope, "--module", &module, "--id", id, "--json",
        ]);
        let verifies = found["claims"]["verifies"].as_array().expect("verifies");
        assert_eq!(verifies.len(), 1, "{found}");
        assert_eq!(verifies[0]["language"], language, "{found}");
        assert_eq!(verifies[0]["symbol"], symbol, "{found}");
    }

    let found = json(&[
        "trace",
        "--scope",
        &scope,
        "--module",
        &module,
        "--id",
        "FR-001-AC-2",
        "--json",
    ]);
    let implements = found["claims"]["implements"]
        .as_array()
        .expect("implements");
    assert_eq!(implements.len(), 1, "{found}");
    assert_eq!(implements[0]["symbol"], "lamp_off", "{found}");
    assert_eq!(implements[0]["language"], "c", "{found}");
}

/// Definitions whose names a C-family reader can get wrong, a guarded header,
/// a macro block that names a registered test, and a test that does not count.
fn hard_tree(dir: &TempDir) -> (String, String) {
    write_tree(
        dir,
        &[
            ("module/manifest.yaml", MANIFEST),
            ("scope/spec/FR-001.md", REQUIREMENT),
            (
                "scope/src/lamp.h",
                "#ifndef LAMP_H\n#define LAMP_H\n\
                 #ifdef __cplusplus\nextern \"C\" {\n#endif\n\
                 // implements: FR-001-AC-1\n\
                 static inline char *lamp_text(int id) { return 0; }\n\
                 #ifdef __cplusplus\n}\n#endif\n#endif\n",
            ),
            (
                "scope/src/lamp.cpp",
                "struct Lamp {\n  Lamp() {}\n  ~Lamp() {}\n};\n\
                 Lamp &get_lamp(int index) { static Lamp lamp; return lamp; }\n",
            ),
            // `check_led` is declared and registered, and no file defines it.
            // `check_dim` is defined and registered.
            (
                "scope/tests/absent.c",
                "#include \"unity.h\"\nvoid check_led(void);\nvoid check_dim(void) {}\n\
                 void helper(void) {\n  // trace: FR-001-AC-2\n  \
                 LOG_BLOCK(check_led) { go(); }\n}\n\
                 int main(void) { UNITY_BEGIN(); RUN_TEST(check_led); RUN_TEST(check_dim); return UNITY_END(); }\n",
            ),
            (
                "scope/tests/uncounted.cpp",
                "#include <gmock/gmock.h>\n\n// trace: FR-001-AC-3\nTEST(Lamp, Dims) {}\n",
            ),
        ],
    )
}

#[trace("FR-017-AC-26")]
#[test]
fn c_and_cpp_names_guard_and_uncounted_tests_are_reported_as_they_are() {
    let dir = TempDir::new().expect("tempdir");
    let (scope, module) = hard_tree(&dir);

    let table = json(&["symbols", "--scope", &scope, "--json"]);
    let names: Vec<&str> = table["symbols"]
        .as_array()
        .expect("symbols")
        .iter()
        .filter_map(|symbol| symbol["symbol"].as_str())
        .collect();
    for name in ["lamp_text", "Lamp.Lamp", "Lamp.~Lamp", "get_lamp"] {
        assert!(names.contains(&name), "{name}: {table}");
    }
    for parameter in ["id", "index"] {
        assert!(!names.contains(&parameter), "{parameter}: {table}");
    }

    // The registration that names no definition costs the file nothing else.
    let in_absent = |name: &str| {
        table["symbols"]
            .as_array()
            .expect("symbols")
            .iter()
            .find(|symbol| symbol["path"] == "tests/absent.c" && symbol["symbol"] == name)
            .unwrap_or_else(|| panic!("{name}: {table}"))
    };
    assert_eq!(in_absent("check_dim")["kind"], "test_function", "{table}");
    for function in ["helper", "main"] {
        assert_ne!(in_absent(function)["kind"], "test_function", "{table}");
    }

    let claims = |id: &str| {
        json(&[
            "trace", "--scope", &scope, "--module", &module, "--id", id, "--json",
        ])["claims"]
            .clone()
    };
    let guarded = claims("FR-001-AC-1");
    assert_eq!(guarded["implements"][0]["symbol"], "lamp_text", "{guarded}");
    for uncovered in ["FR-001-AC-2", "FR-001-AC-3"] {
        let found = claims(uncovered);
        let verifies = found["verifies"].as_array().expect("verifies");
        assert!(verifies.is_empty(), "{uncovered}: {found}");
    }

    let out = quire()
        .args(["coverage", "--scope", &scope, "--module", &module, "--json"])
        .output()
        .expect("run");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("uncounted-test: tests/uncounted.cpp:4 TEST "),
        "{err}"
    );
    assert!(
        err.contains("unbound-registration: tests/absent.c:8 RUN_TEST(check_led) "),
        "{err}"
    );
}

#[trace("FR-017-AC-25")]
#[test]
fn a_cpp_file_with_a_macro_in_a_class_head_is_read() {
    let dir = TempDir::new().expect("tempdir");
    let (scope, module) = write_tree(
        &dir,
        &[
            ("module/manifest.yaml", MANIFEST),
            ("scope/spec/FR-001.md", REQUIREMENT),
            (
                "scope/tests/lamp.cpp",
                "#include <gtest/gtest.h>\n\nclass LAMP_API Lamp : public Device {\n  \
                 Q_OBJECT\n public:\n  Lamp();\n};\n\n\
                 // trace: FR-001-AC-1\nTEST(Lamp, Dims) {}\n",
            ),
        ],
    );

    let report = json(&[
        "coverage", "--scope", &scope, "--module", &module, "--strict", "--json",
    ]);

    assert_eq!(report["binding_census"][0]["language"], "cpp", "{report}");
    assert_eq!(report["binding_census"][0]["bound"], 1, "{report}");
}

/// This build has no Ada adapter, so a tree holding Ada source is refused
/// rather than counted without it.
#[trace("FR-017-AC-28")]
#[test]
fn a_tree_with_ada_source_is_refused() {
    let dir = TempDir::new().expect("tempdir");
    let manifest = format!(
        "{MANIFEST}  required_relations:\n  - name: fr-is-addressed\n    from: FR\n    \
         edges: [addresses]\n    to: [FR]\n    direction: incoming\n    \
         check: unaddressed-fr\n"
    );
    let (scope, module) = write_tree(
        &dir,
        &[
            ("module/manifest.yaml", manifest.as_str()),
            ("scope/spec/FR-001.md", REQUIREMENT),
            (
                "scope/src/lib.rs",
                "#[trace(\"FR-001-AC-1\")]\n#[test]\nfn lamp_on() {}\n",
            ),
            (
                "scope/src/lamp.adb",
                "procedure Lamp is\nbegin\n   null;\nend Lamp;\n",
            ),
        ],
    );
    let base = ["--scope", scope.as_str(), "--module", module.as_str()];

    for (command, extra, code) in [
        ("coverage", &[][..], 3),
        ("matrix", &[][..], 3),
        ("relations", &[][..], 3),
        ("trace", &["--id", "FR-001-AC-1"][..], 4),
    ] {
        let out = quire()
            .arg(command)
            .args(base)
            .args(extra)
            .output()
            .expect("run");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{command}: {stderr}");
        assert!(
            stderr.contains("cannot extract symbols for: ada"),
            "{command}: {stderr}"
        );
    }
    let table = json(&["symbols", "--scope", &scope, "--json"]);
    assert_eq!(table["symbols"][0]["symbol"], "lamp_on", "{table}");
}
