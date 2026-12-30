//! `quire validate <DOC.md|GLOB|->... [--scope <DIR>] [--module <PATH>] [--archetype <NAME>] [--strict]`
//!
//! Markdown-only structural validation: surfaces
//! `quire_rs::validate_document_in_registry` (upstream FR-032-AC-11..13) —
//! composed validation of the `type` archetype AND the frontmatter `object:`
//! archetype: `body_extraction` asserts + frontmatter-schema + per-level
//! heading uniqueness over an authored document. The context/data mode was
//! removed with the render retirement (FR-004 CR note, 2026-06-04); no
//! backward-compatibility layer.
//!
//! The engine result carries `errors` (exit-failing) and `warnings`
//! (advisory — today only the unknown-`object:` case). Both are surfaced on
//! stderr; warnings are clearly marked (`warning:` prefix / distinct JSON
//! `severity`). Exit 0 on success; exit 3 on any error, or — with `--strict`
//! — on any warning too. NEVER writes stdout. All validation logic lives in
//! quire-rs (StR-004 thin boundary).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Parser;
use glob::glob;

use ix_trace_rs::implements;
use quire_cli::io;
use quire_cli::safety;
use quire_rs::{
    BundlePosture, BundleReport, Diagnostic, Registry, ValidationReason, ValidationResult,
};

use super::Ctx;

#[derive(Parser, Debug)]
#[implements("FR-030-AC-23")]
#[implements("FR-014-AC-7")]
pub struct Args {
    /// Markdown document path, glob, or `-` for stdin. Relative paths and
    /// globs are resolved from the current directory unless --scope is given.
    /// With --okf, an optional bundle directory; omitted, the bundle root is
    /// `<scope>/spec` (not --scope itself).
    #[arg(value_name = "DOC_OR_GLOB", required_unless_present = "okf")]
    pub documents: Vec<String>,

    /// Path to an exact module directory (containing `manifest.yaml`).
    /// Repeatable: the roots are used in the order given and REPLACE the
    /// scoped discovery described under --scope rather than adding to it, so
    /// neither IX_FILAMENT_MODULES_PATH nor the default install root is
    /// consulted when any --module is given.
    #[arg(long, value_name = "PATH")]
    pub module: Vec<String>,

    /// Directory that bounds relative document globs and repo-local module
    /// discovery. Scoped mode also searches the default install root
    /// (~/.ix/filament/modules) and the IX_FILAMENT_MODULES_PATH /
    /// IX_SCHEMA_PATH env vars; when nothing is found it lazy-installs the
    /// default module set via `quoin module ensure-defaults`.
    #[arg(long, value_name = "DIR", conflicts_with = "repo")]
    pub scope: Option<String>,

    /// Override the archetype resolved from the document frontmatter
    /// `type`.
    #[arg(long, value_name = "NAME")]
    pub archetype: Option<String>,

    /// Validate a directory as an OKF bundle under the permissive posture:
    /// `type` is still required, but unknown types, broken `ix://` links,
    /// and `index.md` completeness gaps are warnings, not errors. Operates
    /// on the positional bundle directory; with none given the bundle root
    /// is `<scope>/spec`, and a scope with no spec/ is an error rather than a
    /// silent repository-wide crawl.
    #[arg(long)]
    pub okf: bool,

    /// With --okf, a corpus member `<ORG/REPO>=<DIR>`, repeatable. The members
    /// load as one corpus (quire-rs FR-085), so an edge into a sibling
    /// repository resolves, and each member's documents are validated against
    /// it with the roots `(<DIR>/spec, <DIR>)`, or `(<DIR>, <DIR>)` under
    /// --vault. Each finding names its member.
    /// Not accepted with --scope or a positional bundle directory. Without
    /// --module, ambient module discovery is bounded by the first --repo
    /// member only, so --repo order decides which modules load.
    #[arg(
        long,
        value_name = "ORG/REPO=DIR",
        value_parser = super::corpus_input::parse_repo,
        requires = "okf",
        conflicts_with = "documents"
    )]
    pub repo: Vec<super::corpus_input::RepoArg>,

    /// With --okf, read each bundle as a vault of notes (FR-014 §D): the
    /// positional directory, --scope, or each --repo DIR itself is the
    /// document root, not its spec/ folder; a note whose frontmatter has a
    /// `type` or an `id` is validated wherever it sits, and a note with
    /// neither is prose and skipped with no finding. Bare ids resolve across the notes of a
    /// vault as across any bundle.
    #[arg(long, requires = "okf")]
    pub vault: bool,

    /// Treat advisory warnings as failures: with --strict, any warning
    /// (for example the unknown-`object:` case from composed type+object
    /// validation, FR-032-AC-12) makes `validate` exit 3. Warnings are
    /// always printed; --strict only changes the exit code. With --okf it
    /// runs the bundle under the Strict posture and exits 3 on any finding.
    #[arg(long)]
    pub strict: bool,

    /// Print a requirement-grammar summary after validation: documents
    /// scanned, how many are grammar-clean (doc-level conformance), and a
    /// per-check finding histogram covering **every** grammar in the active
    /// bundle. Advisory — never changes the exit code. Findings are also
    /// printed inline as warnings regardless.
    #[arg(long)]
    pub summary: bool,

    /// Override a grammar check's severity: `--severity <grammar>:<check>=<level>`
    /// where level is `off`, `warning` or `error` (FR-048). Repeatable, and
    /// takes precedence over a module's `grammar_severity` entry for the same
    /// key. `off` suppresses the check entirely — no warning, no error, and no
    /// row in the `--summary` histogram. A malformed entry is rejected before
    /// any document is read.
    #[arg(long = "severity", value_name = "GRAMMAR:CHECK=LEVEL")]
    pub severity: Vec<String>,
}

/// The `<grammar>:<check>` key inside a grammar warning message
/// (`[<grammar>:<check>] …`), or `None` for a non-grammar warning.
///
/// Generic since FR-047 added a second grammar: this previously matched a
/// hardcoded `[ears:` prefix, so `ac` findings were silently absent from the
/// histogram. The key is returned whole so two grammars declaring the
/// same check name stay distinguishable.
fn grammar_check_name(message: &str) -> Option<&str> {
    let rest = message.strip_prefix('[')?;
    let end = rest.find(']')?;
    let key = &rest[..end];
    // A grammar key is exactly `<grammar>:<check>`, both non-empty. Anything
    // else is an ordinary bracketed diagnostic from another layer.
    let (grammar, check) = key.split_once(':')?;
    (!grammar.is_empty()
        && !check.is_empty()
        && !grammar.contains(char::is_whitespace)
        && !check.contains(char::is_whitespace))
    .then_some(key)
}

/// Merge the repeatable `--severity <grammar>:<check>=<level>` entries over the
/// module-declared `grammar_severity` map (FR-048). Returns the registry
/// unchanged when no entry is given, so the common path allocates nothing.
///
/// `pub(crate)`: `coverage` layers its severity pack through the identical
/// call (FR-017-AC-13, #53), so the two surfaces cannot drift on parsing,
/// precedence or the reject-before-read behavior.
pub(crate) fn apply_severity_overrides(
    registry: &Registry,
    entries: &[String],
) -> anyhow::Result<Registry> {
    if entries.is_empty() {
        return Ok(registry.clone());
    }
    let merged = quire_rs::grammar::merge_severity_overrides(
        registry.grammar_severity(),
        entries.iter().map(String::as_str),
    )
    .map_err(|e| invalid_error!("{e}"))?;
    Ok(registry.with_grammar_severity(merged))
}

#[implements("FR-004-AC-1")]
#[implements("FR-004-AC-10")]
#[implements("FR-004-AC-11")]
#[implements("FR-004-AC-12")]
#[implements("FR-004-AC-14")]
#[implements("FR-004-AC-15")]
#[implements("FR-004-AC-19")]
#[implements("FR-004-AC-2")]
#[implements("FR-004-AC-20")]
#[implements("FR-004-AC-21")]
#[implements("FR-004-AC-22")]
#[implements("FR-004-AC-23")]
#[implements("FR-004-AC-3")]
#[implements("FR-004-AC-4")]
#[implements("FR-004-AC-5")]
#[implements("FR-004-AC-6")]
#[implements("FR-004-AC-7")]
#[implements("FR-004-AC-8")]
#[implements("FR-005-AC-7")]
#[implements("FR-007-AC-3")]
#[implements("FR-010-AC-1")]
#[implements("FR-010-AC-2")]
#[implements("FR-010-AC-3")]
#[implements("FR-010-AC-4")]
#[implements("FR-010-AC-5")]
#[implements("FR-018-AC-5")]
#[implements("FR-004-AC-9")]
pub fn run(ctx: &Ctx, args: Args) -> anyhow::Result<()> {
    run_with(ctx, args, Source::Files)
}

/// Where the validated text comes from.
pub(crate) enum Source<'a> {
    /// Read the documents named by the arguments.
    Files,
    /// Validate `text` as the one named document without reading it, and do not
    /// look up the repository identity (no `git` process): `quire export`
    /// validates the committed text under the input's own path.
    Committed(&'a str),
}

#[implements("FR-004-AC-24")]
pub(crate) fn run_with(ctx: &Ctx, args: Args, source: Source<'_>) -> anyhow::Result<()> {
    // With `--repo` the first member's root bounds module discovery, as
    // `--scope` does for a single repository.
    let inferred_scope = if args.scope.is_none() && args.repo.is_empty() && !args.okf {
        match &source {
            Source::Files => {
                infer_document_scope(&args.documents).map(|path| path.display().to_string())
            }
            Source::Committed(_) => None,
        }
    } else {
        None
    };
    let (scope_flag, scope_raw) = match args.repo.first() {
        Some(first) => ("--repo", first.dir.as_str()),
        None => (
            "--scope",
            args.scope
                .as_deref()
                .or(inferred_scope.as_deref())
                .unwrap_or("."),
        ),
    };
    let scope = safety::validate_dir_path(scope_flag, scope_raw)
        .with_context(|| format!("validating {scope_flag} '{scope_raw}'"))?;
    let registry = load_registry(ctx, &args, &scope)?;
    // FR-048-AC-5/AC-10: layer `--severity` over the module-declared map. A
    // malformed entry fails here, before any document is read, so the user sees
    // a usage error rather than a validation run that silently ignored a flag.
    let registry = apply_severity_overrides(&registry, &args.severity)?;

    if args.okf {
        return run_okf(ctx, &args, &scope, &registry);
    }

    // clap guarantees a non-empty `documents` here (required_unless_present).
    let document_root = if args.scope.is_some() {
        scope.as_path()
    } else {
        Path::new(".")
    };
    let mut inputs = expand_documents(&args.documents, document_root)?;
    let committed = match source {
        Source::Committed(text) => Some(text),
        Source::Files => None,
    };
    if let Some(text) = committed {
        for input in &mut inputs {
            if let DocumentInput::Path(path) = input {
                *input = DocumentInput::Text {
                    path: std::mem::take(path),
                    text: text.to_string(),
                };
            }
        }
    }

    // FR-044: harvest the scope repo's project Ubiquitous-Language terms (a
    // `Glossary` `## Terms` table or `## Ubiquitous Language` sections) once,
    // and compose the combined (module ∪ project) lexicon the EARS grammar
    // check consumes for every validated file. Empty when the repo has none.
    // Scans only glossary-bearing docs — never a full-corpus parse.
    let (project_terms, scan) =
        quire_rs::corpus::glossary::glossary_terms_from_path_with_diagnostics(&scope);
    // FR-004-AC-28: a file the scan cannot read is named, and fails --strict.
    let unread = name_unread(ctx, &scan);
    let lexicon = registry.lexicon_with(&project_terms);
    let bundle_package = match committed {
        Some(_) => None,
        None => repo_bundle_package(&scope),
    };

    let mut failures = 0usize;
    let mut warned = 0usize;
    // EARS grammar summary accumulators (FR-042) — populated only to print
    // the optional --summary block; never affect the exit code.
    let mut docs_scanned = 0usize;
    let mut docs_grammar_clean = 0usize;
    let mut grammar_checks: std::collections::BTreeMap<String, usize> = Default::default();
    // FR-052 property-classification accumulators — the `--summary` extractable
    // ratio. Metadata, never a finding: these never touch the exit code.
    let mut criteria_seen = 0usize;
    let mut criteria_extractable = 0usize;
    let mut criteria_candidate = 0usize;
    for input in inputs {
        let label = input.label();
        let text = input.read().with_context(|| format!("reading '{label}'"))?;
        // Discriminator resolution (the one piece that must be code: a
        // schema can't select itself). Missing/unknown `type` is a
        // per-document validation failure surfaced as a `frontmatter`
        // diagnostic — not a run-aborting bail — so a batch reports every
        // bad document, not just the first.
        let archetype_name = match &args.archetype {
            Some(name) => name.clone(),
            None => match archetype_from_frontmatter(&text) {
                Some(name) => name,
                None => {
                    emit_frontmatter_failure(
                        ctx,
                        &label,
                        "required 'type' is missing from frontmatter (add `type:`, or pass --archetype <NAME>)",
                    );
                    failures += 1;
                    continue;
                }
            },
        };
        let archetype = match registry.archetype(&archetype_name) {
            Some(a) => a,
            // An explicit `--archetype` that doesn't exist is a usage
            // error, not document data → fail fast.
            None if args.archetype.is_some() => {
                invalid_request!("UnknownArchetype: '{archetype_name}' is not registered");
            }
            // Resolved from frontmatter `type` but unregistered: a
            // per-document data error, surfaced like any frontmatter fault.
            None => {
                emit_frontmatter_failure(
                    ctx,
                    &label,
                    &unknown_type_message(&registry, &archetype_name),
                );
                failures += 1;
                continue;
            }
        };

        // Composed type+object validation (FR-032-AC-11..13): the registry
        // is available, so resolve the frontmatter `object:` archetype too.
        // quire-rs FR-076: relationship targets qualify under the document's
        // bundle package (`<org>/<repo>`). Without one every relationships
        // table reports `no-bundle-package` and no row is checked.
        let result = match bundle_package.as_deref() {
            Some(package) => quire_rs::validate_document_in_bundle(
                &registry,
                archetype,
                &text,
                package,
                Some(&lexicon),
            ),
            None => quire_rs::validate_document_in_registry_with_lexicon(
                &registry, archetype, &text, &lexicon,
            ),
        };
        let outcome = surface_result(ctx, &label, &result);
        if outcome.had_errors {
            failures += 1;
        }
        if outcome.had_warnings {
            warned += 1;
        }
        // Tally EARS grammar findings for the optional summary.
        docs_scanned += 1;
        let mut doc_grammar = 0usize;
        for w in &result.warnings {
            if let Some(check) = grammar_check_name(&w.message) {
                *grammar_checks.entry(check.to_string()).or_default() += 1;
                doc_grammar += 1;
            }
        }
        if doc_grammar == 0 {
            docs_grammar_clean += 1;
        }
        // FR-052 property-extractable ratio for `--summary`. Computed by
        // calling the engine directly rather than by reading it back out of a
        // warning message, because classification emits no message: it carries
        // no severity and no check id, and routing it through a warning string
        // would make it a finding, which FR-052-CON-1 forbids.
        if args.summary {
            let relative = input.scope_relative(&scope);
            for r in quire_rs::classify_document_criteria(
                &registry,
                archetype,
                &text,
                relative.as_deref(),
            ) {
                criteria_seen += 1;
                match r.extraction {
                    quire_rs::Extraction::Extractable => criteria_extractable += 1,
                    quire_rs::Extraction::Candidate => criteria_candidate += 1,
                    quire_rs::Extraction::NotExtractable => {}
                }
            }
        }
    }

    if args.summary {
        emit_grammar_summary(ctx, docs_scanned, docs_grammar_clean, &grammar_checks)?;
        emit_property_summary(ctx, criteria_seen, criteria_extractable, criteria_candidate)?;
    }

    if args.strict {
        fail_on_unread(&unread)?;
    }
    if failures > 0 {
        invalid_request!("{failures} document(s) failed structural validation");
    }
    // --strict escalates advisory warnings to a failing exit code; warnings
    // were already printed above (FR-004-AC-10/AC-11).
    if args.strict && warned > 0 {
        invalid_request!("{warned} document(s) emitted warnings (--strict)");
    }
    Ok(())
}

/// Emit the EARS requirement-grammar summary (FR-042) on **stdout** (CR-012):
/// it is a census, not a diagnostic. Advisory either way — a one-line histogram
/// + doc-level conformance, never affecting the exit code.
#[implements("FR-006-AC-5")]
fn emit_grammar_summary(
    _ctx: &Ctx,
    docs_scanned: usize,
    docs_clean: usize,
    checks: &std::collections::BTreeMap<String, usize>,
) -> anyhow::Result<()> {
    let total_findings: usize = checks.values().sum();
    let pct = (docs_clean * 100).checked_div(docs_scanned).unwrap_or(100);
    let histogram = if checks.is_empty() {
        "none".to_string()
    } else {
        checks
            .iter()
            .map(|(c, n)| format!("{c}={n}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    // Grammar-neutral wording: the histogram spans every grammar in the
    // bundle, so naming EARS here would be wrong as soon as `ac` fires.
    let message = format!(
        "{docs_clean}/{docs_scanned} docs grammar-clean ({pct}%); \
         {total_findings} grammar finding(s): {histogram}"
    );
    // CR-012: a census on stdout. `755/797 docs grammar-clean (94%)` is a
    // number, not a failure, and it rendered in the same red as every finding.
    primary_line!("{}", &message);
    Ok(())
}

/// Emit the FR-052 property-extractable ratio for `--summary`.
///
/// A count is data, not a verdict: a low ratio says the criteria describe
/// specific scenarios, which is a legitimate way to write them. This never
/// affects the exit code, and it is deliberately *not* a grammar check —
/// classification has no severity key and no promotion path (FR-052-CON-1).
#[implements("FR-006-AC-5")]
fn emit_property_summary(
    _ctx: &Ctx,
    seen: usize,
    extractable: usize,
    candidate: usize,
) -> anyhow::Result<()> {
    if seen == 0 {
        return Ok(());
    }
    let pct = (extractable * 100).checked_div(seen).unwrap_or(0);
    let message = format!(
        "{extractable}/{seen} criteria property-extractable ({pct}%); \
         {candidate} candidate (metamorphic, needs review)"
    );
    primary_line!("{}", &message);
    Ok(())
}

/// OKF bundle validation (permissive posture). Validates each bundle
/// directory wholesale via `quire_rs::validate_bundle`, which takes the
/// document root and the reference root separately (quire-rs FR-049-AC-9);
/// warnings and errors are surfaced on stderr. Exit 1 only when there are
/// hard errors (untyped documents) — unknown types / broken links / index
/// gaps warn.
#[implements("FR-003-AC-5")]
#[implements("FR-014-AC-1")]
#[implements("FR-014-AC-10")]
#[implements("FR-014-AC-11")]
#[implements("FR-014-AC-17")]
#[implements("FR-014-AC-2")]
#[implements("FR-014-AC-3")]
#[implements("FR-014-AC-4")]
#[implements("FR-014-AC-5")]
#[implements("FR-014-AC-6")]
#[implements("FR-014-AC-8")]
#[implements("FR-014-AC-9")]
#[implements("FR-014-AC-19")]
#[implements("FR-014-AC-20")]
fn run_okf(ctx: &Ctx, args: &Args, scope: &Path, registry: &Registry) -> anyhow::Result<()> {
    if !args.repo.is_empty() {
        return run_okf_corpus(ctx, args, registry);
    }
    // Two roots, one scope (CR-045): with no positional bundle, the document
    // root is `<scope>/spec` — never the scope itself, which is the
    // repository-wide crawl #91 removed — while the module's traceability
    // paths keep resolving against the scope (FR-049-AC-9). An explicit
    // positional directory is honored as given, self-contained.
    // A vault (FR-014 §D) is read where it sits, scope included: skipping
    // untyped notes is what keeps the crawl from reading prose as documents.
    let layout = layout_of(args);
    let roots: Vec<(PathBuf, PathBuf)> = if args.documents.is_empty() {
        vec![(layout.document_root(scope)?, scope.to_path_buf())]
    } else {
        args.documents
            .iter()
            .map(|raw| {
                let dir = scoped_path(scope, raw);
                (dir.clone(), dir)
            })
            .collect()
    };

    // `--strict` runs the bundle under the Strict posture and also fails on any
    // finding that stays a warning (FR-014-AC-11).
    let posture = if args.strict {
        BundlePosture::Strict
    } else {
        BundlePosture::Okf
    };
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut unread = Vec::new();
    let mut empty = Vec::new();
    for (document_root, reference_root) in roots {
        let document_root =
            safety::validate_document_dir("bundle", &document_root.display().to_string())
                .with_context(|| format!("validating bundle root '{}'", document_root.display()))?;
        let mut spec = quire_rs::Spec::from_repo(layout.load(&document_root));
        // quire-rs FR-076: declaring the bundle's own repo identity (the
        // checkout holding the bundle, not the caller's cwd or scope) lets a
        // cross-repo `ix://<other-org>/<other-repo>/ID` target be skipped
        // instead of reported dangling; an in-repo miss stays dangling.
        if let Some(package) = repo_bundle_package(&document_root) {
            spec = spec
                .with_bundle_package(&package)
                .with_context(|| format!("declaring the identity of bundle '{package}'"))?;
        }
        let report =
            quire_rs::validate_bundle(&spec, registry, posture, &document_root, &reference_root);
        surface_bundle(ctx, &report);
        if !holds_a_record(&spec, &document_root) {
            empty.push(document_root.clone());
        }
        errors += report.errors.len();
        warnings += report.warnings.len();
        unread.extend(unread_paths(spec.diagnostics()));
    }

    warn_of_nothing_checked(ctx, &empty);
    okf_verdict(args, errors, warnings + empty.len(), &unread)
}

/// Whether the corpus holds a record below `document_root`: a typed document
/// that is more than the index of its folder.
fn holds_a_record(spec: &quire_rs::Spec, document_root: &Path) -> bool {
    let mut documents = spec.documents().iter();
    documents.any(|document| {
        document.concept_type().is_some()
            && document.path.starts_with(document_root)
            && document
                .path
                .file_name()
                .is_none_or(|name| name != "index.md")
    })
}

/// Say of each bundle without a record that nothing in it was checked: no
/// finding is not the same as a clean bundle there.
#[implements("FR-014-AC-21")]
fn warn_of_nothing_checked(ctx: &Ctx, empty: &[PathBuf]) {
    for root in empty {
        let message = format!("{}: no record was checked [no-record]", root.display());
        ix_cli_kit::streams::Record::warning("ValidationWarning", &message).emit(ctx.diagnostics);
    }
}

/// `validate --okf --repo` (quire-rs FR-085): every member's documents are
/// validated against the one corpus, with the root pair `(<DIR>/spec, <DIR>)`
/// per member, in flag order.
fn run_okf_corpus(ctx: &Ctx, args: &Args, registry: &Registry) -> anyhow::Result<()> {
    let posture = if args.strict {
        BundlePosture::Strict
    } else {
        BundlePosture::Okf
    };
    let corpus = super::corpus_input::Corpus::from_repos_in(&args.repo, layout_of(args))?;
    let report = quire_rs::validate_corpus(&corpus.spec, registry, posture, &corpus.root_pairs())
        .map_err(|e| invalid_error!("{e}"))?;
    surface_bundle(ctx, &report);
    let empty: Vec<PathBuf> = corpus
        .root_pairs()
        .iter()
        .map(|(document_root, _)| document_root.to_path_buf())
        .filter(|document_root| !holds_a_record(&corpus.spec, document_root))
        .collect();
    warn_of_nothing_checked(ctx, &empty);
    okf_verdict(
        args,
        report.errors.len(),
        report.warnings.len() + empty.len(),
        &unread_paths(corpus.spec.diagnostics()),
    )
}

/// How `--okf` reads its bundles: as vaults under `--vault`.
fn layout_of(args: &Args) -> super::corpus_input::Layout {
    if args.vault {
        super::corpus_input::Layout::Vault
    } else {
        super::corpus_input::Layout::Spec
    }
}

/// The OKF exit verdict: any error fails; under `--strict` any warning does.
fn okf_verdict(
    args: &Args,
    errors: usize,
    warnings: usize,
    unread: &[PathBuf],
) -> anyhow::Result<()> {
    if args.strict {
        fail_on_unread(unread)?;
    }
    if errors > 0 {
        invalid_request!("{errors} OKF bundle validation error(s)");
    }
    if args.strict && warnings > 0 {
        invalid_request!("{warnings} OKF bundle warning(s) (--strict)");
    }
    Ok(())
}

/// The files and directories that a load or a scan could not read.
#[implements("FR-004-AC-28", "FR-007-AC-12")]
fn unread_paths(diagnostics: &[Diagnostic]) -> Vec<PathBuf> {
    diagnostics
        .iter()
        .filter_map(|diagnostic| match diagnostic {
            Diagnostic::DocumentUnreadable { path, .. }
            | Diagnostic::SearchPathUnreadable { path, .. }
            | Diagnostic::DocumentWithoutFrontmatter {
                path,
                malformed: true,
                ..
            } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

/// Name on stderr each input of the glossary scan that was not read.
#[implements("FR-004-AC-28")]
fn name_unread(ctx: &Ctx, diagnostics: &[Diagnostic]) -> Vec<PathBuf> {
    let unread = unread_paths(diagnostics);
    for path in &unread {
        let message = format!("not read: {}", path.display());
        ix_cli_kit::streams::Record::warning("UnreadInput", &message).emit(ctx.diagnostics);
    }
    unread
}

/// The strict verdict on unread input: a refusal when a permission kept one
/// from being read, else an invalid request (FR-007-AC-12).
#[implements("FR-004-AC-28", "FR-007-AC-12")]
fn fail_on_unread(unread: &[PathBuf]) -> anyhow::Result<()> {
    if unread.is_empty() {
        return Ok(());
    }
    let names: Vec<_> = unread
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let names = names.join(", ");
    let is_refused = |path: &PathBuf| {
        std::fs::File::open(path)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    };
    if unread.iter().any(is_refused) {
        policy_refusal!("no permission to read: {names} (--strict)");
    }
    invalid_request!("not read: {names} (--strict)");
}

/// Surface a [`BundleReport`] on stderr: warnings first (non-fatal),
/// then errors, both in the shared `quire_rs` diagnostic shape.
///
/// Warnings go through [`ix_cli_kit::streams::Record::warning`]. They
/// used to take the error path, which hardcodes `"severity": "error"` in
/// the JSON shape — so every non-fatal bundle warning was emitted as an
/// error while the exit code correctly said otherwise, and a machine
/// consumer reading `--diagnostics json` had the two contradict each
/// other. The warning counterpart existed and sat unused on this path
/// (upstream agent-ix/quire-rs#110).
#[implements("FR-014-AC-16")]
#[implements("FR-014-AC-14")]
fn surface_bundle(ctx: &Ctx, report: &BundleReport) {
    for w in &report.warnings {
        let message = bundle_message(w);
        let path = w.path.display().to_string();
        ix_cli_kit::streams::Record::warning("ValidationWarning", &message)
            .with_fields(bundle_fields(w, &path))
            .emit(ctx.diagnostics);
    }
    for e in &report.errors {
        let message = bundle_message(e);
        let path = e.path.display().to_string();
        ix_cli_kit::streams::Record::error("ValidationError", &message)
            .with_fields(bundle_fields(e, &path))
            .emit(ctx.diagnostics);
    }
}

/// `<path>: [line <N>: ]<message> [<reason>]` — the located form that
/// document diagnostics use ([`line_prefix`]); an unlocated finding keeps the
/// bare `<path>: <message> [<reason>]` form.
#[implements("FR-014-AC-12")]
#[implements("FR-014-AC-15")]
fn bundle_message(f: &quire_rs::BundleFinding) -> String {
    let member = f
        .repo
        .as_deref()
        .map(|r| format!("[{r}] "))
        .unwrap_or_default();
    format!(
        "{member}{}: {}{} [{}]",
        f.path.display(),
        line_prefix(f.line),
        f.message,
        f.reason
    )
}

/// JSON fields of a located finding: `line` paired with `path` and `reason`,
/// as document diagnostics do. An unlocated finding sets none of them, so its
/// record keeps the bare `kind`/`message`/`severity` shape.
#[implements("FR-014-AC-13")]
#[implements("FR-014-AC-15")]
fn bundle_fields<'a>(
    f: &'a quire_rs::BundleFinding,
    path: &'a str,
) -> ix_cli_kit::streams::DiagnosticFields<'a> {
    ix_cli_kit::streams::DiagnosticFields {
        line: f.line,
        path: f.line.map(|_| path),
        reason: f.line.map(|_| f.reason.as_ref()),
        ..Default::default()
    }
}

/// The repository identity (`<org>/<repo>`) taken from the `origin`
/// git remote, or `None` when the directory is not a git checkout with a remote.
fn repo_bundle_package(dir: &Path) -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_remote_package(String::from_utf8_lossy(&output.stdout).trim())
}

/// Extract `<org>/<repo>` from an https, ssh or scp-style git remote URL.
fn parse_remote_package(url: &str) -> Option<String> {
    let url = url.trim_end_matches('/').trim_end_matches(".git");
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => url.split_once(':')?.1,
    };
    let mut parts = path.rsplit('/');
    let repo = parts.next().filter(|p| !p.is_empty())?;
    let org = parts.next().filter(|p| !p.is_empty())?;
    // GitHub org and repo names are case-insensitive.
    Some(format!("{org}/{repo}").to_lowercase())
}

#[implements("FR-004-AC-25")]
pub(crate) fn load_registry(ctx: &Ctx, args: &Args, scope: &Path) -> anyhow::Result<Registry> {
    let registry = if !args.module.is_empty() {
        load_explicit_modules(ctx, &args.module)?
    } else if super::is_module_scope(scope) {
        let registry = super::load_module_registry(ctx, scope)?;
        super::require_module_dependencies(&[scope.to_path_buf()])
            .map_err(super::failure::invalid)?;
        registry
    } else {
        let registry = load_scoped_with_defaults(ctx, scope)?;
        let roots = super::module_directories(&scoped_registry_roots(scope));
        super::require_module_dependencies(&roots).map_err(super::failure::invalid)?;
        registry
    };

    // A semantic-block refusal invalidates every archetype in its module, but
    // the tolerant Registry still retains the module name. Surface that failure
    // before validating documents, whose unknown types would otherwise obscure
    // the module defect.
    if let Some(failure) = registry
        .failures()
        .iter()
        .find(|failure| failure.reason.starts_with("semantic."))
    {
        invalid_request!(
            "module load failed: {} ({})",
            failure.reason,
            failure.path.display()
        );
    }
    Ok(registry)
}

#[implements("FR-004-AC-26")]
fn load_explicit_modules(ctx: &Ctx, modules: &[String]) -> anyhow::Result<Registry> {
    let paths = super::validate_module_roots(modules)?;
    let roots: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let mut loaded = Registry::load_module_set(&roots);
    if roots.len() > 1 && matches!(loaded, Err(quire_rs::QuireError::ManifestError { .. })) {
        // The registry constructor refuses malformed manifests. Its loader
        // retains each refused path and reason alongside the surviving roots.
        let outcome = quire_rs::loader::load_module_set(&roots);
        if !outcome.manifest_errors.is_empty() && !outcome.modules.is_empty() {
            let rejected: std::collections::BTreeSet<_> = outcome
                .manifest_errors
                .iter()
                .filter_map(|failure| failure.path.parent())
                .collect();
            let surviving: Vec<_> = roots
                .into_iter()
                .filter(|root| !rejected.contains(root))
                .collect();
            // Compose the surviving roots together so cross-module references
            // and merge diagnostics use the ordinary registry rules.
            loaded = Registry::load_module_set(&surviving);
            for failure in outcome.manifest_errors {
                let error = quire_rs::QuireError::ManifestError {
                    path: failure.path,
                    message: failure.message,
                };
                let message = format!("loading module set: {error}");
                ix_cli_kit::streams::Record::error("ModuleLoadFailure", &message)
                    .emit(ctx.diagnostics);
            }
        }
    }
    let registry = super::report_module_set_load(ctx, loaded)?;
    // After the load, so a module that does not load is reported with its reason.
    super::require_module_dependencies(&paths).map_err(super::failure::invalid)?;
    Ok(registry)
}

/// Scoped module discovery shared by every command whose `--module` is
/// omitted (`validate`, `coverage`, `symbols`): `<scope>`, `<scope>/.ix/modules`,
/// the module env vars and the default install root, with a one-shot lazy
/// install of the default set when nothing is found.
#[implements("FR-004-AC-13")]
#[implements("FR-004-AC-14")]
pub(crate) fn load_scoped_with_defaults(ctx: &Ctx, scope: &Path) -> anyhow::Result<Registry> {
    // Scoped discovery. Load once; if nothing is found, lazy-install the
    // default module set via quoin and reload exactly once before failing —
    // so a fresh machine validates without any manual `quoin` step or env var.
    let mut registry = load_scoped_registry(scope)?;
    let mut installed = false;
    if registry.module_names().count() == 0 && lazy_init_default_modules(ctx) {
        installed = true;
        registry = load_scoped_registry(scope)?;
    }
    io::emit_quire_diagnostics(ctx.diagnostics, registry.diagnostics());
    if registry.module_names().count() == 0 {
        if let Some(f) = registry.failures().first() {
            invalid_request!("module load failed: {} ({})", f.reason, f.path.display());
        }
        if installed {
            invalid_request!(
                "no modules found after installing the default set via quoin; \
                 check `quoin module ensure-defaults`"
            );
        }
        invalid_request!(
            "no modules found for scoped validation, and automatic install via \
             quoin was unavailable; install quoin >= 0.30.1 and run `quoin module \
             ensure-defaults` (modules install to ~/.ix/filament/modules), or set \
             IX_FILAMENT_MODULES_PATH"
        );
    }
    Ok(registry)
}

/// Build the scoped search roots and load a [`Registry`] from them.
fn load_scoped_registry(scope: &Path) -> anyhow::Result<Registry> {
    let roots = scoped_registry_roots(scope);
    let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
    Registry::load_from(&refs)
        .map_err(super::failure::invalid)
        .context("loading scoped module registry")
}

/// Best-effort lazy install of the default Filament module set by shelling out
/// to `quoin module ensure-defaults`. Returns `true` only when quoin ran and
/// exited successfully. A missing `quoin` (or any failure) returns `false`, so
/// the caller falls through to the standard "no modules" guidance. The child's
/// stdout is captured (never forwarded) to preserve the stdout-silent contract.
#[implements("FR-004-AC-14")]
fn lazy_init_default_modules(ctx: &Ctx) -> bool {
    ix_cli_kit::streams::Record::error(
        "Diagnostic",
        "no spec modules found; installing the default set via `quoin module ensure-defaults`",
    )
    .emit(ctx.diagnostics);
    let version_output = std::process::Command::new("quoin")
        .arg("--version")
        .output();
    let version = version_output
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned());
    let result = run_default_module_install(version.as_deref(), || {
        let output = std::process::Command::new("quoin")
            .args(["module", "ensure-defaults"])
            .output()
            .map_err(|_| {
                "quoin not found on PATH; cannot auto-install default modules".to_owned()
            })?;
        if output.status.success() {
            return Ok(());
        }
        let version_hint = version
            .as_deref()
            .filter(|version| !version.is_empty())
            .map(|version| format!(" ({version}; Quoin 0.30.1 or newer is required)"))
            .unwrap_or_else(|| " (Quoin 0.30.1 or newer is required)".to_owned());
        Err(format!(
            "quoin failed to install default modules{version_hint}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    });
    if let Err(message) = result {
        ix_cli_kit::streams::Record::error("Diagnostic", &message).emit(ctx.diagnostics);
        return false;
    }
    true
}

#[implements("FR-004-AC-14")]
fn run_default_module_install(
    version_output: Option<&str>,
    install: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if let Some(version) = version_output.filter(|version| quoin_version_is_too_old(version)) {
        return Err(format!(
            "{} is too old to install default modules; install Quoin 0.30.1 or newer, \
             then retry `quire validate`",
            version.trim()
        ));
    }
    install()
}

#[implements("FR-004-AC-14")]
fn quoin_version_is_too_old(output: &str) -> bool {
    let Some(version) = output.split_whitespace().find(|token| {
        token
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
    }) else {
        return false;
    };
    let mut parts = version.split('.').filter_map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty())
            .then(|| digits.parse::<u64>().ok())
            .flatten()
    });
    let (Some(major), Some(minor), Some(patch)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    (major, minor, patch) < (0, 30, 1)
}

fn scoped_registry_roots(scope: &Path) -> Vec<PathBuf> {
    use ix_cli_kit::config::{EnvVar, SearchPath};

    let mut roots = SearchPath::new()
        .push(scope)
        .push_if_dir(scope.join(".ix").join("modules"))
        .push_envs(&[
            EnvVar::current("IX_FILAMENT_MODULES_PATH"),
            EnvVar::current("IX_SCHEMA_PATH"),
        ]);
    if let Some(root) = quire_rs::loader::paths::default_module_root() {
        roots = roots.push(root);
    }
    roots.roots().to_vec()
}

#[derive(Debug)]
pub(crate) enum DocumentInput {
    Stdin,
    Path(PathBuf),
    /// A named document whose text is already in hand.
    Text {
        path: PathBuf,
        text: String,
    },
}

impl DocumentInput {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Stdin => "-".to_string(),
            Self::Path(path) | Self::Text { path, .. } => path.display().to_string(),
        }
    }

    pub(crate) fn read(&self) -> anyhow::Result<String> {
        match self {
            Self::Stdin => io::read_text("-"),
            Self::Path(path) => std::fs::read_to_string(path).map_err(Into::into),
            Self::Text { text, .. } => Ok(text.clone()),
        }
        .map_err(super::failure::input)
    }

    /// The scope-relative, `/`-separated path an `exclude:` glob is written
    /// against, or `None` for content with no location.
    ///
    /// quire-rs FR-053-AC-14: an obligation source's `exclude:` binds the
    /// classification surface as well as the coverage rollup, and it can only
    /// do so if this crate hands it the path. Stdin genuinely has none — a glob
    /// matches a location, and piped content is not at one.
    pub(crate) fn scope_relative(&self, scope: &Path) -> Option<PathBuf> {
        match self {
            Self::Stdin => None,
            Self::Path(path) | Self::Text { path, .. } => Some(
                path.strip_prefix(scope)
                    .unwrap_or(path)
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
                    .into(),
            ),
        }
    }
}

#[implements("FR-005-AC-5")]
pub(crate) fn expand_documents(
    raw_documents: &[String],
    scope: &Path,
) -> anyhow::Result<Vec<DocumentInput>> {
    let mut inputs = Vec::new();
    let mut seen = HashSet::new();

    for raw in raw_documents {
        if raw == "-" {
            inputs.push(DocumentInput::Stdin);
            continue;
        }

        if contains_glob(raw) {
            let pattern = scoped_path(scope, raw);
            let pattern_string = pattern.display().to_string();
            let mut matched = 0usize;
            for entry in glob(&pattern_string)
                .map_err(super::failure::invalid)
                .with_context(|| format!("expanding document glob '{raw}'"))?
            {
                let path = entry.with_context(|| format!("reading document glob '{raw}'"))?;
                if !path.is_file() {
                    continue;
                }
                let path = safety::validate_document_path("document", &path.display().to_string())
                    .with_context(|| format!("validating document '{}'", path.display()))?;
                if seen.insert(path.clone()) {
                    inputs.push(DocumentInput::Path(path));
                }
                matched += 1;
            }
            if matched == 0 {
                invalid_request!("document glob matched no files: '{raw}'");
            }
            continue;
        }

        let path = scoped_path(scope, raw);
        let path = safety::validate_document_path("document", &path.display().to_string())
            .with_context(|| format!("validating document '{}'", path.display()))?;
        if seen.insert(path.clone()) {
            inputs.push(DocumentInput::Path(path));
        }
    }

    Ok(inputs)
}

/// A relative document path resolves under the supplied document root.
/// Explicit `--scope` supplies that root; without it, paths remain relative to
/// the current directory even when module discovery uses an inferred scope.
///
/// This used to be gated on `--module` being absent, which meant passing
/// `--module` silently moved glob resolution to the process cwd: a run
/// pointed at a clean two-document corpus reported **seven failures
/// belonging to a different repository**, exit 1, with nothing saying which
/// tree it had read (`agent-ix/quire-cli#63`). `--module` pins the MODULE
/// SET; it has no business choosing DOCUMENTS, and `coverage` never worked
/// this way.
fn scoped_path(scope: &Path, raw: &str) -> PathBuf {
    let path = PathBuf::from(raw);
    if path.is_relative() {
        scope.join(path)
    } else {
        path
    }
}

/// Pick the narrowest safe module and glossary search root for named files.
/// A single repository wins; outside Git, use the common named parent unless
/// it would broaden the search above the caller's directory. Globs, stdin,
/// missing paths, and mixed repositories keep the current-directory default.
#[implements("FR-004-AC-24")]
fn infer_document_scope(documents: &[String]) -> Option<PathBuf> {
    if documents.is_empty() || documents.iter().any(|raw| raw == "-" || contains_glob(raw)) {
        return None;
    }

    let cwd = std::env::current_dir().ok()?.canonicalize().ok()?;
    let paths: Vec<PathBuf> = documents
        .iter()
        .map(|raw| {
            let path = PathBuf::from(raw);
            let path = if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            };
            path.canonicalize().ok()
        })
        .collect::<Option<_>>()?;
    let parents: Vec<&Path> = paths
        .iter()
        .map(|path| path.parent())
        .collect::<Option<_>>()?;

    let repositories: Vec<Option<PathBuf>> = parents
        .iter()
        .map(|parent| git_repository_root(parent))
        .collect();
    if let Some(first) = repositories.first().and_then(Option::as_ref) {
        if repositories
            .iter()
            .all(|repository| repository.as_ref() == Some(first))
        {
            return Some(first.clone());
        }
    }
    if repositories.iter().any(Option::is_some) {
        return None;
    }

    let mut common = parents.first()?.to_path_buf();
    for parent in parents.iter().skip(1) {
        while !parent.starts_with(&common) {
            if !common.pop() {
                return None;
            }
        }
    }
    (common != cwd && !cwd.starts_with(&common)).then_some(common)
}

#[implements("FR-004-AC-24")]
fn git_repository_root(path: &Path) -> Option<PathBuf> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8(output.stdout).ok()?;
    PathBuf::from(root.trim()).canonicalize().ok()
}

fn contains_glob(raw: &str) -> bool {
    raw.chars().any(|c| matches!(c, '*' | '?' | '['))
}

/// Resolve the archetype name from the document's frontmatter `type`
/// (default resolution, FR-004-AC-4/AC-5) via the one canonical
/// discriminator read. `None` when the document carries no `type`.
pub(crate) fn archetype_from_frontmatter(text: &str) -> Option<String> {
    let doc = quire_rs::parse_document(text);
    quire_rs::concept_type(&doc).map(str::to_string)
}

/// The message for a `type` no archetype is registered for. When the engine
/// refused that archetype while loading the module, it says why.
#[implements("FR-005-AC-4")]
pub(crate) fn unknown_type_message(registry: &Registry, name: &str) -> String {
    let message = format!("unknown type '{name}' (no archetype registered for it)");
    match registry.failures().iter().find(|f| f.archetype == name) {
        Some(f) => format!(
            "{message}: module load failed: {} ({})",
            f.reason,
            f.path.display()
        ),
        None => message,
    }
}

/// Surface a missing/unknown-`type` resolution failure in the same
/// line-numbered shape as a `quire_rs::ValidationError` with reason
/// `frontmatter`, so callers see one consistent diagnostic vocabulary.
pub(crate) fn emit_frontmatter_failure(ctx: &Ctx, label: &str, message: &str) {
    let subject = format!("document frontmatter for {label}");
    let fields = ix_cli_kit::streams::DiagnosticFields {
        reason: Some("frontmatter"),
        path: Some(label),
        subject: Some(&subject),
        change_target: Some(label),
        remedy: Some(
            "add or correct the document's `type` frontmatter value so it names a registered archetype",
        ),
        ..Default::default()
    };
    ix_cli_kit::streams::Record::error(
        "ValidationError",
        &format!("{label}: {message} [frontmatter]"),
    )
    .with_fields(fields)
    .emit(ctx.diagnostics);
}

/// What a single document's validation surfaced.
struct SurfaceOutcome {
    had_errors: bool,
    had_warnings: bool,
}

/// Surface each quire-rs diagnostic verbatim on stderr (line-numbered):
/// errors as errors, warnings clearly marked (`warning:` prefix / distinct
/// JSON severity). Errors are exit-failing; warnings are advisory and
/// printed regardless of validity (FR-004-AC-10/AC-12). Returns which
/// severities appeared so the caller can compute the exit code.
fn surface_result(ctx: &Ctx, label: &str, result: &ValidationResult) -> SurfaceOutcome {
    for error in &result.errors {
        let line = line_prefix(error.line);
        let message = format!(
            "{label}: {line}{} [{}]",
            error.message,
            error.reason.as_str()
        );
        let subject = format!("document validation of {label}");
        let change_target = change_target(label, error.line);
        let fields = ix_cli_kit::streams::DiagnosticFields {
            reason: Some(error.reason.as_str()),
            path: Some(label),
            line: error.line,
            subject: Some(&subject),
            change_target: Some(&change_target),
            remedy: Some(validation_remedy(error.reason)),
        };
        ix_cli_kit::streams::Record::error("ValidationError", &message)
            .with_fields(fields)
            .emit(ctx.diagnostics);
    }
    for warning in &result.warnings {
        let line = line_prefix(warning.line);
        let message = format!(
            "{label}: {line}{} [{}]",
            warning.message,
            warning.reason.as_str()
        );
        let subject = format!("document validation of {label}");
        let change_target = change_target(label, warning.line);
        let fields = ix_cli_kit::streams::DiagnosticFields {
            reason: Some(warning.reason.as_str()),
            path: Some(label),
            line: warning.line,
            subject: Some(&subject),
            change_target: Some(&change_target),
            remedy: Some(validation_remedy(warning.reason)),
        };
        ix_cli_kit::streams::Record::warning("ValidationWarning", &message)
            .with_fields(fields)
            .emit(ctx.diagnostics);
    }
    SurfaceOutcome {
        had_errors: !result.errors.is_empty(),
        had_warnings: !result.warnings.is_empty(),
    }
}

fn change_target(label: &str, line: Option<usize>) -> String {
    match line {
        Some(line) => format!("{label}:{line}"),
        None => label.to_string(),
    }
}

/// One safe corrective move for every validation reason. This is deliberately
/// keyed on the engine's typed reason rather than inferred from message prose.
fn validation_remedy(reason: ValidationReason) -> &'static str {
    match reason {
        ValidationReason::Missing => "add the required section or declaration named by the diagnostic",
        ValidationReason::Empty => "fill the required section or declaration with substantive content",
        ValidationReason::Placeholder => {
            "replace the placeholder with substantive content that satisfies the declared structure"
        }
        ValidationReason::Assert => {
            "change the cited value or structure so it satisfies the named archetype assertion"
        }
        ValidationReason::RowWidth => {
            "correct the table row so its cell count matches the table header"
        }
        ValidationReason::Frontmatter => {
            "correct the cited frontmatter field so it satisfies the archetype schema"
        }
        ValidationReason::DuplicateHeading => {
            "rename or consolidate the duplicate heading at the reported level"
        }
        ValidationReason::UnresolvedField => {
            "define the referenced frontmatter field or correct the assertion's field name"
        }
        ValidationReason::UnknownObjectType => {
            "correct the `object` value or register the intended object archetype"
        }
        ValidationReason::DisallowedEdgeType => {
            "use an allowed relationship type or declare the intended type in the archetype vocabulary"
        }
        ValidationReason::Grammar => {
            "revise the cited requirement wording to address the named grammar check"
        }
        // quire-rs FR-072. The message carries the `semantic.*` code, which
        // names the declaration at fault; the remedy cannot be more specific
        // than that without restating the engine's own catalog here.
        ValidationReason::Semantic => {
            "correct the declaration named by the cited `semantic.*` diagnostic"
        }
        ValidationReason::Regex => {
            "change the cited value so it matches the locator's declared regex"
        }
    }
}

/// Render an optional 1-based line number as a `line N: ` prefix.
fn line_prefix(line: Option<usize>) -> String {
    match line {
        Some(l) => format!("line {l}: "),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    fn scoped_roots_include_scope_and_default_install_root() {
        let scope = Path::new("/tmp/quire-cli-scope-roots-test");
        let roots = scoped_registry_roots(scope);
        // The --scope directory is always the first search root.
        assert_eq!(roots.first(), Some(&scope.to_path_buf()));
        // The canonical install root (~/.ix/filament/modules) is included so
        // scoped validation finds quoin-installed defaults with no env var set.
        if let Some(default_root) = quire_rs::loader::paths::default_module_root() {
            assert!(
                roots.contains(&default_root),
                "default install root {default_root:?} missing from {roots:?}"
            );
        }
    }

    #[trace("FR-004-AC-24")]
    #[test]
    fn external_named_file_uses_its_parent_as_default_scope() {
        let external = tempfile::tempdir().expect("temporary external document root");
        let document_dir = external.path().join("spec");
        std::fs::create_dir(&document_dir).expect("create document directory");
        let document = document_dir.join("FR-004.md");
        std::fs::write(&document, "---\ntype: FR\n---\n").expect("write document");

        assert_eq!(
            infer_document_scope(&[document.display().to_string()]),
            Some(
                document_dir
                    .canonicalize()
                    .expect("canonicalize document directory")
            ),
            "a named file outside the caller's working tree should bound discovery to its parent"
        );
    }

    #[test]
    fn row_width_validation_names_a_specific_remedy() {
        assert_eq!(
            validation_remedy(ValidationReason::RowWidth),
            "correct the table row so its cell count matches the table header"
        );
    }

    #[trace("FR-004-AC-14")]
    #[test]
    fn old_quoin_reports_upgrade_and_skips_default_module_command() {
        let mut install_calls = 0;
        let result = run_default_module_install(Some("quoin 0.29.4"), || {
            install_calls += 1;
            Ok(())
        });

        assert_eq!(
            result,
            Err("quoin 0.29.4 is too old to install default modules; install Quoin 0.30.1 or newer, then retry `quire validate`".to_owned())
        );
        assert_eq!(install_calls, 0);
    }

    #[trace("FR-004-AC-14")]
    #[test]
    fn supported_quoin_runs_default_module_install() {
        let mut install_calls = 0;
        let result = run_default_module_install(Some("quoin 0.30.1"), || {
            install_calls += 1;
            Ok(())
        });

        assert_eq!(result, Ok(()));
        assert_eq!(install_calls, 1);
    }
}

#[cfg(test)]
mod bundle_package_tests {
    use super::*;

    // PLAT-50: the bundle package comes from the origin remote in any URL form.
    #[test]
    fn remote_urls_yield_org_and_repo() {
        for url in [
            "https://github.com/agent-ix/quire-cli.git",
            "https://github.com/agent-ix/quire-cli",
            "git@github.com:agent-ix/quire-cli.git",
            "ssh://git@github.com/agent-ix/quire-cli.git",
        ] {
            assert_eq!(
                parse_remote_package(url).as_deref(),
                Some("agent-ix/quire-cli"),
                "{url}"
            );
        }
        assert_eq!(parse_remote_package("not-a-url"), None);
    }

    #[test]
    fn remote_package_is_case_insensitive() {
        assert_eq!(
            parse_remote_package("https://github.com/Agent-IX/Quire-CLI.git").as_deref(),
            Some("agent-ix/quire-cli")
        );
    }
}
