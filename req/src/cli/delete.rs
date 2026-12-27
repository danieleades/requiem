//! The `req delete` command: delete a requirement.

use std::{
    collections::BTreeSet,
    io::{self, Write},
    path::PathBuf,
};

use req_core::{Directory, Hrid};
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

        // Find the requirement
        let Some(req) = directory.find_by_hrid(&self.hrid) else {
            anyhow::bail!("Requirement {} not found", self.hrid.display(digits));
        };

        let hrid = req.hrid.clone();
        let children = directory.children_of(&hrid);

        if !children.is_empty() && !self.cascade && !self.orphan {
            writeln!(io::stderr(), "{} has children:", hrid.display(digits))?;
            for child in &children {
                writeln!(io::stderr(), "  • {}", child.display(digits))?;
            }
            writeln!(
                io::stderr(),
                "\n{}",
                "Use --cascade to delete with orphaned descendants, or --orphan to unlink children"
                    .dim()
            )?;
            anyhow::bail!("Cannot delete requirement with children");
        }

        let to_delete = if self.cascade {
            directory.find_orphaned_descendants(&hrid)
        } else {
            vec![hrid]
        };

        if self.dry_run || !self.yes {
            let to_unlink: BTreeSet<Hrid> = to_delete
                .iter()
                .flat_map(|hrid| directory.children_of(hrid))
                .filter(|child| !to_delete.contains(child))
                .collect();

            let verb = if self.dry_run { "Would" } else { "Will" };
            writeln!(out, "{verb} delete:")?;
            for hrid in &to_delete {
                writeln!(out, "  • {}", hrid.display(digits))?;
            }
            if !to_unlink.is_empty() {
                writeln!(out, "\n{verb} keep, but unlink from deleted parents:")?;
                for hrid in &to_unlink {
                    writeln!(out, "  • {}", hrid.display(digits))?;
                }
            }
            writeln!(
                out,
                "\nTotal: {} to delete, {} to unlink",
                to_delete.len(),
                to_unlink.len()
            )?;
        }
        if self.dry_run {
            return Ok(());
        }
        if !self.yes {
            prompt_to_proceed()?;
        }

        // Unlinking the children first allows deleting in any order.
        for hrid in &to_delete {
            directory.delete_and_orphan(hrid)?;
        }
        directory.flush()?;

        writeln!(
            out,
            "{}",
            format!("✅ Deleted {} requirement(s)", to_delete.len()).success()
        )?;
        Ok(())
    }
}
