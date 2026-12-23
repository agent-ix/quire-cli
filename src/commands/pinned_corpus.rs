//! Read the tracked corpus from local Git objects for FR-050.
//!
//! Every entry below `spec/` is read, is outside the corpus by rule, or is
//! handed to the engine as a load diagnostic that names it.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use anyhow::Context;
use bstr::ByteSlice;
use gix_hash::ObjectId;
use gix_object::tree::{Entry, EntryKind};
use gix_object::{Find, ObjectRef, Tree};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ix_trace_rs::implements;
use quire_rs::corpus::walk::{load_documents, RepoLoad};
use quire_rs::{Diagnostic, PathTraversalReason};

use super::{failure, DOCUMENT_ROOT_DIR};

/// How many links one link may lead through before it leads nowhere.
const MAX_LINKS: usize = 40;

pub(super) struct PinnedCorpus {
    /// The documents, and a diagnostic for each input that was not read.
    pub(super) load: RepoLoad,
}

/// An absent result means the commit, its root, or its document tree could
/// not be read. Once the document tree is readable, keep all usable inputs.
#[implements("FR-050-AC-4")]
#[implements("FR-050-AC-6")]
pub(super) fn load(
    root: &Path,
    member: &str,
    revision: &str,
) -> anyhow::Result<Option<PinnedCorpus>> {
    load_from(&common_git_dir(root)?, member, revision)
}

/// [`load`] from the common Git directory of a repository.
#[implements("FR-050-AC-6", "FR-049-AC-27")]
pub(super) fn load_from(
    common: &Path,
    member: &str,
    revision: &str,
) -> anyhow::Result<Option<PinnedCorpus>> {
    let hash = object_format(common)?;
    if revision.len() != hash.len_in_hex()
        || !revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        invalid_request!(
            "member '{member}': revision '{revision}' must be a full lowercase {hash} commit object id"
        );
    }
    let id = ObjectId::from_hex(revision.as_bytes()).map_err(failure::invalid)?;
    let objects = common.join("objects");
    let Some(store) =
        gix_odb::at(objects.as_path(), hash)
            .map(Some)
            .or_else(|error| match error.kind() {
                io::ErrorKind::PermissionDenied => Err(failure::refused(error)),
                _ => Ok(None),
            })?
    else {
        return Ok(None);
    };
    let reader = ObjectReader {
        store,
        objects,
        member,
        revision,
    };
    let mut buffer = Vec::new();
    let Some(commit) = reader.find(&id, &mut buffer)? else {
        return Ok(None);
    };
    if commit.kind != gix_object::Kind::Commit {
        invalid_request!("member '{member}': revision '{revision}' does not name a commit");
    }
    let Ok(ObjectRef::Commit(commit)) = commit.decode() else {
        return Ok(None);
    };
    let Some(tree) = reader.tree(&commit.tree())? else {
        return Ok(None);
    };
    let Some(spec) = tree
        .entries
        .iter()
        .find(|entry| entry.filename.as_slice() == DOCUMENT_ROOT_DIR.as_bytes())
        .filter(|entry| entry.mode.is_tree())
    else {
        invalid_request!(
            "member '{member}': revision '{revision}' has no {DOCUMENT_ROOT_DIR}/ document tree"
        );
    };
    let Some(spec) = reader.tree(&spec.oid)? else {
        return Ok(None);
    };
    reader.walk(&tree, spec).map(Some)
}

/// Worktrees and submodules may use a Git directory pointer. Bare
/// repositories already start at their Git directory.
fn common_git_dir(root: &Path) -> anyhow::Result<PathBuf> {
    let dot_git = root.join(".git");
    let git_dir = match fs::metadata(&dot_git) {
        Ok(metadata) if metadata.is_dir() => dot_git,
        Ok(metadata) if metadata.is_file() => gix_discover::path::from_gitdir_file(&dot_git)
            .map_err(|error| {
                let permission = error
                    .downcast_any_ref::<io::Error>()
                    .is_some_and(|source| source.kind() == io::ErrorKind::PermissionDenied);
                let error = anyhow::anyhow!("{error:#}");
                if permission {
                    failure::refused(error)
                } else {
                    failure::invalid(error)
                }
            })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => root.to_path_buf(),
        Err(error) => return Err(failure::input(error.into())),
        Ok(_) => invalid_request!("--repo '{}' has an invalid .git entry", root.display()),
    };
    let head = fs::metadata(git_dir.join("HEAD"))
        .with_context(|| format!("--repo '{}' is not a Git repository", root.display()))
        .map_err(failure::input)?;
    if !head.is_file() {
        invalid_request!("--repo '{}' is not a Git repository", root.display());
    }
    match gix_discover::path::from_plain_file_relative_to_file(&git_dir.join("commondir")) {
        Some(common) => common.map_err(|error| failure::input(error.into())),
        None => Ok(git_dir),
    }
}

fn object_format(common: &Path) -> anyhow::Result<gix_hash::Kind> {
    // The object format is a property of this store, independent of user,
    // worktree, or included Git configuration.
    let config = match fs::read(common.join("config")) {
        Ok(config) => config,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(gix_hash::Kind::Sha1),
        Err(error) => return Err(failure::input(error.into())),
    };
    let config = gix_config::File::try_from(config.as_bstr()).map_err(failure::invalid)?;
    match config.raw_value("extensions.objectformat") {
        Err(_) => Ok(gix_hash::Kind::Sha1),
        Ok(format) if format.as_slice().eq_ignore_ascii_case(b"sha1") => Ok(gix_hash::Kind::Sha1),
        Ok(format) if format.as_slice().eq_ignore_ascii_case(b"sha256") => {
            Ok(gix_hash::Kind::Sha256)
        }
        Ok(format) => invalid_request!("unknown Git object format '{format}'"),
    }
}

struct ObjectReader<'a> {
    store: gix_odb::Handle,
    objects: PathBuf,
    member: &'a str,
    revision: &'a str,
}

impl ObjectReader<'_> {
    fn find<'buffer>(
        &self,
        id: &ObjectId,
        buffer: &'buffer mut Vec<u8>,
    ) -> anyhow::Result<Option<gix_object::Data<'buffer>>> {
        match self.store.try_find(id, buffer) {
            Ok(Some(data)) => Ok(data.verify_checksum(id).is_ok().then_some(data)),
            Ok(None) => {
                // The store's existence probe may see an inaccessible loose
                // object directory as missing. Preserve an explicit refusal.
                let hex = id.to_string();
                let (prefix, file) = hex.split_at(2);
                let loose = self.objects.join(prefix).join(file);
                if let Err(error) = fs::metadata(loose) {
                    if error.kind() == io::ErrorKind::PermissionDenied {
                        return Err(self.object_refusal(id, error));
                    }
                }
                Ok(None)
            }
            Err(error)
                if error
                    .downcast_any_ref::<io::Error>()
                    .is_some_and(|source| source.kind() == io::ErrorKind::PermissionDenied) =>
            {
                Err(self.object_refusal(id, error))
            }
            Err(_) => Ok(None),
        }
    }

    fn object_refusal(&self, id: &ObjectId, error: impl std::fmt::Display) -> anyhow::Error {
        failure::refused(anyhow::anyhow!(
            "member '{}' at {}: reading Git object {id}: {error:#}",
            self.member,
            self.revision
        ))
    }

    fn tree(&self, id: &ObjectId) -> anyhow::Result<Option<Tree>> {
        let mut buffer = Vec::new();
        Ok(self.find(id, &mut buffer)?.and_then(|data| {
            let ObjectRef::Tree(tree) = data.decode().ok()? else {
                return None;
            };
            Some(tree.into_owned())
        }))
    }

    /// The text of a blob, or why there is none.
    fn blob(&self, id: &ObjectId) -> anyhow::Result<Result<String, &'static str>> {
        let mut buffer = Vec::new();
        let Some(data) = self.find(id, &mut buffer)? else {
            return Ok(Err("its Git object is missing or damaged"));
        };
        if data.kind != gix_object::Kind::Blob {
            return Ok(Err("its Git object is not a blob"));
        }
        Ok(std::str::from_utf8(data.data)
            .map(str::to_owned)
            .map_err(|_| "its content is not UTF-8 text"))
    }

    #[implements("FR-050-AC-6", "FR-050-AC-7", "FR-050-AC-8", "FR-050-AC-9")]
    fn walk(&self, root: &Tree, spec: Tree) -> anyhow::Result<PinnedCorpus> {
        let spec_path = PathBuf::from(DOCUMENT_ROOT_DIR);
        let mut unread = Vec::new();
        let root_rules = self.ignore_rules(Path::new(""), root, &mut unread)?;
        let spec_rules = self.ignore_rules(&spec_path, &spec, &mut unread)?;
        let mut walked = BTreeSet::from([spec_path.clone()]);
        let mut directories = vec![Directory {
            path: spec_path,
            entries: spec.entries.into_iter(),
            rules: spec_rules,
            is_ignored: false,
        }];
        let mut files = Vec::new();
        let mut links = Vec::new();
        while let Some(directory) = directories.last_mut() {
            let Some(entry) = directory.entries.next() else {
                directories.pop();
                continue;
            };
            let parent = directory.path.clone();
            let is_parent_ignored = directory.is_ignored;
            let kind = entry.mode.kind();
            let is_blob = matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable);
            // A file of another type holds no document.
            if is_blob && !is_document(&entry.filename) {
                continue;
            }
            let name = entry.filename.to_str_lossy();
            let child = Path::new(name.as_ref());
            if child.components().any(|part| part == Component::ParentDir) {
                return Err(
                    quire_cli::safety::PathError::Traversal(Diagnostic::PathTraversal {
                        argument: "--repo".to_owned(),
                        path: parent.join(child),
                        reason: PathTraversalReason::DotDotSegment,
                    })
                    .into(),
                );
            }
            if !plain_component(&name) {
                if name != "." {
                    invalid_request!("invalid Git tree entry '{name}' in '{}'", parent.display());
                }
                continue;
            }
            if name.starts_with("{{") && name.ends_with("}}") {
                continue;
            }
            let path = parent.join(child);
            let is_tree = kind == EntryKind::Tree;
            let rule = ignore_rule(&directories, &root_rules, &path, is_tree);
            // An ignore rule does not apply to a tracked file. It only says
            // which hidden entries belong to the corpus.
            if name.starts_with('.') && (is_parent_ignored || rule != Some(Rule::Include)) {
                continue;
            }
            let is_utf8 = entry.filename.to_str().is_ok();
            match kind {
                _ if !is_utf8 => unread.push(not_read(
                    path,
                    matches!(kind, EntryKind::Tree | EntryKind::Commit),
                    "its name is not UTF-8",
                )),
                EntryKind::Tree => match self.tree(&entry.oid)? {
                    Some(tree) => {
                        let rules = self.ignore_rules(&path, &tree, &mut unread)?;
                        walked.insert(path.clone());
                        directories.push(Directory {
                            path,
                            entries: tree.entries.into_iter(),
                            rules,
                            is_ignored: is_parent_ignored || rule == Some(Rule::Exclude),
                        });
                    }
                    None => unread.push(not_read(
                        path,
                        true,
                        "its Git tree object is missing or damaged",
                    )),
                },
                EntryKind::Commit => unread.push(not_read(
                    path,
                    true,
                    "this is a submodule, whose content the commit does not hold",
                )),
                EntryKind::Link => links.push((path, entry.oid)),
                EntryKind::Blob | EntryKind::BlobExecutable => match self.blob(&entry.oid)? {
                    Ok(text) => files.push((path, text)),
                    Err(reason) => unread.push(not_read(path, false, reason)),
                },
            }
        }
        let read: BTreeSet<&Path> = files.iter().map(|(path, _)| path.as_path()).collect();
        for (path, id) in links {
            unread.extend(self.hidden_by_link(root, path, &id, &read, &walked)?);
        }
        let mut load = load_documents(files);
        load.diagnostics.extend(unread);
        Ok(PinnedCorpus { load })
    }

    /// The diagnostic for a link that hides a document or a directory. A link
    /// hides nothing when what it leads to is read under its own name.
    #[implements("FR-050-AC-7")]
    fn hidden_by_link(
        &self,
        root: &Tree,
        path: PathBuf,
        id: &ObjectId,
        read: &BTreeSet<&Path>,
        walked: &BTreeSet<PathBuf>,
    ) -> anyhow::Result<Option<Diagnostic>> {
        let target = match self.blob(id)? {
            Ok(target) => target,
            Err(reason) => return Ok(Some(not_read(path, false, reason))),
        };
        let is_named = is_document(path.as_os_str().as_encoded_bytes());
        let hidden = match self.follow(root, &path)? {
            Some((to, EntryKind::Tree | EntryKind::Commit)) => (!walked.contains(&to)).then_some((
                true,
                "a symbolic link to a directory that is not part of the document root \
                     is not followed",
            )),
            Some((to, _)) => ((is_named || is_document(to.as_os_str().as_encoded_bytes()))
                && !read.contains(to.as_path()))
            .then_some((
                false,
                "a symbolic link to a file that is not read as a document of its own is \
                 not followed",
            )),
            None => (is_named || path.extension().is_none() || is_document(target.as_bytes()))
                .then_some((
                    false,
                    "the target of this symbolic link is not in the commit",
                )),
        };
        Ok(hidden.map(|(is_directory, reason)| not_read(path, is_directory, reason)))
    }

    /// Where the link at `path` leads within the commit, and what is there.
    /// `None` when it leads out of the commit, to nothing, or in a circle.
    fn follow(&self, root: &Tree, path: &Path) -> anyhow::Result<Option<(PathBuf, EntryKind)>> {
        let mut parts: VecDeque<String> = path
            .iter()
            .filter_map(|part| part.to_str().map(str::to_owned))
            .collect();
        let mut at = PathBuf::new();
        let mut trees = vec![root.clone()];
        let mut links = 0;
        while let Some(part) = parts.pop_front() {
            match part.as_str() {
                "" | "." => continue,
                ".." => {
                    if !at.pop() {
                        return Ok(None);
                    }
                    trees.pop();
                    continue;
                }
                _ => {}
            }
            let Some(entry) = trees.last().and_then(|tree| {
                tree.entries
                    .iter()
                    .find(|entry| entry.filename.as_slice() == part.as_bytes())
            }) else {
                return Ok(None);
            };
            let (id, kind) = (entry.oid, entry.mode.kind());
            match kind {
                EntryKind::Link => {
                    links += 1;
                    let Ok(target) = self.blob(&id)? else {
                        return Ok(None);
                    };
                    if links > MAX_LINKS || target.starts_with('/') {
                        return Ok(None);
                    }
                    for part in target.split('/').rev() {
                        parts.push_front(part.to_owned());
                    }
                }
                EntryKind::Tree => {
                    let Some(tree) = self.tree(&id)? else {
                        return Ok(None);
                    };
                    at.push(&part);
                    trees.push(tree);
                }
                _ => {
                    at.push(&part);
                    let is_end = parts.iter().all(|part| matches!(part.as_str(), "" | "."));
                    return Ok(is_end.then_some((at, kind)));
                }
            }
        }
        Ok(Some((at, EntryKind::Tree)))
    }

    fn ignore_rules(
        &self,
        dir: &Path,
        tree: &Tree,
        unread: &mut Vec<Diagnostic>,
    ) -> anyhow::Result<IgnoreRules> {
        let read = |name: &str, unread: &mut Vec<Diagnostic>| -> anyhow::Result<Gitignore> {
            let mut builder = GitignoreBuilder::new(dir);
            if let Some(entry) = tree.entries.iter().find(|entry| {
                entry.filename.as_slice() == name.as_bytes()
                    && matches!(
                        entry.mode.kind(),
                        EntryKind::Blob | EntryKind::BlobExecutable
                    )
            }) {
                match self.blob(&entry.oid)? {
                    Ok(content) => {
                        for line in content.lines() {
                            // Match the tolerant worktree walk: an invalid pattern
                            // does not suppress the valid rules in the same file.
                            let _ = builder.add_line(None, line);
                        }
                    }
                    Err(reason) => unread.push(not_read(dir.join(name), false, reason)),
                }
            }
            builder.build().context("compiling tracked ignore rules")
        };
        Ok(IgnoreRules {
            ignore: read(".ignore", unread)?,
            gitignore: read(".gitignore", unread)?,
        })
    }
}

struct Directory {
    path: PathBuf,
    entries: std::vec::IntoIter<Entry>,
    rules: IgnoreRules,
    /// Whether an ignore rule matches this directory or one above it.
    is_ignored: bool,
}

struct IgnoreRules {
    ignore: Gitignore,
    gitignore: Gitignore,
}

/// What the deciding ignore rule says of a path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    Exclude,
    Include,
}

#[implements("FR-050-AC-6")]
fn ignore_rule(dirs: &[Directory], root: &IgnoreRules, path: &Path, is_tree: bool) -> Option<Rule> {
    // Only pinned rules apply. As in the worktree loader, the nearest
    // .ignore match takes precedence over any .gitignore match.
    let rules = || dirs.iter().rev().map(|dir| &dir.rules).chain([root]);
    rules()
        .map(|rules| rules.ignore.matched(path, is_tree))
        .chain(rules().map(|rules| rules.gitignore.matched(path, is_tree)))
        .find(|matched| !matched.is_none())
        .map(|matched| {
            if matched.is_ignore() {
                Rule::Exclude
            } else {
                Rule::Include
            }
        })
}

/// Whether a name has the extension of a document, in any letter case.
#[implements("FR-050-AC-9")]
fn is_document(name: &[u8]) -> bool {
    name.len()
        .checked_sub(3)
        .is_some_and(|at| name[at..].eq_ignore_ascii_case(b".md"))
}

/// An input that the engine has to name as not read.
fn not_read(path: PathBuf, is_directory: bool, reason: &str) -> Diagnostic {
    let reason = reason.to_owned();
    if is_directory {
        Diagnostic::SearchPathUnreadable { path, reason }
    } else {
        Diagnostic::DocumentUnreadable { path, reason }
    }
}

/// Whether `name` is one plain path component, neither a root nor a step.
pub(super) fn plain_component(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(part)), None) if part == OsStr::new(name)
    )
}
