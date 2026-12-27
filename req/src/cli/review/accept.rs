//! Accepting suspect links (updating stored fingerprints).

use std::{collections::HashSet, path::PathBuf, process};

use req_core::{AcceptResult, Directory, Hrid, SuspectLink};
use tracing::instrument;
use uuid::Uuid;

use super::Command;
use crate::cli::terminal::Colorize;

/// Exit code when suspect links matching the request remain.
const EXIT_SUSPECT: i32 = 2;
/// Exit code for usage errors (`EX_USAGE` from `sysexits.h`).
const EXIT_USAGE: i32 = 64;

impl Command {
    /// Handle accepting suspect links
    #[instrument]
    pub(super) fn run_accept(self, path: PathBuf) -> anyhow::Result<()> {
        if self.all {
            return self.accept_filtered(path);
        }

        let (Some(child), Some(parent)) = (&self.child, &self.parent) else {
            usage_error("--accept requires either --all or both --child and --parent");
        };
        if self.kind.is_some() {
            usage_error("--kind can only be combined with --accept when --all is given");
        }
        self.accept_single(path, child, parent)
    }

    /// Accept every suspect link matching the filters.
    fn accept_filtered(&self, path: PathBuf) -> anyhow::Result<()> {
        let mut directory = Directory::new(path)?;
        let digits = directory.config().digits();
        let mut suspect_links = directory.suspect_links();
        self.apply_filters(&mut suspect_links);

        if suspect_links.is_empty() {
            println!("No suspect links to accept.");
            return Ok(());
        }

        // There is no fingerprint to accept when the parent isn't loaded.
        let (acceptable, missing): (Vec<_>, Vec<_>) = suspect_links
            .into_iter()
            .partition(|link| directory.find_by_uuid(link.parent_uuid).is_some());

        for link in &missing {
            report_missing_parent(&link.child_hrid, &link.parent_hrid, digits);
        }

        if !acceptable.is_empty() {
            if self.dry_run || !self.yes {
                let file_count = acceptable
                    .iter()
                    .map(|link| link.child_uuid)
                    .collect::<HashSet<_>>()
                    .len();
                println!(
                    "{} accept {} suspect links across {file_count} files:",
                    if self.dry_run { "Would" } else { "Will" },
                    acceptable.len()
                );
                for link in &acceptable {
                    println!(
                        "  {} ← {}",
                        link.child_hrid.display(digits),
                        link.parent_hrid.display(digits)
                    );
                }
            }

            if self.dry_run {
                process::exit(EXIT_SUSPECT);
            }
            if !self.yes {
                crate::cli::prompt_to_proceed()?;
            }

            for link in &acceptable {
                accept_link(&mut directory, link)?;
            }
            directory.flush()?;

            println!(
                "{}",
                format!("✅ Accepted {} suspect links", acceptable.len()).success()
            );
        }

        if !missing.is_empty() {
            eprintln!(
                "{}",
                format!("⚠️  {} suspect links remain", missing.len()).warning()
            );
            process::exit(EXIT_SUSPECT);
        }

        Ok(())
    }

    /// Accept the link between one child and one parent.
    fn accept_single(&self, path: PathBuf, child: &Hrid, parent: &Hrid) -> anyhow::Result<()> {
        let mut directory = Directory::new(path)?;
        let digits = directory.config().digits();

        let Some((child_uuid, parent_uuid)) = find_link(&directory, child, parent) else {
            usage_error(&format!(
                "Unable to find parent {} for child {}",
                parent.display(digits),
                child.display(digits)
            ))
        };

        let Some(link) = directory
            .suspect_links()
            .into_iter()
            .find(|link| link.child_uuid == child_uuid && link.parent_uuid == parent_uuid)
        else {
            println!("No changes: link already up-to-date.");
            return Ok(());
        };

        if directory.find_by_uuid(parent_uuid).is_none() {
            report_missing_parent(child, parent, digits);
            process::exit(EXIT_SUSPECT);
        }

        if self.dry_run || !self.yes {
            println!(
                "Reviewing: {} ← {}",
                child.display(digits),
                parent.display(digits)
            );
            println!("Stored:    {}", link.stored_fingerprint);
            println!("Current:   {}", link.current_fingerprint);
        }
        if self.dry_run {
            process::exit(EXIT_SUSPECT);
        }
        if !self.yes {
            crate::cli::confirm("Accept this link?")?;
        }

        accept_link(&mut directory, &link)?;
        directory.flush()?;
        println!(
            "{}",
            format!(
                "✅ Accepted {} ← {}",
                child.display(digits),
                parent.display(digits)
            )
            .success()
        );

        Ok(())
    }
}

/// Find the link from `child` to `parent` as `(child, parent)` UUIDs.
fn find_link(directory: &Directory, child: &Hrid, parent: &Hrid) -> Option<(Uuid, Uuid)> {
    let child = directory.find_by_hrid(child)?;
    child
        .parents
        .iter()
        .find(|(uuid, stored)| {
            // The stored HRID is outdated if the parent was renamed on disk.
            let current = directory.find_by_uuid(*uuid);
            current.map_or(&stored.hrid, |current| current.hrid) == parent
        })
        .map(|(uuid, _)| (*child.uuid, *uuid))
}

/// Accept exactly the given link.
fn accept_link(directory: &mut Directory, link: &SuspectLink) -> anyhow::Result<AcceptResult> {
    Ok(directory.accept_suspect_link(link.child_hrid.clone(), link.parent_hrid.clone())?)
}

fn report_missing_parent(child: &Hrid, parent: &Hrid, digits: usize) {
    eprintln!(
        "{}",
        format!(
            "⚠️  Cannot accept {} ← {}: parent requirement is missing",
            child.display(digits),
            parent.display(digits)
        )
        .warning()
    );
}

/// Report a usage error and exit.
fn usage_error(message: &str) -> ! {
    eprintln!("{message}");
    process::exit(EXIT_USAGE);
}
