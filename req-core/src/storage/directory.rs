//! A filesystem backed store of requirements
//!
//! The [`Directory`] provides a way to manage requirements stored in a
//! directory structure. It holds the outline of every requirement in a
//! filesystem agnostic `Tree`, and leaves the bodies in the files.
//!
//! The core store and its read-only queries live here; related behaviour is
//! split into focused submodules:
//!
//! - `load`: opening a directory and loading requirements from disk
//! - `integrity`: opening a damaged directory and collecting its problems
//! - `edit`: adding, linking, renaming, moving, and deleting requirements
//! - `maintenance`: drift detection, suspect-link review, and repair
//! - `read`: reading whole requirements, including their bodies
//! - `flush`: persisting pending changes back to disk

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

use uuid::Uuid;

use self::read::Unsaved;
use crate::domain::{Config, Hrid, Outline, ParentLink, Tree};

mod cache;
mod delete;
mod edit;
mod flush;
mod integrity;
mod load;
mod maintenance;
mod read;

pub use delete::{DeleteMode, DeleteRequirementError, Deletion};
pub use edit::{
    AddRequirementError, MoveRequirementError, RenameRequirementError, UpdateRequirementError,
};
pub use flush::FlushError;
pub use integrity::{
    DisallowedKind, DuplicateRequirement, LenientLoad, LoadProblems, UnparseableFile,
};
pub use load::DirectoryLoadError;
pub use maintenance::{AcceptResult, AcceptSuspectLinkError, SyncPathsError};
pub use read::ReadError;

/// A filesystem backed store of requirements.
pub struct Directory {
    /// The root of the directory requirements are stored in.
    root: PathBuf,
    tree: Tree,
    config: Config,
    /// Requirements to write on flush.
    unsaved: HashMap<Uuid, Unsaved>,
    /// Where each requirement is stored, or will be after a flush.
    paths: HashMap<Uuid, PathBuf>,
    /// Paths to delete on flush.
    deletions: HashSet<PathBuf>,
}

impl Directory {
    /// Returns the filesystem root backing this directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the canonical/expected path for a requirement based on its HRID.
    ///
    /// This constructs the ideal path where the requirement *should* be located
    /// according to the repository configuration. Use [`Self::path_for`] to get
    /// the actual path where the file was loaded from.
    #[must_use]
    pub fn canonical_path_for(&self, hrid: &Hrid) -> PathBuf {
        crate::storage::construct_path_from_hrid(
            &self.root,
            hrid,
            self.config.subfolders_are_namespaces(),
            self.config.digits(),
        )
    }

    /// Whether writing a requirement to `destination` would replace a file
    /// that isn't its own.
    ///
    /// The file may not belong to a requirement: other markdown is skipped on
    /// load.
    /// Files already queued for deletion don't count.
    fn would_overwrite(&self, destination: &Path, current: Option<&Path>) -> bool {
        !self.deletions.contains(destination) && is_occupied(destination, current)
    }

    /// Returns the actual filesystem path where a requirement was loaded from.
    ///
    /// This returns the real path that was used to load the requirement,
    /// which may differ from the canonical path returned by
    /// [`Self::canonical_path_for`] if the file is misplaced.
    #[must_use]
    pub fn path_for(&self, hrid: &Hrid) -> Option<&Path> {
        self.tree
            .find_by_hrid(hrid)
            .and_then(|outline| self.paths.get(&outline.uuid))
            .map(PathBuf::as_path)
    }

    /// Returns the HRID of every requirement, sorted.
    pub fn hrids(&self) -> impl Iterator<Item = &Hrid> + '_ {
        self.tree.hrids()
    }

    /// Returns the outline of every requirement, sorted by HRID.
    pub fn requirements(&self) -> impl Iterator<Item = &Outline> + '_ {
        self.tree.iter()
    }

    /// Returns the configuration used when loading this directory.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// Returns the kinds in use that are allowed now, but not by `config`.
    ///
    /// Unless this is empty, saving `config` would make the store unloadable.
    #[must_use]
    pub fn kinds_disallowed_by(&self, config: &Config) -> BTreeSet<&str> {
        self.hrids()
            .map(Hrid::kind)
            .filter(|kind| self.config.is_kind_allowed(kind) && !config.is_kind_allowed(kind))
            .collect()
    }

    /// Finds a requirement by its HRID.
    #[must_use]
    pub fn find_by_hrid(&self, hrid: &Hrid) -> Option<&Outline> {
        self.tree.find_by_hrid(hrid)
    }

    /// Finds a requirement by its UUID.
    #[must_use]
    pub fn find_by_uuid(&self, uuid: Uuid) -> Option<&Outline> {
        self.tree.get(uuid)
    }

    /// Returns a requirement's links to its parents, sorted by HRID.
    #[must_use]
    pub fn parents(&self, uuid: Uuid) -> Vec<ParentLink<'_>> {
        self.tree.parents(uuid)
    }

    /// Returns the children of a requirement, sorted by HRID.
    #[must_use]
    pub fn children(&self, uuid: Uuid) -> Vec<&Outline> {
        self.tree.children(uuid)
    }

    /// Get the HRIDs of all children of a requirement, sorted.
    #[must_use]
    pub fn children_of(&self, hrid: &Hrid) -> Vec<Hrid> {
        self.related(hrid, Tree::children)
    }

    /// Get all ancestors (transitive parents) of a requirement by HRID.
    ///
    /// The result is deduplicated and sorted.
    #[must_use]
    pub fn ancestors_of(&self, hrid: &Hrid) -> Vec<Hrid> {
        self.related(hrid, Tree::ancestors_of)
    }

    /// Get all descendants (transitive children) of a requirement by HRID.
    ///
    /// The result is deduplicated and sorted.
    #[must_use]
    pub fn descendants_of(&self, hrid: &Hrid) -> Vec<Hrid> {
        self.related(hrid, Tree::descendants_of)
    }

    fn related(&self, hrid: &Hrid, find: fn(&Tree, Uuid) -> Vec<&Outline>) -> Vec<Hrid> {
        self.find_by_hrid(hrid)
            .into_iter()
            .flat_map(|outline| find(&self.tree, outline.uuid))
            .map(|outline| outline.hrid.clone())
            .collect()
    }
}

/// Create a temporary directory backed store for tests.
/// Whether a file other than `current` exists at `destination`.
///
/// On case-insensitive filesystems the two paths may name the same file.
fn is_occupied(destination: &Path, current: Option<&Path>) -> bool {
    match (
        destination.canonicalize(),
        current.and_then(|path| path.canonicalize().ok()),
    ) {
        (Ok(destination), Some(current)) => destination != current,
        // Dangling symlinks cannot be resolved but would still be replaced.
        _ => destination.symlink_metadata().is_ok(),
    }
}

#[cfg(test)]
pub(crate) fn setup_temp_directory() -> (tempfile::TempDir, Directory) {
    let tmp = tempfile::TempDir::new().expect("failed to create temp dir");
    let path = tmp.path().to_path_buf();
    (tmp, Directory::new(path).unwrap())
}
