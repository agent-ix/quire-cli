//! The revision snapshots `quire impact` analyses, and what it cannot analyse in
//! them (FR-049).
//!
//! A snapshot is read from the commit's tree and blobs, so it holds the committed
//! bytes of the whole repository: no Git attribute and no working directory
//! changes it.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use anyhow::{anyhow, Context, Result};
use ix_trace_rs::implements;
use quire_rs::impact::SourceSnapshot;
use quire_rs::symbols::{extract_file, DiagnosticSeverity};
use quire_rs::traceability::SourceLanguage;
use serde::Serialize;

const SYMLINK: &str = "120000";
const SUBMODULE: &str = "160000";

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    mode: String,
    object: String,
}

/// Every tracked path of one commit, keyed by the bytes of its name.
type Tree = BTreeMap<Vec<u8>, Entry>;

/// A path the analysis does not cover, and why.
#[derive(Debug, Clone, Serialize)]
pub struct NotAnalysed {
    pub path: String,
    pub reason: String,
    /// A changed source path: analysis that was owed and did not happen.
    #[serde(skip)]
    pub changed_source: bool,
    /// The selection cannot be complete without it.
    #[serde(skip)]
    pub incomplete: bool,
}

/// One commit, written out to a directory of its own.
pub struct Revision {
    tree: Tree,
    root: tempfile::TempDir,
    pub snapshot: SourceSnapshot,
    /// Source paths whose content is not UTF-8.
    unreadable: BTreeSet<String>,
}

impl Revision {
    /// Writes out `revision` and reads its source files, and with
    /// `include_documents` its JSON and Markdown files too.
    #[implements("FR-049-AC-11")]
    #[implements("FR-049-AC-12")]
    pub fn read(repo: &Path, revision: &str, include_documents: bool) -> Result<Self> {
        let tree = list(repo, revision)?;
        let root = tempfile::tempdir()?;
        materialize(repo, revision, &tree, root.path())?;
        let mut files = BTreeMap::new();
        let mut unreadable = BTreeSet::new();
        for (name, entry) in &tree {
            let Ok(name) = std::str::from_utf8(name) else {
                continue;
            };
            let document = name.ends_with(".json") || name.ends_with(".md");
            if entry.mode == SYMLINK
                || entry.mode == SUBMODULE
                || !(source_file(name) || (include_documents && document))
            {
                continue;
            }
            let bytes = std::fs::read(root.path().join(name))
                .with_context(|| format!("reading {name} of {revision}"))?;
            match String::from_utf8(bytes) {
                Ok(text) => {
                    files.insert(name.to_owned(), text);
                }
                Err(_) => {
                    unreadable.insert(name.to_owned());
                }
            }
        }
        Ok(Self {
            tree,
            root,
            snapshot: SourceSnapshot {
                revision: revision.into(),
                files,
            },
            unreadable,
        })
    }

    pub fn root(&self) -> &Path {
        self.root.path()
    }
}

/// The names of the paths that differ between two commits, a renamed file under
/// both of its names.
#[implements("FR-049-AC-1")]
#[implements("FR-049-AC-9")]
fn changed<'a>(base: &'a Revision, head: &'a Revision) -> BTreeSet<&'a Vec<u8>> {
    base.tree
        .keys()
        .chain(head.tree.keys())
        .filter(|name| base.tree.get(*name) != head.tree.get(*name))
        .collect()
}

/// The changed paths to hand to the engine, and every path it does not cover.
pub struct Difference {
    pub analysable: Vec<String>,
    pub not_analysed: Vec<NotAnalysed>,
}

#[implements("FR-049-AC-3")]
#[implements("FR-049-AC-9")]
#[implements("FR-049-AC-10")]
pub fn difference(base: &Revision, head: &Revision) -> Difference {
    let changed = changed(base, head);
    let mut analysable = Vec::new();
    let mut not_analysed = Vec::new();
    for name in &changed {
        let path = String::from_utf8_lossy(name).into_owned();
        let source = source_file(&path);
        let entries = [base.tree.get(*name), head.tree.get(*name)];
        let is = |mode: &str| entries.iter().flatten().any(|entry| entry.mode == mode);
        // A submodule holds source whatever it is called.
        let changed_source = source || is(SUBMODULE);
        let mut gap = |reason: String| {
            not_analysed.push(NotAnalysed {
                path: path.clone(),
                reason,
                changed_source,
                incomplete: changed_source,
            });
        };
        if std::str::from_utf8(name).is_err() {
            gap("the name is not UTF-8".into());
        } else if is(SUBMODULE) {
            gap("a submodule".into());
        } else if is(SYMLINK) {
            gap("a symbolic link".into());
        } else if !source {
            gap("not a source file".into());
        } else if let Some(reason) = unread(&path, base, head) {
            gap(reason);
        } else {
            // The engine is told of an unsupported language too: it reports it.
            if let Some(reason) = unanalysable(&path, base, head) {
                gap(reason);
            }
            analysable.push(path);
        }
    }
    // An unchanged file that cannot be read may hold a test of a changed symbol.
    for (name, entry) in &head.tree {
        let path = String::from_utf8_lossy(name);
        if changed.contains(name) || !path.ends_with(".rs") || entry.mode == SYMLINK {
            continue;
        }
        let reason = if std::str::from_utf8(name).is_err() {
            "the name is not UTF-8"
        } else if head.unreadable.contains(path.as_ref()) {
            "the content is not UTF-8"
        } else {
            continue;
        };
        not_analysed.push(NotAnalysed {
            path: path.into_owned(),
            reason: format!("unchanged, and {reason}: its symbols and tests are not read"),
            changed_source: false,
            incomplete: true,
        });
    }
    not_analysed.sort_by(|a, b| a.path.cmp(&b.path));
    Difference {
        analysable,
        not_analysed,
    }
}

/// Why the content of a changed source file cannot be read as text.
fn unread(path: &str, base: &Revision, head: &Revision) -> Option<String> {
    let side = match (
        base.unreadable.contains(path),
        head.unreadable.contains(path),
    ) {
        (true, true) => "both revisions",
        (true, false) => "the base revision",
        (false, true) => "the head revision",
        (false, false) => return None,
    };
    Some(format!("the content is not UTF-8 in {side}"))
}

/// Why the engine does not analyse a source file it can read.
fn unanalysable(path: &str, base: &Revision, head: &Revision) -> Option<String> {
    if !path.ends_with(".rs") {
        return Some("the source language is not supported".into());
    }
    [("base", base), ("head", head)]
        .iter()
        .find_map(|(side, revision)| {
            let text = revision.snapshot.files.get(path)?;
            extract_file(path, SourceLanguage::Rust, text)
                .diagnostics
                .into_iter()
                .find(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
                .map(|diagnostic| {
                    format!(
                        "extraction failed in the {side} revision: {}",
                        diagnostic.reason
                    )
                })
        })
}

/// The changed files of a dependency that the move analysis does not cover. A
/// file that cannot be read is taken out of both snapshots, so that the engine
/// does not take it for added or removed.
#[implements("FR-049-AC-14")]
pub fn upstream_gaps(base: &mut Revision, head: &mut Revision) -> Vec<NotAnalysed> {
    let Difference { not_analysed, .. } = difference(base, head);
    let gaps: Vec<NotAnalysed> = not_analysed
        .into_iter()
        .filter_map(|mut gap| {
            if !gap.changed_source {
                // The move analysis reads JSON and Markdown too.
                gap.reason = unread(&gap.path, base, head)?;
            }
            Some(gap)
        })
        .collect();
    let unreadable: Vec<String> = base
        .unreadable
        .iter()
        .chain(&head.unreadable)
        .cloned()
        .collect();
    for path in unreadable {
        base.snapshot.files.remove(&path);
        head.snapshot.files.remove(&path);
    }
    gaps
}

#[implements("FR-049-AC-4")]
#[implements("FR-049-AC-10")]
pub fn source_file(path: &str) -> bool {
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "rs" | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "hh"
            | "hxx"
            | "cs"
            | "go"
            | "java"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "mts"
            | "cts"
            | "py"
            | "pyi"
            | "pyx"
            | "rb"
            | "swift"
            | "kt"
            | "kts"
            | "scala"
            | "lean"
            | "qsl"
            | "sh"
            | "bash"
            | "zsh"
            | "ps1"
            | "php"
            | "pl"
            | "lua"
            | "hs"
            | "ml"
            | "mli"
            | "ex"
            | "exs"
            | "erl"
            | "zig"
            | "m"
            | "mm"
            | "dart"
            | "jl"
            | "r"
            | "sql"
            | "proto"
            | "vue"
            | "svelte"
    )
}

#[implements("FR-049-AC-8")]
#[implements("FR-049-CON-4")]
fn list(repo: &Path, revision: &str) -> Result<Tree> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["ls-tree", "-r", "-z", "--full-tree", revision])
        .output()
        .context("running git ls-tree")?;
    if !output.status.success() {
        return Err(anyhow!(
            "could not materialize snapshot {revision}: git ls-tree failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let unexpected = || anyhow!("unexpected git ls-tree output for {revision}");
            let tab = record
                .iter()
                .position(|byte| *byte == b'\t')
                .ok_or_else(unexpected)?;
            let mut fields = std::str::from_utf8(&record[..tab])?.split(' ');
            let mode = fields.next().ok_or_else(unexpected)?.to_owned();
            let object = fields.nth(1).ok_or_else(unexpected)?.to_owned();
            Ok((record[tab + 1..].to_vec(), Entry { mode, object }))
        })
        .collect()
}

/// Writes every file and symbolic link of `tree` under `root`.
#[implements("FR-049-AC-1")]
#[implements("FR-049-AC-3")]
#[implements("FR-049-AC-8")]
#[implements("FR-049-CON-4")]
fn materialize(repo: &Path, revision: &str, tree: &Tree, root: &Path) -> Result<()> {
    // A file takes the child's stderr, so a child that writes a lot of it cannot
    // block while its output is being read.
    let mut stderr = tempfile::tempfile()?;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr.try_clone()?)
        .spawn()
        .context("running git cat-file")?;
    let written = write_tree(&mut child, tree, root);
    drop(child.stdin.take());
    drop(child.stdout.take());
    let status = child.wait()?;
    if status.success() && written.is_ok() {
        return Ok(());
    }
    let mut message = Vec::new();
    stderr.rewind()?;
    stderr.read_to_end(&mut message)?;
    let failure = format!(
        "could not materialize snapshot {revision}: git cat-file ({status}): {}",
        String::from_utf8_lossy(&message).trim()
    );
    match written {
        Ok(()) => Err(anyhow!(failure)),
        Err(error) => Err(error.context(failure)),
    }
}

fn write_tree(child: &mut Child, tree: &Tree, root: &Path) -> Result<()> {
    let mut requests = child.stdin.take().context("git cat-file has no stdin")?;
    let mut answers = BufReader::new(child.stdout.take().context("git cat-file has no stdout")?);
    let mut links = Vec::new();
    for (name, entry) in tree {
        // A name that is not UTF-8 is reported and never read.
        let Ok(name) = std::str::from_utf8(name) else {
            continue;
        };
        if entry.mode == SUBMODULE {
            continue;
        }
        let path = inside(root, name)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        writeln!(requests, "{}", entry.object)?;
        requests.flush()?;
        let mut header = String::new();
        answers.read_line(&mut header)?;
        let size: u64 = header
            .trim_end()
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse().ok())
            .ok_or_else(|| anyhow!("git cat-file answered '{}' for {name}", header.trim_end()))?;
        let mut content = (&mut answers).take(size);
        let copied = if entry.mode == SYMLINK {
            let mut target = Vec::new();
            let copied = content.read_to_end(&mut target)? as u64;
            links.push((path, target));
            copied
        } else {
            std::io::copy(&mut content, &mut std::fs::File::create(path)?)?
        };
        let mut end = [0];
        answers.read_exact(&mut end)?;
        if copied != size {
            return Err(anyhow!("git cat-file cut {name} short"));
        }
    }
    // Links go last, so that no file is written through one.
    for (path, target) in links {
        link(&target, &path)?;
    }
    Ok(())
}

/// `name` under `root`, refused when it would leave it.
fn inside(root: &Path, name: &str) -> Result<PathBuf> {
    if name
        .split('/')
        .any(|part| matches!(part, "" | "." | ".." | ".git"))
    {
        return Err(anyhow!("the tree holds an unsafe path: {name}"));
    }
    Ok(root.join(name))
}

#[cfg(unix)]
fn link(target: &[u8], path: &Path) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(target), path)?;
    Ok(())
}

/// Without a way to make links everywhere, the target's name is written instead.
#[cfg(not(unix))]
fn link(target: &[u8], path: &Path) -> Result<()> {
    std::fs::write(path, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-049-AC-4")]
    fn source_extensions_are_classified_without_treating_docs_as_source() {
        assert!(source_file("src/lib.rs"));
        assert!(source_file("app/main.ts"));
        assert!(source_file("app/MAIN.CXX"));
        assert!(!source_file("spec/functional/FR-049.md"));
        assert!(!source_file("Cargo.toml"));
        assert!(!source_file("Makefile"));
    }

    #[test]
    #[trace("FR-049-AC-8")]
    fn a_tree_path_that_would_leave_the_snapshot_is_refused() {
        let root = Path::new("/snapshot");
        assert_eq!(inside(root, "a/b.rs").unwrap(), root.join("a/b.rs"));
        for name in ["../x", "a/../../x", "/etc/x", "a//b", "./a", ".git/config"] {
            assert!(inside(root, name).is_err(), "{name}");
        }
    }
}
