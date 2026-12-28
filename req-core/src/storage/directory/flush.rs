//! Persisting pending changes back to disk.

use std::{collections::HashSet, fmt, io, path::PathBuf};

use nonempty::NonEmpty;
use rayon::iter::{Either, IntoParallelRefIterator, ParallelIterator};
use uuid::Uuid;

use super::{Directory, read::Unsaved};
use crate::{domain::Hrid, storage::MarkdownRequirement};

/// Error type for flush failures.
#[derive(Debug, thiserror::Error)]
pub struct FlushError {
    failures: NonEmpty<(PathBuf, io::Error)>,
}

impl fmt::Display for FlushError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const MAX_DISPLAY: usize = 5;

        write!(f, "failed to flush requirements: ")?;

        let total = self.failures.len();

        let displayed_paths: Vec<String> = self
            .failures
            .iter()
            .take(MAX_DISPLAY)
            .map(|(p, e)| format!("{} ({e})", p.display()))
            .collect();

        let msg = displayed_paths.join(", ");

        if total <= MAX_DISPLAY {
            write!(f, "{msg}")
        } else {
            write!(f, "{msg}... (and {} more)", total - MAX_DISPLAY)
        }
    }
}

impl Directory {
    /// Persist all unsaved requirements to disk.
    ///
    /// Returns the HRIDs of the requirements that were written.
    ///
    /// # Errors
    ///
    /// Returns an error containing the paths that failed to flush alongside the
    /// underlying IO error.
    pub fn flush(&mut self) -> Result<Vec<Hrid>, FlushError> {
        let digits = self.config.digits();

        // Requirements may have been removed since they were changed.
        self.unsaved
            .retain(|uuid, _| self.tree.get(*uuid).is_some());

        // Phase 1: read the rest of each requirement, before any file changes.
        // Current parent HRIDs are always written.
        for uuid in self.unsaved.keys() {
            self.tree.refresh_parent_hrids(*uuid);
        }
        let (unreadable, read): (Vec<_>, Vec<_>) = self
            .unsaved
            .par_iter()
            .filter_map(|(uuid, _)| self.tree.get(*uuid))
            .map(|outline| self.read(outline))
            .partition_map(Either::from);
        let unreadable = unreadable
            .into_iter()
            .map(|error| (error.path().clone(), io::Error::other(error)))
            .collect();
        if let Some(failures) = NonEmpty::from_vec(unreadable) {
            return Err(FlushError { failures });
        }

        let mut failures: Vec<(PathBuf, io::Error)> = Vec::new();
        let mut flushed = Vec::new();
        let mut writes: Vec<(Uuid, MarkdownRequirement, PathBuf)> = read
            .into_iter()
            .map(|requirement| {
                let uuid = requirement.uuid();
                (uuid, requirement.into(), self.paths[&uuid].clone())
            })
            .collect();
        // Deterministic write order (and hence deterministic flushed output).
        writes.sort_by(|a, b| a.2.cmp(&b.2));

        // Phase 2: perform all writes (each atomic). A failure must not abort
        // the flush: skipping the reconciliation phase after a rename would
        // leave two files with the same UUID and wedge the next load.
        for (uuid, requirement, path) in writes {
            match requirement.save_to_path(&path, digits) {
                Ok(()) => {
                    self.unsaved.remove(&uuid);
                    flushed.push(requirement.hrid);
                }
                Err(err) => {
                    failures.push((path, err));
                    // Another requirement may have replaced its old file.
                    self.unsaved
                        .insert(uuid, Unsaved::InMemory(requirement.into()));
                }
            }
        }

        // Phase 3: reconcile and process deletions. A queued deletion is
        // dropped (not executed) when its path is now the live location of
        // some requirement (e.g. another requirement was renamed onto the
        // deleted HRID, or a move landed back on the same path).
        let live_paths: HashSet<&PathBuf> = self.paths.values().collect();
        if failures.is_empty() {
            let mut deferred: HashSet<PathBuf> = HashSet::new();
            for path in self.deletions.drain() {
                if live_paths.contains(&path) {
                    continue;
                }
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    // Already gone: the deletion's goal is achieved.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => {
                        failures.push((path.clone(), e));
                        deferred.insert(path);
                    }
                }
            }
            self.deletions = deferred;
        } else {
            // Never remove files while the store is partially written: e.g.
            // deleting an orphaned parent's file while a child's rewrite
            // failed would strand on-disk references to a missing
            // requirement. Stale deletions are dropped; the rest stay queued
            // so a retried flush converges.
            self.deletions.retain(|path| !live_paths.contains(path));
        }

        if let Some(failures) = NonEmpty::from_vec(failures) {
            return Err(FlushError { failures });
        }
        Ok(flushed)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::{
        super::{DeleteMode, setup_temp_directory},
        *,
    };

    #[test]
    fn rename_after_flush_removes_old_file() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir.add_requirement("REQ", String::new()).unwrap();
        dir.flush().unwrap();

        let old_path = dir.root.join("REQ-001.md");
        assert!(old_path.exists());

        let new_hrid = Hrid::from_str("SYS-001").unwrap();
        dir.rename_requirement(req.hrid(), &new_hrid).unwrap();
        dir.flush().unwrap();

        assert!(!old_path.exists(), "stale file must be deleted on flush");
        assert!(dir.root.join("SYS-001.md").exists());

        // The store must reload cleanly (no duplicate UUIDs on disk).
        let reloaded = Directory::new(dir.root.clone()).unwrap();
        assert!(reloaded.find_by_hrid(&new_hrid).is_some());
    }

    #[test]
    fn rename_before_first_flush_leaves_single_file() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir.add_requirement("REQ", String::new()).unwrap();

        // Rename before the original file was ever written.
        let new_hrid = Hrid::from_str("SYS-001").unwrap();
        dir.rename_requirement(req.hrid(), &new_hrid).unwrap();
        dir.flush().unwrap();

        assert!(!dir.root.join("REQ-001.md").exists());
        assert!(dir.root.join("SYS-001.md").exists());
        assert!(Directory::new(dir.root.clone()).is_ok());
    }

    #[test]
    fn rename_onto_deleted_hrid_keeps_new_file() {
        let (_tmp, mut dir) = setup_temp_directory();
        let doomed = dir.add_requirement("REQ", String::new()).unwrap();
        let survivor = dir.add_requirement("REQ", String::new()).unwrap();
        dir.flush().unwrap();

        // Delete REQ-001, then rename REQ-002 onto the freed HRID, so the
        // deleted requirement's path is also the survivor's write target.
        let deletion = dir
            .plan_deletion(doomed.hrid(), DeleteMode::Refuse)
            .unwrap();
        dir.delete(&deletion).unwrap();
        dir.rename_requirement(survivor.hrid(), doomed.hrid())
            .unwrap();
        dir.flush().unwrap();

        assert!(dir.root.join("REQ-001.md").exists());
        assert!(!dir.root.join("REQ-002.md").exists());

        let reloaded = Directory::new(dir.root.clone()).unwrap();
        let view = reloaded.find_by_hrid(doomed.hrid()).unwrap();
        assert_eq!(view.uuid, survivor.uuid());
    }

    #[test]
    fn move_to_same_path_does_not_delete_file() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir.add_requirement("REQ", String::new()).unwrap();
        dir.flush().unwrap();

        let path = dir.path_for(req.hrid()).unwrap().to_path_buf();
        dir.move_requirement(req.hrid(), path.clone()).unwrap();
        dir.flush().unwrap();

        assert!(path.exists(), "moving onto itself must not delete the file");
    }

    #[cfg(unix)]
    #[test]
    fn failed_write_defers_deletion_and_retries() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir.add_requirement("REQ", String::new()).unwrap();
        dir.flush().unwrap();

        let new_hrid = Hrid::from_str("SYS-001").unwrap();
        dir.rename_requirement(req.hrid(), &new_hrid).unwrap();

        // Block the rename target with a directory so the write fails.
        let target = dir.root.join("SYS-001.md");
        std::fs::create_dir(&target).unwrap();
        assert!(dir.flush().is_err());
        assert!(
            dir.root.join("REQ-001.md").exists(),
            "the only good copy must not be deleted when its replacement failed to write"
        );

        // Unblock and retry: the flush heals itself.
        std::fs::remove_dir(&target).unwrap();
        dir.flush().unwrap();
        assert!(!dir.root.join("REQ-001.md").exists());
        assert!(target.exists());
        assert!(Directory::new(dir.root.clone()).is_ok());
    }

    #[test]
    fn orphan_delete_defers_file_removal_when_child_write_fails() {
        let (_tmp, mut dir) = setup_temp_directory();
        let parent = dir.add_requirement("SYS", String::new()).unwrap();
        let child = dir.add_requirement("REQ", String::new()).unwrap();
        dir.link_requirement(child.hrid(), parent.hrid()).unwrap();
        dir.flush().unwrap();

        // Replace the child's file with a directory, so that it can't be read.
        let child_path = dir.root.join("REQ-001.md");
        let backup = dir.root.join("REQ-001.bak");
        std::fs::rename(&child_path, &backup).unwrap();
        std::fs::create_dir(&child_path).unwrap();

        let deletion = dir
            .plan_deletion(parent.hrid(), DeleteMode::Orphan)
            .unwrap();
        dir.delete(&deletion).unwrap();
        assert!(dir.flush().is_err());
        assert!(
            dir.root.join("SYS-001.md").exists(),
            "the parent file must not be removed while an orphaned child could not be rewritten"
        );

        // Unblock and retry: the flush converges.
        std::fs::remove_dir(&child_path).unwrap();
        std::fs::rename(&backup, &child_path).unwrap();
        dir.flush().unwrap();
        assert!(!dir.root.join("SYS-001.md").exists());
        assert!(child_path.exists());
        assert!(Directory::new(dir.root.clone()).is_ok());
    }
}
