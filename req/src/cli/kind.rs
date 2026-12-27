//! The `req kind` command: manage requirement kinds.

use std::{io::Write, path::Path};

use req_core::{Directory, storage::config_path};
use tracing::instrument;

mod add;
mod list;
mod remove;

#[derive(Debug, clap::Parser)]
pub struct Command {
    #[command(subcommand)]
    command: KindCommand,
}

#[derive(Debug, clap::Parser)]
enum KindCommand {
    /// Add one or more requirement kinds to the allowed list
    Add(add::Command),

    /// Remove one or more requirement kinds from the allowed list
    Remove(remove::Command),

    /// List all registered requirement kinds
    List,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        match self.command {
            KindCommand::Add(add) => add.run(root, out),
            KindCommand::Remove(remove) => remove.run(root, out),
            KindCommand::List => list::run(root, out),
        }
    }
}

/// Load the store leniently, so that its allowed kinds can be repaired.
fn load(root: &Path) -> anyhow::Result<Directory> {
    if !config_path(root).exists() {
        anyhow::bail!(
            "Repository not initialized. Run 'req init' first or ensure you're in a requirements \
             repository"
        );
    }
    Ok(Directory::load_lenient(root.to_path_buf())?.directory)
}
