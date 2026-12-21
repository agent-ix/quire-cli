//! FR-050 path-query input, execution, and report rendering.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::{self, Read};
use std::path::PathBuf;

use ix_trace_rs::implements;
use quire_cli::safety;
use quire_rs::path_query::{
    query_paths, Coverage, Occurrence, PathHop, PathQueryCorpus, PathQueryModules,
    PathQueryReport, PathQueryRequest, QueryMember, ReportStatus, SnapshotMember,
};
use quire_rs::{CorpusMember, Spec};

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
    let module_roots = super::validate_module_roots(&args.module)?;
    let repos = validate_repos(&args.repo)?;
    let request = read_request(input)?;
    check_mappings(request.members(), &repos)?;
    let registry = super::load_relation_module_roots(ctx, module_roots)?;
    super::require_complete_model(&registry)?;
    let (spec, snapshots) = read_corpus(request.members(), &repos)?;
    let corpus = spec
        .as_ref()
        .map(|spec| PathQueryCorpus::from_spec(spec, &registry, &snapshots))
        .transpose()?;
    let modules = PathQueryModules::from_registry(&registry);
    let report = query_paths(corpus.as_ref(), &modules, &request)?;
    if args.json {
        let payload = ix_cli_kit::json::encode(&report, ctx.pretty)?;
        primary_line!("{payload}");
    } else {
        let payload = render_human(&report)?;
        primary!("{payload}");
    }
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
fn check_mappings(members: &[QueryMember], repos: &BTreeMap<String, PathBuf>) -> anyhow::Result<()> {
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
            if source.partial {
                Coverage::Partial
            } else {
                Coverage::Complete
            }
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
    writeln!(text, "Result {} ({} paths)", report.status, report.paths.len())?;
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
    write!(text, "{} {} -> {} via ", hop.step, hop.direction, hop.reached)?;
    write_occurrence(text, &hop.occurrence)
}

fn write_occurrence(text: &mut String, occurrence: &Occurrence) -> std::fmt::Result {
    write!(
        text,
        "{}@{} {} bytes {}..{}",
        occurrence.repo,
        occurrence.revision,
        occurrence.path,
        occurrence.span[0],
        occurrence.span[1]
    )
}
