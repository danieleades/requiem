//! The `req kind add` subcommand: add a kind to the allowed list.

use std::path::Path;

use requiem_core::domain::hrid::KindString;
use tracing::instrument;

use crate::cli::{parse_kind, terminal::Colorize};

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// The kinds to add (e.g., USR, SYS, TST)
    #[arg(num_args = 1.., value_parser = parse_kind)]
    kinds: Vec<KindString>,

    /// Optional description to attach to these kinds
    #[arg(short, long)]
    description: Option<String>,
}

impl Command {
    #[instrument]
    pub fn run(self, config_path: &Path) -> anyhow::Result<()> {
        // Load config
        let mut config = if config_path.exists() {
            requiem_core::Config::load(config_path).map_err(|e| anyhow::anyhow!("{e}"))?
        } else {
            anyhow::bail!(
                "Repository not initialized. Run 'req init' first or ensure you're in a \
                 requirements repository"
            );
        };

        // Add kinds
        let mut added = Vec::new();
        let mut already_exists = Vec::new();
        let mut touched = Vec::new();

        for kind in self.kinds {
            let kind = kind.to_string();
            touched.push(kind.clone());
            if config.add_kind(&kind) {
                added.push(kind);
            } else {
                already_exists.push(kind);
            }
        }

        if let Some(description) = self.description.clone() {
            for kind in &touched {
                config.set_kind_description(kind, Some(description.clone()));
            }
        }

        // Save config if any kinds were added
        if !added.is_empty() || self.description.is_some() {
            config
                .save(config_path)
                .map_err(|e| anyhow::anyhow!("{e}"))?;

            if !added.is_empty() {
                println!(
                    "{}",
                    format!("✅ Added {} kind(s): {}", added.len(), added.join(", ")).success()
                );
            }
            if let Some(description) = &self.description {
                println!(
                    "{}",
                    format!(
                        "ℹ️  Description set for: {} ({description})",
                        touched.join(", ")
                    )
                    .dim()
                );
            }
        }

        if !already_exists.is_empty() {
            println!(
                "{}",
                format!("ℹ️  Already registered: {}", already_exists.join(", ")).dim()
            );
        }

        Ok(())
    }
}
