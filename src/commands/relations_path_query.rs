//! FR-050 path-query input, execution, and report rendering.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use anyhow::Context;
use ix_trace_rs::implements;
use quire_cli::safety;
use quire_rs::path_query::{
    query_paths, Coverage, Occurrence, PathHop, PathQueryCorpus, PathQueryModules, PathQueryReport,
    PathQueryRequest, QueryMember, ReportStatus, SnapshotMember,
};
use quire_rs::semantic::contract::DataSchemaForm;
use quire_rs::semantic::embedded::MODULE_SCHEMA_BASE;
use quire_rs::semantic::module_schema_documents;
use quire_rs::{CorpusMember, Diagnostic, PathTraversalReason, Spec};
use serde_json::Value;

use super::corpus_input::RepoArg;
use super::relations::Args;
use super::{failure, pinned_corpus, Ctx};

#[implements("FR-050-AC-1")]
#[implements("FR-050-AC-3")]
#[implements("FR-050-AC-5")]
pub(super) fn run(ctx: &Ctx, input: &str, args: &Args) -> anyhow::Result<()> {
    if ctx.pretty && !args.json {
        invalid_request!("--path-query --pretty requires --json");
    }
    if args.module.is_empty() {
        invalid_request!("--path-query requires at least one --module");
    }
    let input = if input == "-" {
        None
    } else {
        Some(safety::validate_input_path("--path-query", input)?)
    };
    let mut module_roots = super::validate_module_roots(&args.module)?;
    let repos = validate_repos(&args.repo)?;
    for root in &module_roots {
        validate_module_symlinks(root)?;
    }
    for root in &module_roots {
        validate_module_contents(root)?;
    }
    let request = read_request(input)?;
    check_mappings(request.members(), &repos)?;
    let explicit_count = module_roots.len();
    super::add_declared_module_providers(&mut module_roots).map_err(failure::invalid)?;
    for root in module_roots.iter().skip(explicit_count) {
        let root = root
            .canonicalize()
            .with_context(|| format!("resolving module '{}'", root.display()))
            .map_err(failure::input)?;
        validate_module_symlinks(&root)?;
        validate_module_contents(&root)?;
    }
    let registry = super::load_module_set_roots(ctx, &module_roots)?;
    if let Some(problem) = registry.failures().first() {
        invalid_request!(
            "module load failed: {} ({})",
            problem.reason,
            problem.path.display()
        );
    }
    let (spec, snapshots) = read_corpus(request.members(), &repos)?;
    let corpus = spec
        .as_ref()
        .map(|spec| PathQueryCorpus::from_spec(spec, &registry, &snapshots))
        .transpose()?;
    let modules = PathQueryModules::from_registry(&registry);
    let report = query_paths(corpus.as_ref(), &modules, &request)?;
    let payload = if args.json {
        let mut json = ix_cli_kit::json::encode(&report, ctx.pretty)?;
        json.push('\n');
        json
    } else {
        render_human(&report)?
    };
    ix_cli_kit::streams::write_primary_stdout(payload.as_bytes())?;
    if args.strict && report.status == ReportStatus::Partial {
        return Err(failure::ReportedPartial.into());
    }
    Ok(())
}

#[implements("FR-006-AC-6")]
#[implements("FR-050-AC-1")]
#[implements("FR-050-AC-4")]
fn read_request(path: Option<PathBuf>) -> anyhow::Result<PathQueryRequest> {
    let bytes = match path {
        Some(path) => std::fs::read(path),
        None => {
            let mut bytes = Vec::new();
            io::stdin().lock().read_to_end(&mut bytes).map(|_| bytes)
        }
    }
    .map_err(|error| failure::input(error.into()))?;
    Ok(PathQueryRequest::from_json(&bytes)?)
}

/// Check every link using directory entries and canonical paths. Only actual
/// directories enter the walk. The resolver handles module content reads.
#[implements("FR-005-AC-4")]
#[implements("FR-050-AC-4")]
fn validate_module_symlinks(root: &Path) -> anyhow::Result<()> {
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        let directory_error = |error| module_input_error(&directory, error);
        let mut entries = std::fs::read_dir(&directory)
            .map_err(directory_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(directory_error)?;
        entries.sort_unstable_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|error| module_input_error(&path, error))?;
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_symlink() {
                let target = path
                    .canonicalize()
                    .map_err(|error| module_input_error(&path, error))?;
                if !target.starts_with(root) {
                    let relative = path.strip_prefix(root).unwrap_or(&path);
                    return Err(module_path_refusal(
                        relative,
                        PathTraversalReason::SymlinkEscape,
                    ));
                }
            }
        }
    }
    Ok(())
}

#[implements("FR-050-AC-4")]
fn validate_module_contents(root: &Path) -> anyhow::Result<()> {
    let Some(bytes) = read_module_file(root, Path::new("manifest.yaml"))? else {
        return Ok(());
    };
    let Ok(manifest) = quire_rs::loader::manifest::parse_manifest(&bytes) else {
        // The registry reports malformed declarations with their module context.
        return Ok(());
    };
    let imports: Vec<_> = manifest
        .semantic
        .as_ref()
        .and_then(|semantic| semantic.get("imports"))
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|imports| imports.keys().map(String::as_str))
        .collect();
    for archetype in manifest.all_archetypes() {
        if let Some(path) = &archetype.frontmatter_schema_ref {
            check_module_schema_file(root, path, SchemaKind::Frontmatter)?;
        }
        if manifest.semantic.is_some() {
            if let Some(DataSchemaForm::Reference(reference)) = archetype
                .data_schema
                .as_ref()
                .map(quire_rs::semantic::reference_form)
            {
                check_module_schema_file(
                    root,
                    Path::new(&reference.schema),
                    SchemaKind::Semantic(&imports),
                )?;
            }
            if let Some(schema) = archetype
                .record_validation
                .as_ref()
                .and_then(|value| value.get("schema"))
                .and_then(serde_json::Value::as_str)
            {
                check_module_schema_file(root, Path::new(schema), SchemaKind::Semantic(&imports))?;
            }
        }
    }
    Ok(())
}

fn module_input_error(path: &Path, error: io::Error) -> anyhow::Error {
    failure::input(
        anyhow::Error::new(error).context(format!("reading --module '{}'", path.display())),
    )
}

fn module_path_refusal(path: &Path, reason: PathTraversalReason) -> anyhow::Error {
    safety::PathError::Traversal(Diagnostic::PathTraversal {
        argument: "--module".to_owned(),
        path: path.to_path_buf(),
        reason,
    })
    .into()
}

enum SchemaKind<'a> {
    Frontmatter,
    Semantic(&'a [&'a str]),
}

/// Use the engine's offline schema walk with a reader that retains typed I/O
/// errors. The registry supplies diagnostics for schema and reference errors.
#[implements("FR-050-AC-4")]
fn check_module_schema_file(
    root: &Path,
    relative: &Path,
    kind: SchemaKind<'_>,
) -> anyhow::Result<()> {
    let Some(bytes) = read_module_file(root, relative)? else {
        return Ok(());
    };
    let (schema_bytes, packages) = match kind {
        SchemaKind::Frontmatter => (
            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
            &[][..],
        ),
        SchemaKind::Semantic(packages) => (bytes.as_slice(), packages),
    };
    let Ok(schema) = serde_json::from_slice::<Value>(schema_bytes) else {
        return Ok(());
    };
    if matches!(kind, SchemaKind::Semantic(_))
        && schema.get("$schema").and_then(Value::as_str)
            != Some("https://json-schema.org/draft/2020-12/schema")
    {
        return Ok(());
    }
    let module_base = schema
        .get("$id")
        .and_then(Value::as_str)
        .and_then(|id| id.rfind('/').map(|slash| &id[..=slash]))
        .unwrap_or_default();
    let imports: Vec<_> = packages
        .iter()
        .map(|package| format!("{MODULE_SCHEMA_BASE}{package}/"))
        .filter(|base| !module_base.starts_with(base.as_str()))
        .collect();
    let directory = relative.parent().unwrap_or_else(|| Path::new(""));
    let input_failure = OnceCell::new();
    let siblings = |url: &str| {
        // Imported schemas are resolved by their provider module. Passing an
        // empty base to the walker supplies the whole URL to this callback,
        // so it can distinguish those imports before opening local files.
        if imports.iter().any(|base| url.starts_with(base.as_str())) {
            return Some(Ok(Value::Bool(true)));
        }
        let name = url.strip_prefix(module_base)?;
        match read_module_file(root, &directory.join(name)) {
            Ok(Some(bytes)) => {
                Some(serde_json::from_slice(&bytes).map_err(|error| error.to_string()))
            }
            Ok(None) => None,
            Err(error) => {
                let message = error.to_string();
                let _ = input_failure.set(error);
                Some(Err(message))
            }
        }
    };
    let _ = module_schema_documents(&schema, &siblings, "");
    input_failure.into_inner().map_or(Ok(()), Err)
}

fn read_module_file(root: &Path, relative: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    if relative
        .components()
        .any(|part| part == Component::ParentDir)
    {
        return Err(module_path_refusal(
            relative,
            PathTraversalReason::DotDotSegment,
        ));
    }
    if relative.has_root() || matches!(relative.components().next(), Some(Component::Prefix(_))) {
        return Err(module_path_refusal(
            relative,
            PathTraversalReason::EscapesModuleRoot,
        ));
    }
    let path = root.join(relative);
    let canonical = match path.canonicalize() {
        Ok(canonical) => canonical,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(module_input_error(&path, error)),
    };
    let Ok(below) = canonical.strip_prefix(root) else {
        return Err(module_path_refusal(
            relative,
            PathTraversalReason::SymlinkEscape,
        ));
    };
    if !std::fs::metadata(&canonical)
        .map_err(|error| module_input_error(&path, error))?
        .is_file()
    {
        return Err(safety::PathError::NotAFile(path.display().to_string()).into());
    }
    read_below(root, below)
        .map(Some)
        .map_err(|error| module_input_error(&path, error))
}

/// Open `below` through a handle on the module root that no path leads out of,
/// so that a file which has become a link since it was judged gives nothing
/// outside.
#[implements("FR-005-AC-9")]
fn read_below(root: &Path, below: &Path) -> io::Result<Vec<u8>> {
    let root = cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
    let mut options = cap_std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        // So that a pipe swapped in for the file does not hold the query.
        options.custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32);
    }
    let mut file = root.open_with(below, &options)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[implements("FR-050-AC-4")]
fn validate_repos(repos: &[RepoArg]) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let mut roots = BTreeMap::new();
    for repo in repos {
        let identity = repo.identity.to_ascii_lowercase();
        match roots.entry(identity) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(repo.validate_root()?);
            }
            std::collections::btree_map::Entry::Occupied(entry) => {
                invalid_request!("duplicate --repo mapping for '{}'", entry.key());
            }
        }
    }
    Ok(roots)
}

#[implements("FR-050-AC-4")]
fn check_mappings(
    members: &[QueryMember],
    repos: &BTreeMap<String, PathBuf>,
) -> anyhow::Result<()> {
    for repo in repos.keys() {
        let Some(member) = members.iter().find(|member| member.repo == *repo) else {
            invalid_request!("--repo mapping for '{repo}' is outside the path query's members");
        };
        if member.coverage == Coverage::Unavailable {
            invalid_request!("unavailable member '{repo}' must have no --repo mapping");
        }
    }
    for member in members {
        if member.coverage != Coverage::Unavailable && !repos.contains_key(&member.repo) {
            invalid_request!("missing --repo mapping for '{}'", member.repo);
        }
    }
    Ok(())
}

#[implements("FR-050-AC-6")]
fn read_corpus(
    members: &[QueryMember],
    repos: &BTreeMap<String, PathBuf>,
) -> anyhow::Result<(Option<Spec>, Vec<SnapshotMember>)> {
    let mut loaded = Vec::new();
    let mut snapshots = Vec::with_capacity(members.len());
    let mut members: Vec<_> = members.iter().collect();
    members.sort_unstable_by_key(|member| &member.repo);
    for member in members {
        let source = match repos.get(&member.repo) {
            Some(root) => pinned_corpus::load(root, &member.repo, &member.revision)?,
            None => None,
        };
        let coverage = if let Some(source) = source {
            loaded.push(CorpusMember {
                identity: Some(member.repo.clone()),
                load: source.load,
            });
            // The engine lowers this to partial for each input that the load
            // names as not read, and names its path.
            Coverage::Complete
        } else {
            Coverage::Unavailable
        };
        snapshots.push(SnapshotMember {
            repo: member.repo.clone(),
            revision: member.revision.clone(),
            coverage,
        });
    }
    let spec = if loaded.is_empty() {
        None
    } else {
        Some(Spec::from_members(loaded).map_err(failure::invalid)?)
    };
    Ok((spec, snapshots))
}

#[implements("FR-050-AC-2")]
fn render_human(report: &PathQueryReport) -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    writeln!(text, "Policy {}", report.policy)?;
    writeln!(text, "Scope {}", report.scope)?;
    writeln!(text, "As of {}", report.as_of)?;
    for member in &report.members {
        writeln!(
            text,
            "Member {}@{} ({})",
            member.repo, member.revision, member.coverage
        )?;
    }
    writeln!(
        text,
        "Limits max_depth={} max_paths={} max_work={}",
        report.limits.max_depth, report.limits.max_paths, report.limits.max_work
    )?;
    writeln!(
        text,
        "Result {} (paths={})",
        report.status,
        report.paths.len()
    )?;
    for path in &report.paths {
        writeln!(text, "Path {}", path.root)?;
        for hop in &path.hops {
            write!(text, "  ")?;
            write_hop(&mut text, hop)?;
            writeln!(text)?;
        }
        for record in &path.evidence {
            writeln!(
                text,
                "  Evidence {} {} {}@{} outcome={}",
                record.kind,
                record.key.producer,
                record.key.record_id,
                record.key.record_revision,
                record.outcome
            )?;
        }
    }
    for gap in &report.gaps {
        write!(text, "Gap {}", gap.code)?;
        if let Some(repo) = &gap.repo {
            write!(text, " repo={repo}")?;
        }
        if let Some(step) = &gap.step {
            write!(text, " step={step}")?;
        }
        if let Some(occurrence) = &gap.occurrence {
            write!(text, " source=")?;
            write_occurrence(&mut text, occurrence)?;
        }
        if let Some(reference) = &gap.reference {
            write!(text, " reference={reference}")?;
        }
        if let Some(path) = &gap.path {
            write!(text, " path={}", path.root)?;
            for hop in &path.hops {
                write!(text, " [")?;
                write_hop(&mut text, hop)?;
                write!(text, "]")?;
            }
        }
        if let Some(record) = &gap.evidence_ref {
            write!(
                text,
                " evidence={} {}@{}",
                record.producer, record.record_id, record.record_revision
            )?;
        }
        writeln!(text)?;
    }
    if let Some((first, remaining)) = report.truncation.split_first() {
        write!(text, "Truncation {first}")?;
        for bound in remaining {
            write!(text, ", {bound}")?;
        }
        writeln!(text)?;
    }
    Ok(text)
}

fn write_hop(text: &mut String, hop: &PathHop) -> std::fmt::Result {
    write!(
        text,
        "{} {} -> {} via ",
        hop.step, hop.direction, hop.reached
    )?;
    write_occurrence(text, &hop.occurrence)
}

fn write_occurrence(text: &mut String, occurrence: &Occurrence) -> std::fmt::Result {
    write!(
        text,
        "{}@{} {} bytes {}..{} family={}",
        occurrence.repo,
        occurrence.revision,
        occurrence.path,
        occurrence.span[0],
        occurrence.span[1],
        occurrence.family
    )
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};

    use ix_trace_rs::trace;

    use super::read_module_file;

    #[trace("FR-005-AC-9")]
    #[test]
    fn a_module_file_that_becomes_a_link_while_read_gives_nothing_outside() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("mod");
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        std::fs::write(dir.path().join("secret.json"), "secret").unwrap();
        let file = root.join("schema.json");
        std::fs::write(&file, "inside").unwrap();
        let staged = root.join("staged");
        let stop = AtomicBool::new(false);
        let shown = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    symlink("../secret.json", &staged).unwrap();
                    std::fs::rename(&staged, &file).unwrap();
                    std::fs::write(&staged, "inside").unwrap();
                    std::fs::rename(&staged, &file).unwrap();
                }
            });
            let shown = (0..20_000).any(|_| {
                let read = read_module_file(&root, Path::new("schema.json"));
                matches!(read, Ok(Some(bytes)) if bytes == b"secret")
            });
            stop.store(true, Ordering::Relaxed);
            shown
        });
        assert!(!shown, "a read returned the content of a file outside");
    }
}
