//! The report the release owner prepares at a release candidate.
//!
//! It starts each program directly, never through a shell.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;
use serde::Deserialize;

use crate::{read, Error, Result};

/// Matrix statuses that leave nothing for the report to name.
const COVERED: [&str; 4] = [
    "tagged",
    "qualified-record",
    "retired",
    "method-without-symbol",
];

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
}

#[derive(Debug, Deserialize)]
struct Requirement {
    criteria: Vec<Criterion>,
}

#[derive(Debug, Deserialize)]
struct Criterion {
    id: String,
    status: String,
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

    let mut ran = |program: &str, arguments: &[&str]| -> Result<String> {
        let output = runner(program, arguments)?;
        if output.success {
            Ok(output.stdout.trim().to_owned())
        } else {
            Err(Error::ToolFailed {
                command: format!("{program} {}", arguments.join(" ")),
                detail: output.stderr.trim().to_owned(),
            })
        }
    };
    let changes = ran("git", &["status", "--porcelain", "--untracked-files=all"])?;
    if !changes.is_empty() {
        return Err(Error::DirtyWorktree { changes });
    }
    let commit = ran("git", &["rev-parse", "HEAD"])?;
    let quire = ran("quire", &["--version"])?;
    let quoin = ran("quoin", &["--version"])?;
    let matrix: Matrix = serde_json::from_str(&ran(
        "quire",
        &["matrix", "--scope", ".", "--format", "json"],
    )?)
    .map_err(|source| Error::MatrixJson { source })?;
    let tests = runner("make", &["test"])?;

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut uncovered = Vec::new();
    for criterion in matrix
        .coverage_matrix
        .entries
        .iter()
        .flat_map(|requirement| &requirement.criteria)
    {
        *counts.entry(&criterion.status).or_default() += 1;
        if !COVERED.contains(&criterion.status.as_str()) {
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
         - `make test`: {outcome}\n\
         - Quire: {quire}\n\
         - Quoin: {quoin}\n\n\
         ## Test results\n\n```text\n{}\n```\n\n\
         ## Requirement coverage\n\n| Status | Criteria |\n|---|---|\n",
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
        "\n## Uncovered requirements\n\n{uncovered}\n\n## Known defects\n\n{defects}\n"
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
