use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use quire_dist::{module_archive, module_entry, module_proposal, verify_binary_version};

#[derive(Debug, Parser)]
#[command(about = "Repository-local quire-cli release tooling")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Verify one executable's `--version` output.
    VerifyBinary {
        #[arg(long)]
        version: String,
        #[arg(long)]
        binary: PathBuf,
    },
    /// Write one platform's `ix` module archive.
    ModuleArchive {
        #[arg(long)]
        version: String,
        #[arg(long)]
        binary: PathBuf,
        #[arg(long, default_value = "module/ix-module.toml")]
        manifest: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Write the catalog entry that proposes this release.
    ModuleEntry {
        #[arg(long)]
        version: String,
        #[arg(long, default_value = "module/ix-module.toml")]
        manifest: PathBuf,
        #[arg(long, default_value = "module/dependencies.json")]
        dependencies: PathBuf,
        /// `os/arch=archive`, once per platform.
        #[arg(long = "artifact", required = true)]
        artifacts: Vec<String>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Record a release in an `agent-plugins` checkout, ready for a pull request.
    ModuleProposal {
        /// The catalog entry of the release, of quire or of another module.
        #[arg(long)]
        entry: PathBuf,
        /// `catalog.json` of the checkout, changed in place.
        #[arg(long)]
        source_list: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::VerifyBinary { version, binary } => verify_binary_version(&version, &binary),
        Command::ModuleArchive {
            version,
            binary,
            manifest,
            out,
        } => module_archive(&manifest, &version, &binary, &out).map(drop),
        Command::ModuleEntry {
            version,
            manifest,
            dependencies,
            artifacts,
            out,
        } => {
            let entry = module_entry(&manifest, &version, &dependencies, &artifacts)?;
            Ok(std::fs::write(out, entry)?)
        }
        Command::ModuleProposal { entry, source_list } => {
            let read = |path: &PathBuf| {
                std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
            };
            let proposed = module_proposal(&read(&source_list)?, &read(&entry)?)?;
            Ok(std::fs::write(source_list, proposed)?)
        }
    }
}
