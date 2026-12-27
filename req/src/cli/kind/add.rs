//! The `req kind add` subcommand: add a kind to the allowed list.

use std::{io::Write, path::Path};

use req_core::domain::hrid::KindString;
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
    #[instrument(skip(out))]
    pub fn run(self, config_path: &Path, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        let directory = super::load(config_path, root)?;
        let mut config = directory.config().clone();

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

        // Adding the first allowed kind disallows all others.
        let in_use = Vec::from_iter(directory.kinds_disallowed_by(&config));
        if !in_use.is_empty() {
            anyhow::bail!(
                "Kinds in use would no longer be allowed: {}\nAdd them too: req kind add {} {}",
                in_use.join(", "),
                touched.join(" "),
                in_use.join(" ")
            );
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
                writeln!(
                    out,
                    "{}",
                    format!("✅ Added {} kind(s): {}", added.len(), added.join(", ")).success()
                )?;
            }
            if let Some(description) = &self.description {
                writeln!(
                    out,
                    "{}",
                    format!(
                        "ℹ️  Description set for: {} ({description})",
                        touched.join(", ")
                    )
                    .dim()
                )?;
            }
        }

        if !already_exists.is_empty() {
            writeln!(
                out,
                "{}",
                format!("ℹ️  Already registered: {}", already_exists.join(", ")).dim()
            )?;
        }

        Ok(())
    }
}
