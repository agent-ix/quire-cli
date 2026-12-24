//! The report the release owner prepares at a release candidate.
//!
//! It starts each program directly, never through a shell.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;
use serde::Deserialize;
use syn::visit::{self, Visit};

use crate::{read, walk, Error, Result};

/// Matrix statuses that need no test run here.
const SETTLED: [&str; 2] = ["qualified-record", "retired"];

/// What one program printed, and whether it succeeded.
#[derive(Clone, Debug)]
pub struct Ran {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}

#[derive(Debug, Deserialize)]
struct Matrix {
    coverage_matrix: Entries,
}

#[derive(Debug, Deserialize)]
struct Entries {
    entries: Vec<Requirement>,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct Requirement {
    criteria: Vec<Criterion>,
}

#[derive(Debug, Deserialize)]
struct Criterion {
    id: String,
    status: String,
    #[serde(default)]
    binders: Vec<Binder>,
}

#[derive(Debug, Deserialize)]
struct Binder {
    qualified_name: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    package: Package,
}

#[derive(Debug, Deserialize)]
struct Package {
    version: String,
}

/// Run `program` in `root`. `MAKE`, `QUIRE` and `QUOIN` select another
/// executable, as in the Makefile.
fn start(root: &Path, program: &str, arguments: &[&str]) -> Result<Ran> {
    let selected = match program {
        "make" | "quire" | "quoin" => std::env::var(program.to_ascii_uppercase()).ok(),
        _ => None,
    };
    let output = Command::new(selected.as_deref().unwrap_or(program))
        .current_dir(root)
        .args(arguments)
        .output()
        .map_err(|source| Error::StartProgram {
            program: program.to_owned(),
            source,
        })?;
    Ok(Ran {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        success: output.status.success(),
    })
}

/// How many `#[test]` functions of each name the Rust sources hold.
#[derive(Default)]
struct Tests(BTreeMap<String, usize>);

impl<'ast> Visit<'ast> for Tests {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let is_test = node.attrs.iter().any(|attribute| {
            attribute
                .path()
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "test")
        });
        if is_test {
            *self.0.entry(node.sig.ident.to_string()).or_default() += 1;
        }
        visit::visit_item_fn(self, node);
    }
}

/// The names whose every test function passed: `printed` holds an `ok` line
/// for the name at least once for each. A test that was skipped by name,
/// ignored or compiled out for this host has no such line. The count holds in
/// whatever order the lines of the test binaries arrive.
fn passed_names(root: &Path, printed: &str) -> Result<BTreeSet<String>> {
    let mut tests = Tests::default();
    for path in walk::rust_files(
        root,
        &["src", "tests", "tools"],
        &["fixtures", "target", "node_modules"],
    )? {
        let source = String::from_utf8_lossy(&read(&path)?).into_owned();
        let file = syn::parse_file(&source).map_err(|source| Error::ParseRust { path, source })?;
        tests.visit_file(&file);
    }
    let mut passed: BTreeMap<&str, usize> = BTreeMap::new();
    for line in printed.lines() {
        let Some((name, "ok")) = line
            .trim()
            .strip_prefix("test ")
            .and_then(|rest| rest.split_once(" ... "))
        else {
            continue;
        };
        let name = name.strip_suffix(" - should panic").unwrap_or(name);
        let name = name.rsplit("::").next().unwrap_or(name);
        *passed.entry(name).or_default() += 1;
    }
    Ok(tests
        .0
        .into_iter()
        .filter(|(name, defined)| passed.get(name.as_str()).is_some_and(|n| n >= defined))
        .map(|(name, _)| name)
        .collect())
}

/// What `program` printed on stdout, or why it failed.
fn succeeded(
    runner: &mut dyn FnMut(&str, &[&str]) -> Result<Ran>,
    program: &str,
    arguments: &[&str],
) -> Result<String> {
    let output = runner(program, arguments)?;
    if output.success {
        Ok(output.stdout.trim().to_owned())
    } else {
        Err(Error::ToolFailed {
            command: format!("{program} {}", arguments.join(" ")),
            detail: output.stderr.trim().to_owned(),
        })
    }
}

/// The checked-out commit, refused when the worktree differs from it.
fn clean_head(ran: &mut dyn FnMut(&str, &[&str]) -> Result<String>) -> Result<String> {
    let changes = ran("git", &["status", "--porcelain", "--untracked-files=all"])?;
    if changes.is_empty() {
        ran("git", &["rev-parse", "HEAD"])
    } else {
        Err(Error::DirtyWorktree { changes })
    }
}

/// Write the release report of the repository at `root`.
pub fn run(root: &Path, known_defects: &Path) -> Result<PathBuf> {
    run_with(root, known_defects, &mut |program, arguments| {
        start(root, program, arguments)
    })
}

/// [`run`] with the programs started by `runner`.
#[implements("FR-025-AC-9")]
pub fn run_with(
    root: &Path,
    known_defects: &Path,
    runner: &mut dyn FnMut(&str, &[&str]) -> Result<Ran>,
) -> Result<PathBuf> {
    let manifest = root.join("Cargo.toml");
    let text = String::from_utf8_lossy(&read(&manifest)?).into_owned();
    let version = toml::from_str::<Manifest>(&text)
        .map_err(|source| Error::ParseManifest {
            path: manifest,
            source,
        })?
        .package
        .version;
    let report = root
        .join("releases")
        .join(&version)
        .join("release-report.md");
    match fs::symlink_metadata(&report) {
        Ok(_) => return Err(Error::ReportExists { path: report }),
        Err(source) if source.kind() == ErrorKind::NotFound => {}
        Err(source) => {
            return Err(Error::InspectPath {
                path: report,
                source,
            })
        }
    }
    let defects = String::from_utf8_lossy(&read(known_defects)?)
        .trim()
        .to_owned();
    if defects.is_empty() {
        return Err(Error::DefectsEmpty {
            path: known_defects.to_path_buf(),
        });
    }

    let mut ran = |program: &str, arguments: &[&str]| succeeded(runner, program, arguments);
    let commit = clean_head(&mut ran)?;
    let quire = ran("quire", &["--version"])?;
    let quoin = ran("quoin", &["--version"])?;
    let matrix: Matrix = serde_json::from_str(&ran(
        "quire",
        &["matrix", "--scope", ".", "--format", "json"],
    )?)
    .map_err(|source| Error::MatrixJson { source })?;
    let Entries { entries, errors } = matrix.coverage_matrix;
    let criteria: Vec<_> = entries
        .iter()
        .flat_map(|requirement| &requirement.criteria)
        .collect();
    if criteria.is_empty() || !errors.is_empty() {
        return Err(Error::MatrixUnusable {
            criteria: criteria.len(),
            errors: serde_json::Value::Array(errors).to_string(),
        });
    }
    let tests = runner("make", &["test"])?;
    let mut ran = |program: &str, arguments: &[&str]| succeeded(runner, program, arguments);
    let after = clean_head(&mut ran)?;
    if after != commit {
        return Err(Error::CommitMoved {
            before: commit,
            after,
        });
    }
    let passed = passed_names(root, &format!("{}\n{}", tests.stdout, tests.stderr))?;

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut uncovered = Vec::new();
    for criterion in criteria {
        *counts.entry(&criterion.status).or_default() += 1;
        let tested = criterion.binders.iter().any(|binder| {
            let name = &binder.qualified_name;
            passed.contains(name.rsplit("::").next().unwrap_or(name))
        });
        if !tested && !SETTLED.contains(&criterion.status.as_str()) {
            uncovered.push(format!("- {} ({})", criterion.id, criterion.status));
        }
    }
    let results: Vec<_> = tests
        .stdout
        .lines()
        .chain(tests.stderr.lines())
        .map(str::trim)
        .filter(|line| line.starts_with("test result:") || line.ends_with("... FAILED"))
        .collect();

    let outcome = if tests.success { "passed" } else { "failed" };
    let mut body = format!(
        "# quire-cli {version} release report\n\n\
         - Commit: `{commit}`\n\
         - Host: {} {}\n\
         - `make test`: {outcome}\n\
         - Quire: {quire}\n\
         - Quoin: {quoin}\n\n\
         ## Test results\n\n```text\n{}\n```\n\n\
         ## Requirement coverage\n\n| Matrix status | Criteria |\n|---|---|\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        results.join("\n")
    );
    for (status, count) in &counts {
        // Writing to a `String` cannot fail.
        let _ = writeln!(body, "| {status} | {count} |");
    }
    let uncovered = if uncovered.is_empty() {
        "None.".to_owned()
    } else {
        uncovered.join("\n")
    };
    let _ = write!(
        body,
        "\n## Uncovered requirements\n\n\
         Criteria with no qualified record and no test that passed in this run.\n\n\
         {uncovered}\n\n## Known defects\n\n{defects}\n"
    );

    let write = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Error::Write { path, source }
    };
    if let Some(directory) = report.parent() {
        fs::create_dir_all(directory).map_err(write(directory))?;
    }
    fs::write(&report, body).map_err(write(&report))?;
    if tests.success {
        Ok(report)
    } else {
        Err(Error::ReleaseTestsFailed { path: report })
    }
}
