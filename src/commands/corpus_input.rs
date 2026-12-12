//! The `--repo <ORG/REPO>=<DIR>` corpus input shared by `relations` and
//! `validate --okf` (FR-030).
//!
//! Each occurrence names a member identity and its repository root. The
//! members load as one corpus (quire-rs FR-085); a member's document root is
//! `<DIR>/spec` and its reference root is `<DIR>`, the same pair
//! `validate --okf --scope` derives. Under [`Layout::Vault`]
//! (`validate --okf --vault`, FR-014 §D) the document root is `<DIR>` itself
//! and only its typed notes are documents.

use std::path::{Path, PathBuf};

use anyhow::Context;
use ix_trace_rs::implements;
use quire_cli::safety;
use quire_rs::corpus::walk::{load_repo, RepoLoad};
use quire_rs::{CorpusMember, Diagnostic, Spec};

/// Where a member's documents sit and which of its files are documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// The documents are under `<DIR>/spec`, and every markdown file there
    /// with a frontmatter block is one.
    #[default]
    Spec,
    /// `<DIR>` is a vault of notes in any folders: a note whose frontmatter
    /// has a `type` or an `id` key is a document wherever it sits, and a note
    /// with neither is prose and skipped (FR-014 §D).
    Vault,
}

impl Layout {
    /// The document root of a member whose repository root is `root`.
    pub fn document_root(self, root: &Path) -> anyhow::Result<PathBuf> {
        match self {
            Self::Spec => super::spec_root_of(root),
            Self::Vault => Ok(root.to_path_buf()),
        }
    }

    /// Walk `document_root` and keep the files this layout counts as
    /// documents.
    pub fn load(self, document_root: &Path) -> RepoLoad {
        let load = load_repo(document_root);
        match self {
            Self::Spec => load,
            Self::Vault => vault_notes(load),
        }
    }
}

/// The documents of a vault walk: notes whose frontmatter declares `type` or
/// `id`. A note with no frontmatter, or with frontmatter holding neither key,
/// is prose: it is dropped with no finding. A note with an `id` but no `type`
/// stays, because an id is how other notes cite it, so the base concept
/// contract refuses it rather than letting it vanish; so does a `type` that
/// is empty or not a string. A frontmatter block that is not a YAML mapping
/// keeps its warning, since its author meant a frontmatter block.
#[implements("FR-014-AC-18")]
pub fn vault_notes(mut load: RepoLoad) -> RepoLoad {
    load.documents.retain(|doc| {
        doc.frontmatter()
            .is_some_and(|fm| fm.contains_key("type") || fm.contains_key("id"))
    });
    load.diagnostics.retain(|diag| {
        !matches!(
            diag,
            Diagnostic::DocumentWithoutFrontmatter {
                malformed: false,
                ..
            }
        )
    });
    load
}

/// One parsed `--repo` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoArg {
    /// The declared `<org>/<repo>` identity.
    pub identity: String,
    /// The repository root as given.
    pub dir: String,
}

impl RepoArg {
    /// Check the root path without loading corpus documents.
    pub(super) fn validate_root(&self) -> anyhow::Result<PathBuf> {
        safety::validate_dir_path("--repo", &self.dir)
            .with_context(|| format!("validating --repo '{}={}'", self.identity, self.dir))
    }
}

/// clap value parser for `<ORG/REPO>=<DIR>`; the error names the value.
pub fn parse_repo(raw: &str) -> Result<RepoArg, String> {
    let bad = || format!("'{raw}' is not <ORG/REPO>=<DIR>");
    let (identity, dir) = raw.split_once('=').ok_or_else(bad)?;
    let mut parts = identity.split('/');
    let (Some(org), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(bad());
    };
    if org.is_empty() || repo.is_empty() || dir.is_empty() {
        return Err(bad());
    }
    Ok(RepoArg {
        identity: identity.to_string(),
        dir: dir.to_string(),
    })
}

/// A loaded member: where its documents and references resolve.
pub struct Member {
    /// The repository root (reference root, and the root report paths are
    /// relative to).
    pub root: PathBuf,
    /// The document root, `<root>/spec`.
    pub document_root: PathBuf,
    /// The documents loaded from `document_root`, kept so a command that
    /// needs a per-member view walks them once.
    pub load: RepoLoad,
}

/// The members of a corpus and the corpus built from them.
pub struct Corpus {
    pub members: Vec<Member>,
    pub spec: Spec,
}

impl Corpus {
    /// A corpus of one member with no identity: `--scope <DIR>`.
    pub fn from_scope(scope: &Path) -> anyhow::Result<Self> {
        Self::load(vec![(None, scope.to_path_buf())], Layout::Spec)
    }

    /// A corpus of the `--repo` members, in flag order. Each root passes path
    /// safety before anything is read from it.
    pub fn from_repos(repos: &[RepoArg]) -> anyhow::Result<Self> {
        Self::from_repos_in(repos, Layout::Spec)
    }

    /// [`Corpus::from_repos`] with each member read under `layout`.
    pub fn from_repos_in(repos: &[RepoArg], layout: Layout) -> anyhow::Result<Self> {
        let mut roots = Vec::with_capacity(repos.len());
        for repo in repos {
            let root = repo.validate_root()?;
            roots.push((Some(repo.identity.clone()), root));
        }
        Self::load(roots, layout)
    }

    /// Load one named repository from its preflighted canonical root.
    pub(super) fn from_validated_repo(repo: &RepoArg, root: &Path) -> anyhow::Result<Self> {
        Self::load(
            vec![(Some(repo.identity.clone()), root.to_path_buf())],
            Layout::Spec,
        )
    }

    fn load(roots: Vec<(Option<String>, PathBuf)>, layout: Layout) -> anyhow::Result<Self> {
        let mut members = Vec::with_capacity(roots.len());
        let mut loaded = Vec::with_capacity(roots.len());
        for (identity, root) in roots {
            let named = identity.as_deref().unwrap_or("--scope");
            let document_root = layout
                .document_root(&root)
                .with_context(|| format!("member '{named}'"))?;
            let document_root =
                safety::validate_dir_path("document root", &document_root.display().to_string())
                    .with_context(|| format!("validating document root of member '{named}'"))?;
            let load = layout.load(&document_root);
            loaded.push(CorpusMember {
                identity: identity.clone(),
                load: load.clone(),
            });
            members.push(Member {
                root,
                document_root,
                load,
            });
        }
        let spec = Spec::from_members(loaded).map_err(|e| invalid_error!("{e}"))?;
        Ok(Self { members, spec })
    }

    /// One member's documents as a one-member spec, from the load already made.
    pub fn member_spec(member: &Member) -> Spec {
        Spec::from_repo(member.load.clone())
    }

    /// The `(document_root, reference_root)` pair of each member, in order.
    pub fn root_pairs(&self) -> Vec<(&Path, &Path)> {
        self.members
            .iter()
            .map(|m| (m.document_root.as_path(), m.root.as_path()))
            .collect()
    }
}
