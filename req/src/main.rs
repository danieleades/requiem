//! Plain-text Requirements Management
//!
//! Requirements are markdown documents stored in a directory.

use clap::Parser;

mod cli;

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "unstable-hrid-completion")]
    cli::complete::hrids::run_if_requested();

    let cli = cli::Cli::parse();
    cli.run()
}
