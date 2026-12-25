//! Which source marker backs a criterion, through the built binary (FR-017,
//! upstream quire-rs FR-051).

mod common;

use std::fs;

use ix_trace_rs::trace;
use tempfile::TempDir;

use common::quire;

const MANIFEST: &str = r#"manifest_version: 1.0.0
name: markers
version: 0.0.1
artifact_types:
- name: FR
traceability:
  trace_targets:
  - name: acceptance-criterion
    archetype: FR
    section: Acceptance Criteria
    id_column: ID
  obligations:
  - name: acceptance-criterion
    target: acceptance-criterion
    statement_column: Criteria
    method_column: Verification
  trace_tags:
    markers:
    - name: ts-trace-helper
      language: typescript
      pattern: '\btrace\(([^)]*)\)'
      template: 'trace({ids})'
    - name: python-comment
      language: python
      pattern: '#\s*Trace:\s*([^\n]+)'
      template: '# Trace: {ids}'
    - name: rust-comment
      language: rust
      pattern: 'Trace:\s*([A-Z0-9-]+)'
      template: '/// Trace: {ids}'
"#;

const REQUIREMENT: &str = "---\nid: FR-001\ntype: FR\n---\n# Lamp\n\n\
    ## Acceptance Criteria\n\n\
    | ID | Criteria | Verification |\n|----|----------|--------------|\n\
    | FR-001-AC-1 | The lamp turns on. | Test |\n\
    | FR-001-AC-2 | The lamp turns off. | Test |\n";

fn corpus(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let base = [
        ("module/manifest.yaml", MANIFEST),
        ("spec/FR-001.md", REQUIREMENT),
    ];
    for (path, content) in base.iter().chain(files) {
        let target = dir.path().join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
        fs::write(target, content).expect("write");
    }
    dir
}

/// The exit code, stdout and stderr of `quire <command>` over `dir`.
fn run(dir: &TempDir, command: &[&str]) -> (Option<i32>, String, String) {
    let out = quire()
        .current_dir(dir.path())
        .args(command)
        .args(["--scope", ".", "--module", "module"])
        .output()
        .expect("run");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The matrix line of the criterion `id`.
fn row(dir: &TempDir, id: &str) -> String {
    let (code, stdout, stderr) = run(dir, &["matrix"]);
    assert_eq!(code, Some(0), "{stderr}");
    stdout
        .lines()
        .find(|line| line.contains(id))
        .unwrap_or_else(|| panic!("no {id} row: {stdout}"))
        .to_string()
}

#[trace("FR-007-AC-7")]
#[test]
fn a_typescript_marker_in_an_assigned_helper_backs_no_criterion() {
    for helper in [
        "let help;\n  help = () => { trace('FR-001-AC-1'); };\n  help();",
        "run({ help: () => { trace('FR-001-AC-1'); } });",
        "new (class { constructor() { trace('FR-001-AC-1'); } })();",
    ] {
        let source = format!(
            "it('turns on', () => {{\n  {helper}\n}});\n\
             it('turns off', () => {{\n  trace('FR-001-AC-2');\n}});\n"
        );
        let dir = corpus(&[("tests/lamp.test.ts", &source)]);
        assert!(
            row(&dir, "FR-001-AC-2").contains("lamp.test.ts"),
            "{helper}"
        );
        assert!(
            !row(&dir, "FR-001-AC-1").contains("lamp.test.ts"),
            "{helper}"
        );
        let (code, _, stderr) = run(&dir, &["matrix", "--strict"]);
        assert_eq!(code, Some(1), "{helper}: {stderr}");
    }
}

#[trace("FR-007-AC-7")]
#[test]
fn a_python_comment_above_a_first_method_or_after_a_decorator_backs_its_test() {
    let dir = corpus(&[(
        "tests/test_lamp.py",
        "class TestOn:\n    # Trace: FR-001-AC-1\n    def test_on(self):\n        pass\n\n\
         class TestOff:\n    @slow  # Trace: FR-001-AC-2\n    def test_off(self):\n        pass\n",
    )]);
    for id in ["FR-001-AC-1", "FR-001-AC-2"] {
        assert!(row(&dir, id).contains("test_lamp.py"), "{id}");
    }
    let (code, _, stderr) = run(&dir, &["matrix", "--strict"]);
    assert_eq!(code, Some(0), "{stderr}");
}

#[trace("FR-017-AC-30")]
#[test]
fn an_id_outside_a_marker_is_answered_with_a_line_that_binds() {
    let dir = corpus(&[(
        "tests/lamp.rs",
        "// FR-001-AC-1\n#[test]\nfn on() {}\n\n\
         // FR-001-AC-2\nfn helper(_data: &[u8]) {}\n\n\
         fuzz_target!(|data: &[u8]| helper(data));\n",
    )]);
    let (_, _, stderr) = run(&dir, &["coverage", "--all-diagnostics"]);
    for id in ["FR-001-AC-1", "FR-001-AC-2"] {
        let wanted = format!("write `/// Trace: {id}` on the test instead");
        assert!(stderr.contains(&wanted), "{wanted}: {stderr}");
    }
    assert!(!stderr.contains("a comment never binds"), "{stderr}");
}

#[trace("FR-007-AC-7")]
#[test]
fn a_typescript_marker_with_template_literals_or_a_dotted_name_binds_its_ids() {
    for marker in [
        "trace(`FR-001-AC-1`);",
        "trace([`FR-001-AC-1`]);",
        "trace(['FR-001-AC-1', Criteria.off]);",
    ] {
        let source = format!(
            "it('turns on', () => {{\n  {marker}\n}});\n\
             it('turns off', () => {{\n  trace('FR-001-AC-2');\n}});\n"
        );
        let dir = corpus(&[("tests/lamp.test.ts", &source)]);
        assert!(
            row(&dir, "FR-001-AC-1").contains("lamp.test.ts"),
            "{marker}"
        );
        let (code, _, stderr) = run(&dir, &["matrix", "--strict"]);
        assert_eq!(code, Some(0), "{marker}: {stderr}");
    }
}
