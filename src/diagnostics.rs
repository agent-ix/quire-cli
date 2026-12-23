//! The one way this crate writes a diagnostic record (FR-006).
//!
//! A record has a `kind`, the class a consumer has always matched on, and a
//! `code`, the condition it reports. A [`Name`] holds both, and a [`Finding`]
//! cannot be built without one:
//!
//! - a [`Condition`] is a class that reports one condition, so its spelling is
//!   both the kind and the code;
//! - a [`Class`] covers many conditions, so it takes the code from the engine
//!   value that names the condition;
//! - an engine diagnostic names both itself.
//!
//! No code is read out of a message, and the engine's names are not repeated
//! here.

use std::io::Write;

use ix_cli_kit::streams::{write_result, DiagnosticFields, Diagnostics, DiagnosticsFormat, Record};
use ix_trace_rs::implements;
use quire_rs::path_query::PathQueryError;
use quire_rs::{FindingSource, GrammarSeverity};

macro_rules! names {
    ($(#[$metadata:meta])* pub enum $name:ident { $($(#[$doc:meta])* $variant:ident,)+ }) => {
        $(#[$metadata])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($(#[$doc])* $variant,)+
        }

        impl $name {
            /// All values in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// Stable spelling in a record.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)+
                }
            }
        }
    };
}

names! {
    /// A condition this CLI reports itself.
    pub enum Condition {
        /// `<scope>/spec` does not exist.
        MissingDocumentRoot,
        /// A module or one of its archetypes did not load.
        ModuleLoadFailure,
        /// The default modules are being installed through `quoin`.
        DefaultModuleInstall,
        /// The default modules could not be installed through `quoin`.
        DefaultModuleInstallFailure,
        /// A source file or glob that symbol extraction could not fully read.
        SymbolExtraction,
        /// The totals of `quire symbols`.
        SymbolTable,
        /// Findings that severity `off` removed from the coverage report.
        CoverageProjection,
        /// A matrix row that no symbol backs.
        UnbackedRow,
        /// A row whose status claims a backing it does not have.
        StatusLie,
        /// A row whose verification method mints no source symbol.
        NoSymbolRow,
        /// A row status outside the declared vocabulary.
        UndeclaredStatus,
        /// A symbol whose trace id matches no declared row.
        UntrackedSymbol,
        /// A trace tag outside the declared trace grammar.
        UnmatchedTraceTag,
        /// A required design relation that is not covered.
        DesignGap,
        /// A declared relation that the loader dropped.
        DroppedRelation,
        /// An artifact id in prose that `quire fix --write` can link.
        UnlinkedReference,
        /// An artifact id in prose that no loaded document has.
        UnresolvedReference,
        /// An artifact id in prose that several loaded documents have.
        AmbiguousReference,
        /// References that `quire fix --write` linked.
        Fixed,
        /// The file `--lean-traces` names does not exist.
        LeanTraceManifestMissing,
        /// Citations that `--exclude-path` removed.
        TraceCitationsExcluded,
        /// Trace records that a line scanner found.
        TraceConfidence,
    }
}

names! {
    /// A class of record that covers many conditions.
    pub enum Class {
        /// A failed validation check. Code: the engine finding's.
        ValidationError,
        /// An advisory validation check. Code: the engine finding's, or a
        /// [`Condition`] of `quire fix`.
        ValidationWarning,
        /// An error of a module's lint rule. Code: the rule's id.
        LintError,
        /// A warning of a module's lint rule. Code: the rule's id.
        LintWarning,
        /// A coverage diagnostic. Code: the engine's reason.
        CoverageDiagnostic,
        /// A coverage diagnostic of `quire matrix`. Code: the engine's reason.
        MatrixDiagnostic,
        /// A measurement that looks wrong. Code: the engine's suspicion kind.
        Suspicion,
        /// A notice of module discovery. Code: a [`Condition`].
        Diagnostic,
        /// The error that ended the command. Code: the outcome (FR-007).
        QuireError,
    }
}

/// The kind and the code of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name<'a> {
    kind: &'a str,
    code: &'a str,
}

impl Class {
    /// This class, reporting the condition `code` names.
    pub const fn code(self, code: &str) -> Name<'_> {
        Name {
            kind: self.as_str(),
            code,
        }
    }
}

impl<'a> Name<'a> {
    /// A `semantic.*` diagnostic of an extraction, whose code is its kind too.
    pub fn semantic(diagnostic: &'a quire_rs::semantic::SemanticDiagnostic) -> Self {
        Self {
            kind: &diagnostic.code,
            code: &diagnostic.code,
        }
    }
}

impl From<Condition> for Name<'_> {
    fn from(condition: Condition) -> Self {
        Self {
            kind: condition.as_str(),
            code: condition.as_str(),
        }
    }
}

impl<'a> From<&'a quire_rs::Diagnostic> for Name<'a> {
    fn from(diagnostic: &'a quire_rs::Diagnostic) -> Self {
        Self {
            kind: diagnostic.kind(),
            code: diagnostic.code(),
        }
    }
}

/// A diagnostic record that has a code.
#[derive(Debug, Clone, Copy)]
pub struct Finding<'a>(Record<'a>);

impl<'a> Finding<'a> {
    /// A record of something the operator must act on.
    #[implements("FR-006-AC-7")]
    pub fn error(name: impl Into<Name<'a>>, message: &'a str) -> Self {
        Self::coded(name.into(), message, Record::error)
    }

    /// An advisory record.
    #[implements("FR-006-AC-7")]
    pub fn warning(name: impl Into<Name<'a>>, message: &'a str) -> Self {
        Self::coded(name.into(), message, Record::warning)
    }

    fn coded(name: Name<'a>, message: &'a str, record: fn(&'a str, &'a str) -> Record<'a>) -> Self {
        let mut record = record(name.kind, message);
        record.fields.code = Some(name.code);
        Self(record)
    }

    /// Set the other typed fields. The code stays the one of the [`Name`].
    pub fn with_fields(mut self, fields: DiagnosticFields<'a>) -> Self {
        let code = self.0.fields.code;
        self.0.fields = DiagnosticFields { code, ..fields };
        self
    }

    /// Name the archetype, declaration and row of an engine finding.
    #[implements("FR-006-AC-10")]
    pub fn about(mut self, source: &'a FindingSource) -> Self {
        self.0.fields.archetype = source.archetype.as_deref();
        self.0.fields.declaration = source.declaration.as_deref();
        self.0.fields.row_id = source.row_id.as_deref();
        self
    }

    /// Write the record to stderr. The process exits 4 when the write fails
    /// (FR-007-AC-12).
    pub fn emit(&self, out: Diagnostics) {
        self.0.emit(out);
    }

    /// Write the record to `sink`.
    pub fn write<W: Write>(&self, out: Diagnostics, sink: &mut W) -> std::io::Result<()> {
        self.0.write(out, sink)
    }
}

/// Write engine diagnostics, each with its own code and severity.
#[implements("FR-006-AC-7")]
#[implements("FR-006-AC-8")]
pub fn emit_quire_diagnostics<'a, I>(out: Diagnostics, iter: I)
where
    I: IntoIterator<Item = &'a quire_rs::Diagnostic>,
{
    for diagnostic in iter {
        let message = diagnostic.to_string();
        match diagnostic.severity() {
            GrammarSeverity::Error => Finding::error(diagnostic, &message),
            GrammarSeverity::Warning => Finding::warning(diagnostic, &message),
        }
        .emit(out);
    }
}

/// Write the error that ended a path query to stderr.
#[implements("FR-050-AC-4")]
pub fn emit_path_query_error(out: Diagnostics, error: &PathQueryError) -> std::io::Result<()> {
    write_path_query_error(out, error, &mut std::io::stderr().lock())
}

/// The JSON record also has the engine's own `subject` and `candidates`, so it is
/// the engine's object with the members every record has added to it.
#[implements("FR-006-AC-3")]
#[implements("FR-006-AC-7")]
fn write_path_query_error<W: Write>(
    out: Diagnostics,
    error: &PathQueryError,
    sink: &mut W,
) -> std::io::Result<()> {
    let diagnostic = quire_rs::Diagnostic::from(error.clone());
    let message = diagnostic.to_string();
    match out.format {
        DiagnosticsFormat::Human => Finding::error(&diagnostic, &message).write(out, sink),
        DiagnosticsFormat::Json => {
            let mut record = diagnostic.to_json();
            record["severity"] = diagnostic.severity().as_str().into();
            record["message"] = message.into();
            write_result(sink, &record.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_cli_kit::streams::{ColorDecision, DiagnosticsFormat};
    use ix_trace_rs::trace;
    use std::path::Path;

    #[trace("FR-006-AC-7", "FR-006-AC-10")]
    #[test]
    fn a_record_has_its_code_and_source_beside_the_other_fields() {
        let source = FindingSource {
            archetype: Some("Plan".to_string()),
            declaration: Some("tasks".to_string()),
            row_id: None,
        };
        let mut sink = Vec::new();
        Finding::error(Class::ValidationError.code("row-width"), "a row is short")
            .with_fields(DiagnosticFields {
                line: Some(7),
                ..DiagnosticFields::default()
            })
            .about(&source)
            .write(
                Diagnostics::new(DiagnosticsFormat::Json, ColorDecision::default()),
                &mut sink,
            )
            .expect("write");
        let record: serde_json::Value = serde_json::from_slice(&sink).expect("JSON");
        assert_eq!(
            record,
            serde_json::json!({
                "kind": "ValidationError",
                "code": "row-width",
                "severity": "error",
                "message": "a row is short",
                "line": 7,
                "archetype": "Plan",
                "declaration": "tasks",
            })
        );
    }

    #[trace("FR-006-AC-9")]
    #[test]
    fn every_name_the_cli_defines_is_documented() {
        let spec = include_str!("../spec/functional/FR-006-io-contract.md");
        let names = Condition::ALL
            .iter()
            .map(|condition| condition.as_str())
            .chain(Class::ALL.iter().map(|class| class.as_str()));
        for name in names {
            assert!(
                spec.contains(&format!("`{name}`")),
                "FR-006 does not document {name}"
            );
        }
    }

    /// Every other module writes a record through [`Finding`], which needs a
    /// code. The kit's own `Record` does not, and neither does a line written to
    /// stderr, so naming one of them elsewhere is how a record without a code would
    /// be added.
    #[trace("FR-006-AC-7")]
    #[test]
    fn no_other_module_builds_a_record() {
        fn scan(dir: &Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).expect("read src") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    scan(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("src/diagnostics.rs")
                {
                    let text = std::fs::read_to_string(&path).expect("read source");
                    let raw = [
                        "Record::error",
                        "Record::warning",
                        "streams::Record",
                        "emit_diagnostic",
                        "emit_warning",
                        "eprint",
                        "io::stderr",
                    ];
                    let imported = text.split(';').any(|statement| {
                        statement.contains("use ix_cli_kit::streams::")
                            && statement
                                .split(|c: char| !c.is_alphanumeric())
                                .any(|word| word == "Record")
                    });
                    if imported || raw.iter().any(|name| text.contains(name)) {
                        found.push(path.display().to_string());
                    }
                }
            }
        }
        let mut found = Vec::new();
        scan(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.is_empty(), "{found:#?}");
    }
}
