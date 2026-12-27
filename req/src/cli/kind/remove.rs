//! The `req kind remove` subcommand: remove a kind from the allowed list.

use std::{io::Write, path::Path};

use tracing::instrument;

use crate::cli::terminal::Colorize;

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// The kinds to remove
    #[arg(num_args = 1..)]
    kinds: Vec<String>,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, config_path: &Path, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        let directory = super::load(config_path, root)?;
        let mut config = directory.config().clone();

        // Remove kinds
        let mut removed = Vec::new();
        let mut not_found = Vec::new();

        for kind in self.kinds {
            let kind_upper = kind.to_uppercase();
            if config.remove_kind(&kind_upper) {
                removed.push(kind_upper);
            } else {
                not_found.push(kind_upper);
            }
        }

        let in_use = Vec::from_iter(directory.kinds_disallowed_by(&config));
        if !in_use.is_empty() {
            anyhow::bail!(
                "Cannot remove kinds that are in use: {}\nDelete or rename their requirements \
                 first",
                in_use.join(", ")
            );
        }

        // Save config if any kinds were removed
        if !removed.is_empty() {
            config
                .save(config_path)
                .map_err(|e| anyhow::anyhow!("{e}"))?;

            writeln!(
                out,
                "{}",
                format!(
                    "✅ Removed {} kind(s): {}",
                    removed.len(),
                    removed.join(", ")
                )
                .success()
            )?;
        }

        if !not_found.is_empty() {
            writeln!(
                out,
                "{}",
                format!("ℹ️  Not found: {}", not_found.join(", ")).dim()
            )?;
        }

        Ok(())
    }
}
