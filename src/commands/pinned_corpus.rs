//! Read the tracked corpus from local Git objects for FR-050.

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

pub(super) struct PinnedCorpus {
    pub(super) load: RepoLoad,
    pub(super) partial: bool,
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
    let common = common_git_dir(root)?;
    let hash = object_format(&common)?;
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

    fn blob(&self, id: &ObjectId) -> anyhow::Result<Option<String>> {
        let mut buffer = Vec::new();
        Ok(self.find(id, &mut buffer)?.and_then(|data| {
            if data.kind != gix_object::Kind::Blob {
                return None;
            }
            std::str::from_utf8(data.data).ok().map(str::to_owned)
        }))
    }

    fn walk(&self, root: &Tree, spec: Tree) -> anyhow::Result<PinnedCorpus> {
        let spec_path = PathBuf::from(DOCUMENT_ROOT_DIR);
        let mut partial = false;
        let root_rules = self.ignore_rules(Path::new(""), root, &mut partial)?;
        let spec_rules = self.ignore_rules(&spec_path, &spec, &mut partial)?;
        let mut directories = vec![Directory {
            path: spec_path,
            entries: spec.entries.into_iter(),
            rules: spec_rules,
        }];
        let mut files = Vec::new();
        while let Some(directory) = directories.last_mut() {
            let Some(entry) = directory.entries.next() else {
                directories.pop();
                continue;
            };
            let is_tree = entry.mode.is_tree();
            let regular_file = matches!(
                entry.mode.kind(),
                EntryKind::Blob | EntryKind::BlobExecutable
            );
            if !(is_tree || regular_file && entry.filename.ends_with(b".md")) {
                continue;
            }
            let Ok(name) = entry.filename.to_str() else {
                partial = true;
                continue;
            };
            let child = Path::new(name);
            if child.components().any(|part| part == Component::ParentDir) {
                return Err(
                    quire_cli::safety::PathError::Traversal(Diagnostic::PathTraversal {
                        argument: "--repo".to_owned(),
                        path: directory.path.join(name),
                        reason: PathTraversalReason::DotDotSegment,
                    })
                    .into(),
                );
            }
            if !plain_component(name) {
                if name != "." {
                    invalid_request!(
                        "invalid Git tree entry '{name}' in '{}'",
                        directory.path.display()
                    );
                }
                continue;
            }
            if is_tree && name.starts_with("{{") && name.ends_with("}}") {
                continue;
            }
            let path = directory.path.join(child);
            if is_excluded(
                &directories,
                &root_rules,
                &path,
                is_tree,
                name.starts_with('.'),
            ) {
                continue;
            }
            if is_tree {
                if let Some(tree) = self.tree(&entry.oid)? {
                    let rules = self.ignore_rules(&path, &tree, &mut partial)?;
                    directories.push(Directory {
                        path,
                        entries: tree.entries.into_iter(),
                        rules,
                    });
                } else {
                    partial = true;
                }
            } else if let Some(text) = self.blob(&entry.oid)? {
                files.push((path, text));
            } else {
                partial = true;
            }
        }
        Ok(PinnedCorpus {
            load: load_documents(files),
            partial,
        })
    }

    fn ignore_rules(
        &self,
        dir: &Path,
        tree: &Tree,
        partial: &mut bool,
    ) -> anyhow::Result<IgnoreRules> {
        let read = |name: &str, partial: &mut bool| -> anyhow::Result<Gitignore> {
            let mut builder = GitignoreBuilder::new(dir);
            if let Some(entry) = tree.entries.iter().find(|entry| {
                entry.filename.as_slice() == name.as_bytes()
                    && matches!(
                        entry.mode.kind(),
                        EntryKind::Blob | EntryKind::BlobExecutable
                    )
            }) {
                if let Some(content) = self.blob(&entry.oid)? {
                    for line in content.lines() {
                        // Match the tolerant worktree walk: an invalid pattern
                        // does not suppress the valid rules in the same file.
                        let _ = builder.add_line(None, line);
                    }
                } else {
                    *partial = true;
                }
            }
            builder.build().context("compiling tracked ignore rules")
        };
        Ok(IgnoreRules {
            ignore: read(".ignore", partial)?,
            gitignore: read(".gitignore", partial)?,
        })
    }
}

struct Directory {
    path: PathBuf,
    entries: std::vec::IntoIter<Entry>,
    rules: IgnoreRules,
}

struct IgnoreRules {
    ignore: Gitignore,
    gitignore: Gitignore,
}

#[implements("FR-050-AC-6")]
fn is_excluded(
    dirs: &[Directory],
    root: &IgnoreRules,
    path: &Path,
    is_tree: bool,
    hidden: bool,
) -> bool {
    // Only pinned rules apply. As in the worktree loader, the nearest
    // .ignore match takes precedence over any .gitignore match.
    let rules = || dirs.iter().rev().map(|dir| &dir.rules).chain([root]);
    rules()
        .map(|rules| rules.ignore.matched(path, is_tree))
        .chain(rules().map(|rules| rules.gitignore.matched(path, is_tree)))
        .find(|matched| !matched.is_none())
        .map_or(hidden, |matched| matched.is_ignore())
}

/// Whether `name` is one plain path component, neither a root nor a step.
pub(super) fn plain_component(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(part)), None) if part == OsStr::new(name)
    )
}
