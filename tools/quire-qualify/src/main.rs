use std::path::PathBuf;

use clap::{Parser, Subcommand};
use quire_qualify::{
    benchmark, coverage, real_tools, release_report, selftest_container, source, unsafe_comments,
    Error, Result,
};

#[derive(Debug, Parser)]
#[command(about = "Repository-local quire-cli qualification tooling")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check the repository-owned assurance coverage population.
    AssuranceTraceability { report: PathBuf },
    /// Evaluate the first hyperfine result against a millisecond threshold.
    BenchP95 { report: PathBuf, threshold_ms: f64 },
    /// Run the export tests that need real converters and record the run.
    RealTools {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Run `make test` and write the report of this release candidate.
    ReleaseReport {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// The known defects, written by the release owner and kept outside the
        /// worktree.
        #[arg(long)]
        known_defects: PathBuf,
    },
    /// Rehearse `quire selftest` of this source in a container with no network,
    /// then with a seeded fault that it must report. Needs Docker.
    SelftestContainer {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Enforce the Rust AST-backed CLI/engine boundary.
    ThinBoundary {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Enforce or explicitly update unsafe-comment loci.
    UnsafeComments {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        update_baseline: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::AssuranceTraceability { report } => {
            println!("{}", coverage::check_file(&report)?);
        }
        Command::BenchP95 {
            report,
            threshold_ms,
        } => {
            let observation = benchmark::evaluate_file(&report, threshold_ms)?;
            println!("{}", observation.summary());
            if !observation.passes() {
                return Err(Error::BenchmarkExceeded {
                    p95_ms: observation.p95_ms,
                    threshold_ms: observation.threshold_ms,
                });
            }
        }
        Command::RealTools { root } => {
            println!("{}", real_tools::run(&root)?);
        }
        Command::ReleaseReport {
            root,
            known_defects,
        } => {
            let path = release_report::run(&root, &known_defects)?;
            println!("wrote {}", path.display());
        }
        Command::SelftestContainer { root } => {
            println!("{}", selftest_container::run(&root)?);
        }
        Command::ThinBoundary { root } => {
            source::check_thin_boundary(&root)?;
            println!("thin-boundary audit ok");
        }
        Command::UnsafeComments {
            root,
            update_baseline,
        } => {
            if update_baseline {
                let count = unsafe_comments::update_baseline(&root)?;
                println!("wrote unsafe-comment baseline with {count} entries");
            } else {
                unsafe_comments::check(&root)?;
                println!("unsafe-comment audit ok");
            }
        }
    }
    Ok(())
}
