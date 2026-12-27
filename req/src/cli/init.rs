//! The `req init` command: initialize a new requirements repository.

use std::{fs, io::Write, path::Path};

use req_core::domain::hrid::KindString;
use tracing::instrument;

use crate::cli::parse_kind;

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// Requirement kinds to create templates for
    #[arg(long, value_name = "KIND", num_args = 1.., value_parser = parse_kind)]
    kinds: Vec<KindString>,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        // Create .req directory
        let req_dir = root.join(".req");
        if req_dir.exists() {
            anyhow::bail!("Repository already initialized (found existing .req directory)");
        }

        fs::create_dir_all(&req_dir)
            .map_err(|e| anyhow::anyhow!("Failed to create .req directory: {e}"))?;

        // Create config.toml with defaults (no kinds configured)
        let config_path = req_dir.join("config.toml");
        let config = req_core::Config::default();
        config
            .save(&config_path)
            .map_err(|e| anyhow::anyhow!("Failed to create config.toml: {e}"))?;

        // Create templates directory
        let templates_dir = req_dir.join("templates");
        fs::create_dir_all(&templates_dir)
            .map_err(|e| anyhow::anyhow!("Failed to create templates directory: {e}"))?;

        // Create templates for specified kinds
        let mut created_templates = Vec::new();
        for kind in &self.kinds {
            let template_path = templates_dir.join(format!("{kind}.md"));

            fs::File::create(&template_path)
                .map_err(|e| anyhow::anyhow!("Failed to create {kind} template: {e}"))?;

            created_templates.push(kind);
        }

        writeln!(
            out,
            "Initialized requirements repository in {}",
            root.display()
        )?;
        writeln!(out, "  Created: .req/config.toml")?;
        writeln!(out, "  Created: .req/templates/ (empty)")?;
        if !created_templates.is_empty() {
            for kind in &created_templates {
                writeln!(out, "  Created: .req/templates/{kind}.md")?;
            }
        }

        writeln!(out)?;
        writeln!(out, "Next steps:")?;
        if created_templates.is_empty() {
            writeln!(out, "  req kind add USR SYS  # Register requirement kinds")?;
            writeln!(out, "  req create USR --title \"Your First Requirement\"")?;
        } else {
            writeln!(
                out,
                "  req create {} --title \"Your First Requirement\"",
                created_templates[0]
            )?;
        }

        Ok(())
    }
}
