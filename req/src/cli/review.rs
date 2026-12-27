//! The `req review` command: inspect and accept suspect links.
//!
//! Display formatting lives in the `display` submodule and the accept
//! workflow in `accept`; this module holds the CLI surface and shared
//! filtering.

use std::{io::Write, path::PathBuf};

use req_core::{Directory, Hrid, SuspectLink};
use tracing::instrument;

use crate::cli::{parse_hrid, terminal::Colorize};

mod accept;
mod display;

#[derive(Debug, clap::Parser)]
#[allow(clippy::struct_excessive_bools)]
pub struct Command {
    /// Accept suspect links (update fingerprints)
    #[arg(long)]
    accept: bool,

    /// Accept all suspect links matching filters
    #[arg(long, requires = "accept")]
    all: bool,

    /// Skip confirmation prompts when accepting
    #[arg(long, short, requires = "accept")]
    yes: bool,

    /// Show which links would be accepted without changing them (exits with
    /// code 2 if there are any)
    #[arg(long, requires = "accept")]
    dry_run: bool,

    /// Show detailed information including fingerprints and paths
    #[arg(long, conflicts_with = "accept")]
    detail: bool,

    /// Output format (table, json, ndjson)
    #[arg(
        long,
        value_name = "FORMAT",
        default_value = "table",
        conflicts_with = "accept"
    )]
    format: SuspectFormat,

    /// Show summary statistics
    #[arg(long, conflicts_with = "accept")]
    stats: bool,

    /// Quiet mode: output only CHILD PARENT pairs (no headers, no colors)
    #[arg(
        long,
        short,
        conflicts_with = "detail",
        conflicts_with = "stats",
        conflicts_with = "accept"
    )]
    quiet: bool,

    /// Filter by child requirement HRID
    #[arg(long, value_parser = parse_hrid)]
    child: Option<Hrid>,

    /// Filter by parent requirement HRID
    #[arg(long, value_parser = parse_hrid)]
    parent: Option<Hrid>,

    /// Filter by child requirement kind
    #[arg(long)]
    kind: Option<String>,

    /// Group output by field (parent, child, none)
    #[arg(
        long,
        value_name = "FIELD",
        default_value = "none",
        conflicts_with = "accept"
    )]
    group_by: GroupBy,
}

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum)]
enum SuspectFormat {
    #[default]
    Table,
    Json,
    Ndjson,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum GroupBy {
    Parent,
    Child,
    None,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, path: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        // If --accept flag is used, handle accept logic
        if self.accept {
            return self.run_accept(path, out);
        }

        // Otherwise, show suspect links
        let directory = Directory::new(path)?;
        let mut suspect_links = directory.suspect_links();

        self.apply_filters(&mut suspect_links);

        let rows = display::rows(&suspect_links, &directory);

        match self.format {
            // Quiet mode bypasses all formatting
            _ if self.quiet => {
                for row in &rows {
                    writeln!(out, "{} {}", row.child.hrid, row.parent.hrid)?;
                }
            }
            SuspectFormat::Json => display::write_json(&rows, out)?,
            SuspectFormat::Ndjson => {
                for row in &rows {
                    writeln!(out, "{}", serde_json::to_string(row)?)?;
                }
            }
            SuspectFormat::Table if rows.is_empty() => {
                if self.child.is_some() || self.parent.is_some() || self.kind.is_some() {
                    writeln!(out, "No suspect links matched the specified filters.")?;
                } else {
                    writeln!(out, "{}", "✅ No suspect links detected.".success())?;
                }
            }
            SuspectFormat::Table => {
                if self.stats {
                    display::write_stats(&rows, out)?;
                }
                match self.group_by {
                    _ if self.detail => display::write_detail(&rows, out)?,
                    GroupBy::None => display::write_table(&rows, out)?,
                    GroupBy::Parent => display::write_groups(
                        "Parent",
                        "parents",
                        &rows,
                        |row| (&row.parent, &row.child),
                        out,
                    )?,
                    GroupBy::Child => display::write_groups(
                        "Child",
                        "children",
                        &rows,
                        |row| (&row.child, &row.parent),
                        out,
                    )?,
                }
            }
        }

        // Exit with code 2 to indicate suspect links exist (for CI)
        if !suspect_links.is_empty() {
            std::process::exit(2);
        }
        Ok(())
    }

    /// Apply the `--child`, `--parent`, and `--kind` filters in place.
    fn apply_filters(&self, suspect_links: &mut Vec<SuspectLink>) {
        if let Some(ref child_filter) = self.child {
            suspect_links.retain(|link| &link.child_hrid == child_filter);
        }
        if let Some(ref parent_filter) = self.parent {
            suspect_links.retain(|link| &link.parent_hrid == parent_filter);
        }
        if let Some(ref kind_filter) = self.kind {
            // Normalize to uppercase for comparison (kinds are stored
            // uppercase)
            let kind_upper = kind_filter.to_uppercase();
            suspect_links.retain(|link| link.child_hrid.kind() == kind_upper);
        }
    }
}
