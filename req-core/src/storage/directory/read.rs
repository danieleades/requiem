//! Reading whole requirements, including the parts the tree doesn't hold.

use std::path::PathBuf;

use rayon::iter::{IntoParallelIterator, ParallelIterator};
use uuid::Uuid;

use super::Directory;
use crate::{
    Outline, Requirement,
    storage::{LoadError, MarkdownRequirement},
};

/// Where to find the rest of a requirement that has unsaved changes.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub(super) enum Unsaved {
    /// In this file, because only the outline has changed. The file may be
    /// about to move.
    InFile(PathBuf),
    /// In memory, because its content isn't in any file yet. The tree has the
    /// current outline.
    InMemory(Requirement),
}

/// Error type for reading a requirement from its file.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The file is missing or isn't a valid requirement any more.
    #[error("cannot read {}: {error}", .path.display())]
    Invalid {
        /// The path of the file.
        path: PathBuf,
        /// Why it could not be read.
        error: LoadError,
    },

    /// The file has different content from when the directory was opened.
    #[error("{} was changed by another program", .path.display())]
    Changed {
        /// The path of the file.
        path: PathBuf,
    },
}

impl ReadError {
    /// The path of the file that could not be read.
    #[must_use]
    pub const fn path(&self) -> &PathBuf {
        match self {
            Self::Invalid { path, .. } | Self::Changed { path } => path,
        }
    }
}

impl Directory {
    /// Reads a whole requirement, given its outline in this directory.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement's file can't be read, or if its body
    /// or tags have changed since the directory was opened.
    pub fn read(&self, outline: &Outline) -> Result<Requirement, ReadError> {
        let path = match self.unsaved.get(&outline.uuid) {
            Some(Unsaved::InMemory(requirement)) => {
                return Ok(requirement.clone().with_outline(outline.clone()));
            }
            Some(Unsaved::InFile(path)) => path.clone(),
            None => self
                .paths
                .get(&outline.uuid)
                .cloned()
                .unwrap_or_else(|| self.canonical_path_for(&outline.hrid)),
        };

        let stored = std::fs::read_to_string(&path)
            .map_err(LoadError::from)
            .and_then(|text| MarkdownRequirement::parse(&text));
        let stored = match stored {
            Ok(stored) => Requirement::from(stored),
            Err(error) => return Err(ReadError::Invalid { path, error }),
        };
        if (stored.uuid(), stored.fingerprint()) != (outline.uuid, &outline.fingerprint) {
            return Err(ReadError::Changed { path });
        }

        Ok(stored.with_outline(outline.clone()))
    }

    /// Reads every requirement, in the same order as [`Self::requirements`].
    ///
    /// # Errors
    ///
    /// Returns an error if any of them can't be read, as [`Self::read`] does.
    pub fn read_all(&self) -> Result<Vec<Requirement>, ReadError> {
        let outlines: Vec<_> = self.requirements().collect();
        outlines
            .into_par_iter()
            .map(|outline| self.read(outline))
            .collect()
    }

    /// Mark a requirement as needing to be flushed to disk.
    ///
    /// Call this before changing its path.
    pub(super) fn mark_unsaved(&mut self, uuid: Uuid) {
        if let Some(path) = self.paths.get(&uuid) {
            self.unsaved
                .entry(uuid)
                .or_insert_with(|| Unsaved::InFile(path.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{super::setup_temp_directory, *};
    use crate::Hrid;

    const CHILD: &str = "---\n_version: '1'\nuuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53\ncreated: \
                         2025-07-14T07:15:00Z\nowner: '1'\n---\n# USR-001 Child\n\nBody\n";

    /// A saved child (`USR-001`) and parent (`SYS-001`).
    fn setup() -> (tempfile::TempDir, Directory, Hrid, Hrid) {
        let (tmp, mut dir) = setup_temp_directory();
        dir.add_requirement("SYS", String::new()).unwrap();
        dir.flush().unwrap();
        fs::write(tmp.path().join("USR-001.md"), CHILD).unwrap();
        let dir = Directory::new(tmp.path().to_path_buf()).unwrap();
        (
            tmp,
            dir,
            "USR-001".parse().unwrap(),
            "SYS-001".parse().unwrap(),
        )
    }

    /// Changes that only affect the outline keep the rest of the file.
    #[test]
    fn body_and_extra_fields_survive_every_edit() {
        let (tmp, mut dir, child, parent) = setup();
        let renamed: Hrid = "USR-002".parse().unwrap();

        dir.link_requirement(&child, &parent).unwrap();
        dir.rename_requirement(&child, &renamed).unwrap();
        dir.update_requirement(&renamed, Some("New".to_string()), None, None)
            .unwrap();
        dir.rename_requirement(&parent, &"SYS-009".parse().unwrap())
            .unwrap();
        dir.move_requirement(&renamed, tmp.path().join("sub/USR-002.md"))
            .unwrap();
        dir.flush().unwrap();

        let text = fs::read_to_string(tmp.path().join("sub/USR-002.md")).unwrap();
        assert!(text.contains("hrid: SYS-009\nowner: '1'\n---"), "{text}");
        assert!(text.ends_with("---\n# USR-002 New\n\nBody\n"), "{text}");
        assert!(!tmp.path().join("USR-001.md").exists());
    }

    #[test]
    fn requirements_can_be_moved_between_an_edit_and_a_flush() {
        let (tmp, mut dir, child, parent) = setup();
        dir.move_requirement(&child, tmp.path().join("sub/USR-001.md"))
            .unwrap();
        dir.flush().unwrap();

        dir.link_requirement(&child, &parent).unwrap();
        assert_eq!(dir.sync_paths().unwrap().len(), 1);
        dir.flush().unwrap();
        let text = fs::read_to_string(tmp.path().join("USR-001.md")).unwrap();
        assert!(text.contains("hrid: SYS-001"), "{text}");
    }

    #[test]
    fn changes_by_other_programs_are_not_overwritten() {
        for text in [
            CHILD.replace("Body", "Other"),
            CHILD.replace("owner", "tags: [new]\nowner"),
            "Not a requirement".to_string(),
        ] {
            let (tmp, mut dir, child, parent) = setup();
            let path = tmp.path().join("USR-001.md");
            let parent_file = fs::read(tmp.path().join("SYS-001.md")).unwrap();
            fs::write(&path, &text).unwrap();

            assert!(dir.read(dir.find_by_hrid(&child).unwrap()).is_err());
            dir.update_requirement(&parent, None, Some("New".to_string()), None)
                .unwrap();
            dir.link_requirement(&child, &parent).unwrap();
            assert!(dir.flush().is_err());

            // Nothing is written if anything can't be read.
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
            assert_eq!(
                fs::read(tmp.path().join("SYS-001.md")).unwrap(),
                parent_file
            );
        }
    }

    /// The body is stored as it will be read back, so that the fingerprint
    /// matches.
    #[test]
    fn added_requirements_can_be_read_after_a_flush() {
        for content in [
            "Body\n\n",
            "\n\n  Body",
            "a\r\nb\r\n",
            "a\r",
            "# Title\r\n\r\nBody\r\n",
        ] {
            let (tmp, mut dir) = setup_temp_directory();
            let parent = dir.add_requirement("SYS", content.to_string()).unwrap();
            let child = dir.add_requirement("USR", String::new()).unwrap();
            dir.link_requirement(child.hrid(), parent.hrid()).unwrap();
            dir.flush().unwrap();

            let outline = dir.find_by_hrid(parent.hrid()).unwrap();
            assert_eq!(
                dir.read(outline).unwrap().body(),
                parent.body(),
                "{content:?}"
            );
            let reloaded = Directory::new(tmp.path().to_path_buf()).unwrap();
            assert_eq!(reloaded.suspect_links(), [], "{content:?}");
        }
    }

    /// `B` takes over the file of `A`, whose own new file can't be written.
    #[test]
    fn a_failed_flush_loses_nothing() {
        let (tmp, mut dir) = setup_temp_directory();
        let a = dir.add_requirement("REQ", "Body A".to_string()).unwrap();
        let b = dir.add_requirement("REQ", "Body B".to_string()).unwrap();
        dir.flush().unwrap();

        let blocked = tmp.path().join("SYS-001.md");
        dir.rename_requirement(a.hrid(), &"SYS-001".parse().unwrap())
            .unwrap();
        dir.rename_requirement(b.hrid(), a.hrid()).unwrap();
        fs::create_dir(&blocked).unwrap();
        assert!(dir.flush().is_err());

        fs::remove_dir(&blocked).unwrap();
        dir.flush().unwrap();
        assert!(fs::read_to_string(blocked).unwrap().contains("Body A"));
        let taken = fs::read_to_string(tmp.path().join("REQ-001.md")).unwrap();
        assert!(taken.contains("Body B"));
        assert!(!tmp.path().join("REQ-002.md").exists());
    }
}
