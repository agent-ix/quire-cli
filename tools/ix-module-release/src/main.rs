use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use ix_marketplace::CatalogIndex;
use ix_module_release::{package, propose, read};

#[derive(Debug, Parser)]
#[command(about = "Package a released CLI as an ix module and propose its release")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Write the package of each platform and the index that lists them.
    Package {
        #[arg(long)]
        version: String,
        /// Directory of `ix-module.toml`, `ix-module-test.toml` and `dependencies.json`.
        #[arg(long, default_value = "module")]
        module: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// `os/arch=binary`, once per platform.
        #[arg(required = true)]
        binaries: Vec<String>,
    },
    /// Record a release in an `agent-plugins` checkout, ready for a pull request.
    Propose {
        /// The `ix-index.json` of the release.
        #[arg(long)]
        index: PathBuf,
        /// `catalog.json` of the checkout, changed in place.
        #[arg(long)]
        source_list: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Package {
            version,
            module,
            out,
            binaries,
        } => package(&module, &version, &out, &binaries).map(drop),
        Command::Propose { index, source_list } => {
            let proposed = propose(&read(&source_list)?, &CatalogIndex::read_file(&index)?)?;
            Ok(std::fs::write(source_list, proposed)?)
        }
    }
}
