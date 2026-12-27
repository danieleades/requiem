//! The `req delete` command: delete a requirement.

use std::{
    io::{self, Write},
    path::PathBuf,
};

use req_core::{
    Directory, Hrid,
    storage::directory::{DeleteMode, DeleteRequirementError},
};
use tracing::instrument;

use crate::cli::{parse_hrid, prompt_to_proceed, terminal::Colorize};

#[derive(Debug, clap::Parser)]
#[allow(clippy::struct_excessive_bools)]
pub struct Command {
    /// The human-readable ID of the requirement to delete
    #[clap(value_parser = parse_hrid)]
    hrid: Hrid,

    /// Delete requirement and orphaned descendants (children with no other
    /// parents)
    #[arg(long)]
    cascade: bool,

    /// Delete requirement and unlink from children (children remain)
    #[arg(long, conflicts_with = "cascade")]
    orphan: bool,

    /// Show what would be deleted without deleting
    #[arg(long)]
    dry_run: bool,

    /// Skip confirmation prompts
    #[arg(long, short)]
    yes: bool,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let mut directory = Directory::new(root)?;
        let digits = directory.config().digits();

        let mode = if self.cascade {
            DeleteMode::Cascade
        } else if self.orphan {
            DeleteMode::Orphan
        } else {
            DeleteMode::Refuse
        };
        let deletion = match directory.plan_deletion(&self.hrid, mode) {
            Err(DeleteRequirementError::HasChildren { hrid, children, .. }) => {
                writeln!(io::stderr(), "{} has children:", hrid.display(digits))?;
                for child in &children {
                    writeln!(io::stderr(), "  • {}", child.display(digits))?;
                }
                writeln!(
                    io::stderr(),
                    "\n{}",
                    "Use --cascade to delete with orphaned descendants, or --orphan to unlink \
                     children"
                        .dim()
                )?;
                anyhow::bail!("Cannot delete requirement with children");
            }
            result => result?,
        };

        if self.dry_run || !self.yes {
            let verb = if self.dry_run { "Would" } else { "Will" };
            writeln!(out, "{verb} delete:")?;
            for hrid in &deletion.deleted {
                writeln!(out, "  • {}", hrid.display(digits))?;
            }
            if !deletion.unlinked.is_empty() {
                writeln!(out, "\n{verb} keep, but unlink from deleted parents:")?;
                for hrid in &deletion.unlinked {
                    writeln!(out, "  • {}", hrid.display(digits))?;
                }
            }
            writeln!(
                out,
                "\nTotal: {} to delete, {} to unlink",
                deletion.deleted.len(),
                deletion.unlinked.len()
            )?;
        }
        if self.dry_run {
            return Ok(());
        }
        if !self.yes {
            prompt_to_proceed()?;
        }

        directory.delete(&deletion)?;
        directory.flush()?;

        writeln!(
            out,
            "{}",
            format!("✅ Deleted {} requirement(s)", deletion.deleted.len()).success()
        )?;
        Ok(())
    }
}
