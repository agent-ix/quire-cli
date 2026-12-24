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
use quire_rs::impact::{covered_language, SourceSnapshot};
use quire_rs::symbols::{extract_file, language_of, DiagnosticSeverity};
use quire_rs::traceability::SourceLanguage;
use serde::Serialize;

use super::failure;
use super::pinned_corpus::plain_component;

const SYMLINK: &str = "120000";
const SUBMODULE: &str = "160000";

/// Extensions of source languages the engine does not read, as FR-049 lists
/// them.
const UNREAD_SOURCE: &[&str] = &[
    "ipp", "inl", "tpp", "tcc", "c++", "cppm", "pyi", "pyw", "pyx", "rb", "swift", "kt", "kts",
    "scala", "bash", "zsh", "ksh", "csh", "fish", "ps1", "psm1", "bat", "cmd", "php", "pl", "pm",
    "tcl", "awk", "lua", "hs", "ml", "mli", "ex", "exs", "erl", "hrl", "zig", "nim", "cr", "d",
    "m", "mm", "dart", "jl", "r", "sql", "proto", "vue", "svelte", "adb", "ads", "f", "for", "ftn",
    "fpp", "f77", "f90", "f95", "f03", "f08", "sv", "svh", "v", "vhd", "vhdl", "s", "asm", "cu",
    "cl", "groovy", "gradle", "st", "scl", "pas", "vb", "fs", "fsi", "fsx", "clj", "cljs", "cljc",
    "lisp", "el", "scm", "rkt", "hx", "sml", "elm", "purs", "coffee", "cob", "cbl", "sol", "vala",
    "gd", "ino", "glsl", "hlsl", "wgsl", "metal", "nix", "dfy", "agda", "idr", "thy", "tla", "h++",
    "txx", "inc", "ixx", "ccm", "cxxm", "c++m", "cuh", "pxd", "pxi", "nu", "astro", "bats",
    "robot", "resource", "feature", "story", "hurl", "slt", "phpt", "t", "test",
];

const UNKNOWN_ENDING: &str = "its ending is not that of a known source language";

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
    /// The path differs between the two revisions.
    #[serde(skip)]
    pub changed: bool,
    /// A link, or a name that is not UTF-8: its content is never read.
    #[serde(skip)]
    pub opaque: bool,
}

impl NotAnalysed {
    /// A changed source file that can be read as text and was not analysed.
    pub fn changed_source(path: String, reason: String) -> Self {
        Self {
            path,
            reason,
            changed_source: true,
            incomplete: true,
            changed: true,
            opaque: false,
        }
    }

    /// An unchanged file that names an id the selection looks up, and that the engine
    /// does not read. The engine's own finding makes the selection incomplete.
    pub fn unread_neighbour(path: String, reason: String) -> Self {
        Self {
            path,
            reason,
            changed_source: false,
            incomplete: false,
            changed: false,
            opaque: false,
        }
    }
}

/// One commit, written out to a directory of its own.
pub struct Revision {
    tree: Tree,
    root: tempfile::TempDir,
    pub snapshot: SourceSnapshot,
    /// Source paths whose content is not UTF-8. The snapshot holds the text of one
    /// only when the engine does no more than look for ids in it.
    unreadable: BTreeSet<String>,
    /// The target of each symbolic link.
    links: Links,
    /// Files without an ending that start with `#!`.
    scripts: BTreeSet<Vec<u8>>,
    /// The folder of the repository that was read.
    folder: PathBuf,
}

type Links = BTreeMap<Vec<u8>, Vec<u8>>;

impl Revision {
    /// Writes out `revision` and reads the source files under `folder` (empty
    /// for the whole repository, else ending in `/`), its `go.mod` files, and with
    /// `include_documents` its JSON and Markdown files too.
    #[implements("FR-049-AC-11")]
    #[implements("FR-049-AC-12")]
    #[implements("FR-049-AC-16")]
    #[implements("FR-049-AC-17")]
    #[implements("FR-049-AC-28")]
    pub fn read(
        repo: &Path,
        revision: &str,
        folder: &str,
        include_documents: bool,
    ) -> Result<Self> {
        let tree = list(repo, revision)?;
        let root = tempfile::tempdir()?;
        let links = materialize(repo, revision, &tree, root.path())?;
        let tree: Tree = within(tree, folder);
        let links: Links = within(links, folder);
        if !folder.is_empty() && tree.is_empty() {
            return Err(anyhow!("{revision} holds nothing under {folder}"));
        }
        let folder = PathBuf::from(folder);
        let mut scripts = BTreeSet::new();
        let mut files = BTreeMap::new();
        let mut unreadable = BTreeSet::new();
        for (name, entry) in &tree {
            let Ok(name) = std::str::from_utf8(name) else {
                continue;
            };
            let document = name.ends_with(".json") || name.ends_with(".md");
            if entry.mode == SYMLINK || entry.mode == SUBMODULE {
                continue;
            }
            let file = root.path().join(&folder).join(name);
            let script = Path::new(name).extension().is_none()
                && starts_with_shebang(&file)
                    .with_context(|| format!("reading {name} of {revision}"))?;
            if script {
                scripts.insert(name.as_bytes().to_vec());
            }
            // The engine takes the Go modules from the snapshot.
            let go_mod = Path::new(name)
                .file_name()
                .is_some_and(|file| file == "go.mod");
            if !(source_file(name) || script || go_mod || (include_documents && document)) {
                continue;
            }
            let bytes =
                std::fs::read(file).with_context(|| format!("reading {name} of {revision}"))?;
            match String::from_utf8(bytes) {
                Ok(text) => {
                    files.insert(name.to_owned(), text);
                }
                Err(error) => {
                    if covered_language(name).is_none() {
                        let text = String::from_utf8_lossy(error.as_bytes()).into_owned();
                        files.insert(name.to_owned(), text);
                    }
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
            links,
            scripts,
            folder,
        })
    }

    pub fn root(&self) -> PathBuf {
        self.root.path().join(&self.folder)
    }

    /// Whether the commit has a file, a link or a submodule of this name.
    pub fn has_entry(&self, name: &str) -> bool {
        self.tree.contains_key(name.as_bytes())
    }

    /// Whether the commit has a folder of this name at its root.
    pub fn has_folder(&self, folder: &str) -> bool {
        let prefix = format!("{folder}/");
        self.tree
            .keys()
            .any(|name| name.starts_with(prefix.as_bytes()))
    }
}

/// The entries under `folder`, named from it.
fn within<T>(entries: BTreeMap<Vec<u8>, T>, folder: &str) -> BTreeMap<Vec<u8>, T> {
    entries
        .into_iter()
        .filter_map(|(name, value)| {
            let rest = name.strip_prefix(folder.as_bytes())?.to_vec();
            Some((rest, value))
        })
        .collect()
}

fn starts_with_shebang(path: &Path) -> std::io::Result<bool> {
    let mut start = Vec::new();
    std::fs::File::open(path)?.take(2).read_to_end(&mut start)?;
    Ok(start == b"#!")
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

/// The changed source files to hand to the engine, and every path that cannot be
/// handed to it. The engine says which of the files it analysed.
pub struct Difference {
    pub analysable: Vec<String>,
    pub not_analysed: Vec<NotAnalysed>,
}

#[implements("FR-049-AC-3")]
#[implements("FR-049-AC-9")]
#[implements("FR-049-AC-10")]
#[implements("FR-049-AC-16")]
pub fn difference(base: &Revision, head: &Revision) -> Difference {
    let changed = changed(base, head);
    let mut analysable = Vec::new();
    let mut not_analysed = Vec::new();
    for name in &changed {
        let path = String::from_utf8_lossy(name).into_owned();
        let named = std::str::from_utf8(name).is_ok();
        // A file whose name is not UTF-8 is not written out, so one without an
        // ending may be a script.
        let source = source_file(&path)
            || [base, head]
                .iter()
                .any(|revision| revision.scripts.contains(*name))
            || (!named && Path::new(&path).extension().is_none());
        let entries = [base.tree.get(*name), head.tree.get(*name)];
        let is = |mode: &str| entries.iter().flatten().any(|entry| entry.mode == mode);
        // A submodule holds source whatever it is called.
        let changed_source = source
            || is(SUBMODULE)
            || [base, head]
                .iter()
                .any(|revision| link_may_hold_source(revision, name));
        let mut gap = |reason: String| {
            not_analysed.push(NotAnalysed {
                path: path.clone(),
                reason,
                changed_source,
                incomplete: changed_source,
                changed: true,
                opaque: !named || is(SYMLINK),
            });
        };
        if !named {
            gap("the name is not UTF-8".into());
        } else if is(SUBMODULE) {
            gap("a submodule".into());
        } else if is(SYMLINK) {
            gap("a symbolic link".into());
        } else if !source {
            gap(UNKNOWN_ENDING.into());
        } else if let Some(reason) = unread(&path, base, head) {
            gap(reason);
        } else {
            analysable.push(path);
        }
    }
    // An unchanged file that cannot be read may hold a test of a changed symbol.
    for (name, entry) in &head.tree {
        let path = String::from_utf8_lossy(name);
        let covered = covered_language(&path).is_some();
        if changed.contains(name) || !covered || entry.mode == SYMLINK {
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
            changed: false,
            opaque: false,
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

/// Why the analysis of a dependency move does not cover a source file it can read.
#[implements("FR-049-AC-14", "FR-049-AC-22")]
fn not_in_move(path: &str, base: &Revision, head: &Revision) -> Option<String> {
    if !path.ends_with(".rs") {
        return Some("dependency moves are analysed in Rust source only".into());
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
    let Difference {
        analysable,
        not_analysed,
    } = difference(base, head);
    let mut gaps: Vec<NotAnalysed> = not_analysed
        .into_iter()
        .filter(|gap| gap.changed)
        .filter_map(|mut gap| {
            if !gap.changed_source && !gap.opaque {
                // The move analysis reads JSON and Markdown too.
                gap.reason = unread(&gap.path, base, head)?;
            }
            Some(gap)
        })
        .collect();
    gaps.extend(analysable.into_iter().filter_map(|path| {
        let reason = not_in_move(&path, base, head)?;
        Some(NotAnalysed::changed_source(path, reason))
    }));
    gaps.sort_by(|a, b| a.path.cmp(&b.path));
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
    let path = path.to_ascii_lowercase();
    let path = Path::new(&path);
    language_of(path).is_some()
        || path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| UNREAD_SOURCE.contains(&extension))
}

/// Whether `name` is a link in `revision` that leads, or may lead, to source.
/// Only a link to a tracked file that is not source does not.
#[implements("FR-049-AC-10")]
fn link_may_hold_source(revision: &Revision, name: &[u8]) -> bool {
    if !matches!(revision.tree.get(name), Some(entry) if entry.mode == SYMLINK) {
        return false;
    }
    let target = revision
        .links
        .get(name)
        .and_then(|target| std::str::from_utf8(target).ok());
    let (Ok(name), Some(target)) = (std::str::from_utf8(name), target) else {
        return true;
    };
    let Some(path) = resolve(&revision.tree, name, target) else {
        return true;
    };
    source_file(&path)
        || revision.scripts.contains(path.as_bytes())
        || !matches!(
            revision.tree.get(path.as_bytes()),
            Some(entry) if entry.mode != SYMLINK && entry.mode != SUBMODULE
        )
}

/// Where `target`, read from the link `name`, points within the tree; `None`
/// when the names alone do not say.
fn resolve(tree: &Tree, name: &str, target: &str) -> Option<String> {
    if target.starts_with('/') || (cfg!(windows) && target.contains('\\')) {
        return None;
    }
    let mut parts: Vec<&str> = name.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                // `..` after a link leaves from where the link points.
                let here = parts.join("/");
                if matches!(tree.get(here.as_bytes()), Some(entry) if entry.mode == SYMLINK) {
                    return None;
                }
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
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
fn materialize(repo: &Path, revision: &str, tree: &Tree, root: &Path) -> Result<Links> {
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
    let written = match written {
        Ok(links) if status.success() => return Ok(links),
        written => written.map(drop),
    };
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

#[implements("FR-049-AC-15")]
fn write_tree(child: &mut Child, tree: &Tree, root: &Path) -> Result<Links> {
    let mut requests = child.stdin.take().context("git cat-file has no stdin")?;
    let mut answers = BufReader::new(child.stdout.take().context("git cat-file has no stdout")?);
    let mut links = Vec::new();
    let mut written = Vec::new();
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
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating the folder of {name}"))?;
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
            links.push((name, path, target));
            copied
        } else {
            let mut file = std::fs::File::create_new(path)
                .map_err(|error| collision(error, name, &written))?;
            written.push(name);
            std::io::copy(&mut content, &mut file)?
        };
        let mut end = [0];
        answers.read_exact(&mut end)?;
        if copied != size {
            return Err(anyhow!("git cat-file cut {name} short"));
        }
    }
    // Links go last, so that no file is written through one.
    let mut targets = Links::new();
    for (name, path, target) in links {
        link(&target, &path).map_err(|error| collision(error, name, &written))?;
        written.push(name);
        targets.insert(name.as_bytes().to_vec(), target);
    }
    Ok(targets)
}

/// Why `name` could not be written, given the entries `written` before it.
#[implements("FR-049-AC-15")]
fn collision(error: std::io::Error, name: &str, written: &[&str]) -> anyhow::Error {
    if error.kind() != std::io::ErrorKind::AlreadyExists {
        return anyhow::Error::new(error).context(format!("writing {name}"));
    }
    let lower = name.to_lowercase();
    let other = written
        .iter()
        .find(|other| other.to_lowercase() == lower)
        .copied()
        .unwrap_or("another entry");
    failure::invalid(anyhow!(
        "the tree holds {other} and {name}, which are one file on this file system"
    ))
}

/// `name` under `root`, refused when a part of it is not one plain component by
/// the path rules of the running system.
#[implements("FR-049-AC-15")]
fn inside(root: &Path, name: &str) -> Result<PathBuf> {
    if name
        .split('/')
        .any(|part| !plain_component(part) || part == ".git")
    {
        return Err(failure::invalid(anyhow!(
            "the tree holds an unsafe path: {name}"
        )));
    }
    Ok(root.join(name))
}

#[cfg(unix)]
fn link(target: &[u8], path: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(target), path)
}

/// Without a way to make links everywhere, the target's name is written instead.
#[cfg(not(unix))]
fn link(target: &[u8], path: &Path) -> std::io::Result<()> {
    std::fs::File::create_new(path)?.write_all(target)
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
        for data in ["ci.yaml", "ci.yml", "a.json", "a.csv", "a.xml"] {
            assert!(!source_file(data), "{data}");
        }
        assert!(!source_file("Makefile"));
    }

    #[test]
    #[trace("FR-049-AC-10")]
    fn the_unread_endings_are_those_fr_049_lists() {
        let spec = include_str!("../../spec/functional/FR-049-impact-subcommand.md");
        let (_, rest) = spec
            .split_once("source languages the engine does not read are")
            .expect("the list in FR-049");
        let (list, _) = rest.split_once('.').expect("the end of the list");
        let listed: BTreeSet<&str> = list.split('`').skip(1).step_by(2).collect();
        assert_eq!(listed, UNREAD_SOURCE.iter().copied().collect());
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

    #[cfg(unix)]
    #[test]
    #[trace("FR-049-AC-15")]
    fn a_backslash_or_a_colon_is_part_of_a_name() {
        let root = Path::new("/snapshot");
        for name in ["src/a\\b.rs", "c:x", "a/C:"] {
            assert_eq!(inside(root, name).unwrap(), root.join(name), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    #[trace("FR-049-AC-15")]
    fn a_name_that_windows_reads_as_more_than_one_component_is_refused() {
        let root = Path::new("C:\\snapshot");
        for name in ["a\\b", "c:x", "a/C:"] {
            assert!(inside(root, name).is_err(), "{name}");
        }
    }

    #[test]
    #[trace("FR-049-AC-15")]
    fn a_second_entry_for_one_file_is_an_error_that_names_both() {
        let taken = std::io::Error::from(std::io::ErrorKind::AlreadyExists);
        let error = collision(taken, "src/a.rs", &["src/A.rs"]).to_string();
        assert!(error.contains("src/A.rs and src/a.rs"), "{error}");
    }
}
