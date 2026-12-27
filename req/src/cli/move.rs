//! The `req move` command: move a requirement to a new file path.

use std::{
    io::Write,
    path::{Path, PathBuf},
};

use req_core::{Directory, Hrid};
use tracing::instrument;

use crate::cli::{parse_hrid, terminal::Colorize};

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// The HRID of the requirement to move
    #[clap(value_parser = parse_hrid)]
    hrid: Hrid,

    /// The new file path (relative to repository root)
    new_path: PathBuf,

    /// Skip confirmation prompts
    #[arg(long, short)]
    yes: bool,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        let mut directory = Directory::new(root.to_path_buf())?;
        let digits = directory.config().digits();

        // Find the requirement
        let Some(req) = directory.find_by_hrid(&self.hrid) else {
            anyhow::bail!("Requirement {} not found", self.hrid.display(digits));
        };

        // Get current path
        let old_path = directory.path_for(&self.hrid).ok_or_else(|| {
            anyhow::anyhow!("Cannot find current path for {}", self.hrid.display(digits))
        })?;

        // Make new path absolute if relative
        let new_path = if self.new_path.is_absolute() {
            self.new_path.clone()
        } else {
            root.join(&self.new_path)
        };

        // Refuse invalid moves before asking for confirmation
        let (new_path, new_hrid) = directory.check_move_requirement(&self.hrid, new_path)?;

        // Check if children exist
        let children = directory.children_of(&self.hrid);

        // Show confirmation if --yes not specified
        if !self.yes {
            writeln!(
                out,
                "Moving {} from {} to {}",
                self.hrid.display(digits),
                old_path.strip_prefix(root).unwrap_or(old_path).display(),
                self.new_path.display()
            )?;
            writeln!(out, "  Title: {}", req.content.title)?;

            if new_hrid != self.hrid {
                writeln!(
                    out,
                    "\n{} HRID will change: {} → {}",
                    "⚠️".warning(),
                    self.hrid.display(digits),
                    new_hrid.display(digits)
                )?;

                if !children.is_empty() {
                    writeln!(
                        out,
                        "   {} will be updated in {} children",
                        "Parent HRID".dim(),
                        children.len()
                    )?;
                }
            }

            super::prompt_to_proceed()?;
        }

        // Perform move
        let children_updated = directory.move_requirement(&self.hrid, new_path.clone())?;

        // Create parent directories if needed
        if let Some(parent) = new_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        directory.flush()?;

        writeln!(
            out,
            "{}",
            format!(
                "✅ Moved {} to {}",
                self.hrid.display(digits),
                self.new_path.display()
            )
            .success()
        )?;

        if let Some(children) = children_updated
            && !children.is_empty()
        {
            writeln!(
                out,
                "{}",
                format!(
                    "   Updated HRID {} → {} in {} children",
                    self.hrid.display(digits),
                    new_hrid.display(digits),
                    children.len()
                )
                .dim()
            )?;
        }

        Ok(())
    }
}
