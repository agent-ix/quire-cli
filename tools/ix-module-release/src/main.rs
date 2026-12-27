use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use ix_module_release::{package, propose};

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
        /// A program that the binary starts from its own directory. It is read
        /// beside each binary. Repeat for more.
        #[arg(long, value_name = "NAME")]
        beside: Vec<String>,
        /// `os/arch=binary`, once per platform.
        #[arg(required = true)]
        binaries: Vec<String>,
    },
    /// Record a release and its packages in an `agent-plugins` checkout.
    Propose {
        /// The `ix-index.json` of the release, with its packages beside it.
        #[arg(long)]
        index: PathBuf,
        /// `catalog.json` of the checkout, changed in place. Packages go beside it.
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
            beside,
            binaries,
        } => package(&module, &version, &out, &binaries, &beside).map(drop),
        Command::Propose { index, source_list } => propose(&source_list, &index),
    }
}
