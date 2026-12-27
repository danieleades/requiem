//! The `req sync` command: synchronize parent HRIDs and file paths.

use std::{io::Write, path::PathBuf};

use req_core::Directory;
use tracing::instrument;

use crate::cli::{exit::Outcome, terminal::Colorize};

/// What to synchronize
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum SyncWhat {
    /// Update parent HRIDs in child requirements (default)
    Parents,
    /// Move files to canonical locations
    Paths,
    /// Update both parent HRIDs and file paths
    All,
}

#[derive(Debug, clap::Parser)]
#[allow(clippy::struct_excessive_bools)]
pub struct Command {
    /// What to synchronize
    #[arg(long, default_value = "parents")]
    what: SyncWhat,

    /// Check for drift without making changes (exits with code 2 if drift
    /// found)
    #[arg(long)]
    check: bool,

    /// Show what would be changed without making changes
    #[arg(long)]
    dry_run: bool,

    /// Skip the confirmation prompt before moving files
    #[arg(long, short)]
    yes: bool,

    /// Suppress output, except for the confirmation prompt
    #[arg(long, short)]
    quiet: bool,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        let mut directory = Directory::new(root)?;
        let stale = match self.what {
            SyncWhat::Parents | SyncWhat::All => directory.check_hrid_drift(),
            SyncWhat::Paths => Vec::new(),
        };
        let misplaced = match self.what {
            SyncWhat::Paths | SyncWhat::All => directory.check_path_drift(),
            SyncWhat::Parents => Vec::new(),
        };

        if stale.is_empty() && misplaced.is_empty() {
            if !self.quiet {
                writeln!(out, "{}", "✅ Nothing to synchronize.".success())?;
            }
            return Ok(Outcome::Success);
        }

        // Report conflicts before showing a plan that can't be carried out.
        if !self.check && !misplaced.is_empty() {
            directory.check_sync_paths()?;
        }

        let confirm = !(self.check || self.dry_run || self.yes || misplaced.is_empty());
        if confirm || !self.quiet {
            let digits = directory.config().digits();
            if !stale.is_empty() {
                writeln!(
                    out,
                    "Outdated parent HRIDs in {} requirements:",
                    stale.len()
                )?;
                for hrid in &stale {
                    writeln!(out, "  • {}", hrid.display(digits))?;
                }
            }
            if !misplaced.is_empty() {
                writeln!(out, "Misplaced files: {}", misplaced.len())?;
                for (hrid, from, to) in &misplaced {
                    let hrid = hrid.display(digits);
                    writeln!(out, "  • {hrid}: {} → {}", from.display(), to.display())?;
                }
            }
        }

        if self.check {
            return Ok(Outcome::IssuesFound);
        }
        if self.dry_run {
            return Ok(Outcome::Success);
        }
        if confirm {
            super::prompt_to_proceed()?;
        }

        // Moving is the step more likely to fail, so it comes first.
        if !misplaced.is_empty() {
            directory.sync_paths()?;
        }
        if !stale.is_empty() {
            directory.update_hrids();
            directory.flush()?;
        }
        if !self.quiet {
            writeln!(out, "{}", "✅ Synchronized.".success())?;
        }
        Ok(Outcome::Success)
    }
}
