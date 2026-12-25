use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use quire_dist::{module_archive, module_entry, verify_binary_version};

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
    }
}
