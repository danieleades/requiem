//! Accepting suspect links (updating stored fingerprints).

use std::{
    collections::HashSet,
    io::{self, Write},
    path::PathBuf,
};

use anyhow::bail;
use req_core::{AcceptResult, Directory, Hrid, SuspectLink};
use tracing::instrument;
use uuid::Uuid;

use super::Command;
use crate::cli::{
    exit::{Outcome, Stop},
    terminal::Colorize,
};

impl Command {
    /// Handle accepting suspect links
    #[instrument(skip(out))]
    pub(super) fn run_accept(self, path: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        if self.all {
            return self.accept_filtered(path, out);
        }

        let (Some(child), Some(parent)) = (&self.child, &self.parent) else {
            bail!(Stop::Usage(
                "--accept requires either --all or both --child and --parent".to_string()
            ));
        };
        if self.kind.is_some() {
            bail!(Stop::Usage(
                "--kind can only be combined with --accept when --all is given".to_string()
            ));
        }
        self.accept_single(path, child, parent, out)
    }

    /// Accept every suspect link matching the filters.
    fn accept_filtered(&self, path: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        let mut directory = Directory::new(path)?;
        let digits = directory.config().digits();
        let mut suspect_links = directory.suspect_links();
        self.apply_filters(&mut suspect_links);

        if suspect_links.is_empty() {
            writeln!(out, "No suspect links to accept.")?;
            return Ok(Outcome::Success);
        }

        // There is no fingerprint to accept when the parent isn't loaded.
        let (acceptable, missing): (Vec<_>, Vec<_>) = suspect_links
            .into_iter()
            .partition(|link| directory.find_by_uuid(link.parent_uuid).is_some());

        for link in &missing {
            report_missing_parent(&link.child_hrid, &link.parent_hrid, digits)?;
        }

        if !acceptable.is_empty() {
            if self.dry_run || !self.yes {
                let file_count = acceptable
                    .iter()
                    .map(|link| link.child_uuid)
                    .collect::<HashSet<_>>()
                    .len();
                writeln!(
                    out,
                    "{} accept {} suspect links across {file_count} files:",
                    if self.dry_run { "Would" } else { "Will" },
                    acceptable.len()
                )?;
                for link in &acceptable {
                    writeln!(
                        out,
                        "  {} ← {}",
                        link.child_hrid.display(digits),
                        link.parent_hrid.display(digits)
                    )?;
                }
            }

            if self.dry_run {
                return Ok(Outcome::IssuesFound);
            }
            if !self.yes {
                crate::cli::prompt_to_proceed()?;
            }

            for link in &acceptable {
                accept_link(&mut directory, link)?;
            }
            directory.flush()?;

            writeln!(
                out,
                "{}",
                format!("✅ Accepted {} suspect links", acceptable.len()).success()
            )?;
        }

        if !missing.is_empty() {
            writeln!(
                io::stderr(),
                "{}",
                format!("⚠️  {} suspect links remain", missing.len()).warning()
            )?;
            return Ok(Outcome::IssuesFound);
        }

        Ok(Outcome::Success)
    }

    /// Accept the link between one child and one parent.
    fn accept_single(
        &self,
        path: PathBuf,
        child: &Hrid,
        parent: &Hrid,
        out: &mut impl Write,
    ) -> anyhow::Result<Outcome> {
        let mut directory = Directory::new(path)?;
        let digits = directory.config().digits();

        let Some((child_uuid, parent_uuid)) = find_link(&directory, child, parent) else {
            bail!(Stop::Usage(format!(
                "Unable to find parent {} for child {}",
                parent.display(digits),
                child.display(digits)
            )));
        };

        let Some(link) = directory
            .suspect_links()
            .into_iter()
            .find(|link| link.child_uuid == child_uuid && link.parent_uuid == parent_uuid)
        else {
            writeln!(out, "No changes: link already up-to-date.")?;
            return Ok(Outcome::Success);
        };

        if directory.find_by_uuid(parent_uuid).is_none() {
            report_missing_parent(child, parent, digits)?;
            return Ok(Outcome::IssuesFound);
        }

        if self.dry_run || !self.yes {
            writeln!(
                out,
                "Reviewing: {} ← {}",
                child.display(digits),
                parent.display(digits)
            )?;
            writeln!(out, "Stored:    {}", link.stored_fingerprint)?;
            writeln!(out, "Current:   {}", link.current_fingerprint)?;
        }
        if self.dry_run {
            return Ok(Outcome::IssuesFound);
        }
        if !self.yes {
            crate::cli::confirm("Accept this link?")?;
        }

        accept_link(&mut directory, &link)?;
        directory.flush()?;
        writeln!(
            out,
            "{}",
            format!(
                "✅ Accepted {} ← {}",
                child.display(digits),
                parent.display(digits)
            )
            .success()
        )?;

        Ok(Outcome::Success)
    }
}

/// Find the link from `child` to `parent` as `(child, parent)` UUIDs.
fn find_link(directory: &Directory, child: &Hrid, parent: &Hrid) -> Option<(Uuid, Uuid)> {
    let child = directory.find_by_hrid(child)?;
    directory
        .parents(child.uuid)
        .into_iter()
        .find(|link| link.hrid == parent)
        .map(|link| (child.uuid, link.uuid))
}

/// Accept exactly the given link.
fn accept_link(directory: &mut Directory, link: &SuspectLink) -> anyhow::Result<AcceptResult> {
    Ok(directory.accept_suspect_link(link.child_hrid.clone(), link.parent_hrid.clone())?)
}

fn report_missing_parent(child: &Hrid, parent: &Hrid, digits: usize) -> io::Result<()> {
    writeln!(
        io::stderr(),
        "{}",
        format!(
            "⚠️  Cannot accept {} ← {}: parent requirement is missing",
            child.display(digits),
            parent.display(digits)
        )
        .warning()
    )
}
