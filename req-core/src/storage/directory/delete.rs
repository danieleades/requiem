//! Deleting requirements.

use std::collections::{BTreeSet, HashSet, VecDeque};

use uuid::Uuid;

use super::Directory;
use crate::domain::{Hrid, RemoveRequirementError};

/// How to handle the children of a deleted requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteMode {
    /// Fail if there are any.
    Refuse,
    /// Keep them, without their link to the deleted requirement.
    Orphan,
    /// Delete all descendants that would be left without a parent.
    Cascade,
}

/// What a deletion does, as planned by [`Directory::plan_deletion`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deletion {
    /// The requirements to delete.
    pub deleted: Vec<Hrid>,
    /// The requirements that are kept, but lose a parent.
    pub unlinked: Vec<Hrid>,
}

/// Error type for deleting requirements.
#[derive(Debug, thiserror::Error)]
pub enum DeleteRequirementError {
    /// The requirement was not found.
    #[error("Requirement {} not found", .hrid.display(*.digits))]
    NotFound {
        /// The HRID that was looked up.
        hrid: Hrid,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The requirement still has children, so it cannot be deleted without
    /// orphaning them.
    #[error(
        "Cannot delete {}: requirement has {} children",
        .hrid.display(*.digits),
        .children.len()
    )]
    HasChildren {
        /// The HRID of the requirement that was not deleted.
        hrid: Hrid,
        /// The children of the requirement.
        children: Vec<Hrid>,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The requirement could not be removed from the tree.
    #[error(transparent)]
    Remove(#[from] RemoveRequirementError),
}

impl Directory {
    /// Work out what deleting a requirement would do, without changing
    /// anything.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement doesn't exist, or if it has children
    /// and the mode is [`DeleteMode::Refuse`].
    pub fn plan_deletion(
        &self,
        hrid: &Hrid,
        mode: DeleteMode,
    ) -> Result<Deletion, DeleteRequirementError> {
        let uuid = self.uuid_to_delete(hrid)?;
        let children = self.children_of(hrid);
        if mode == DeleteMode::Refuse && !children.is_empty() {
            return Err(DeleteRequirementError::HasChildren {
                hrid: hrid.clone(),
                children,
                digits: self.config.digits(),
            });
        }

        let deleted = if mode == DeleteMode::Cascade {
            self.with_orphaned_descendants(uuid)
        } else {
            HashSet::from([uuid])
        };
        let unlinked = deleted
            .iter()
            .flat_map(|uuid| self.tree.children(*uuid))
            .map(|child| child.uuid)
            .filter(|child| !deleted.contains(child))
            .collect();

        Ok(Deletion {
            deleted: self.sorted_hrids(deleted),
            unlinked: self.sorted_hrids(unlinked),
        })
    }

    /// Carry out a planned deletion. The files are changed by
    /// [`flush`](Self::flush).
    ///
    /// # Errors
    ///
    /// Returns an error, without deleting anything, if one of the requirements
    /// no longer exists.
    pub fn delete(&mut self, deletion: &Deletion) -> Result<(), DeleteRequirementError> {
        // Find them all first, so that an error leaves everything unchanged.
        let uuids = deletion
            .deleted
            .iter()
            .map(|hrid| self.uuid_to_delete(hrid))
            .collect::<Result<Vec<_>, _>>()?;

        for uuid in uuids {
            let children: Vec<_> = self
                .tree
                .children(uuid)
                .iter()
                .map(|child| child.uuid)
                .collect();
            for child in children {
                self.mark_unsaved(child);
            }
            self.tree.remove_requirement(uuid)?;
            if let Some(path) = self.paths.remove(&uuid) {
                self.deletions.insert(path);
            }
        }
        Ok(())
    }

    fn uuid_to_delete(&self, hrid: &Hrid) -> Result<Uuid, DeleteRequirementError> {
        self.tree
            .find_by_hrid(hrid)
            .map(|requirement| requirement.uuid)
            .ok_or_else(|| DeleteRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            })
    }

    /// A requirement, and all descendants that deleting it would leave without
    /// a parent.
    fn with_orphaned_descendants(&self, uuid: Uuid) -> HashSet<Uuid> {
        let mut deleted = HashSet::from([uuid]);
        let mut queue = VecDeque::from([uuid]);

        // A child that is kept because of another parent is checked again if
        // that parent is deleted too.
        while let Some(uuid) = queue.pop_front() {
            for child in self.tree.children(uuid) {
                let orphaned = child.parents.keys().all(|parent| deleted.contains(parent));
                if orphaned && deleted.insert(child.uuid) {
                    queue.push_back(child.uuid);
                }
            }
        }
        deleted
    }

    fn sorted_hrids(&self, uuids: HashSet<Uuid>) -> Vec<Hrid> {
        let hrids: BTreeSet<_> = uuids
            .into_iter()
            .filter_map(|uuid| self.tree.hrid(uuid).cloned())
            .collect();
        hrids.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::{super::setup_temp_directory, *};

    /// `R-001` has the children `R-002` and `R-003`. `R-003` also has the
    /// parent `R-005`, and `R-004` has the parents `R-002` and `R-003`.
    fn store() -> (TempDir, Directory) {
        let (tmp, mut directory) = setup_temp_directory();
        for _ in 0..5 {
            directory.add_requirement("R", String::new()).unwrap();
        }
        for (child, parent) in [(2, 1), (3, 1), (3, 5), (4, 2), (4, 3)] {
            directory.link_requirement(&r(child), &r(parent)).unwrap();
        }
        directory.flush().unwrap();
        (tmp, directory)
    }

    fn r(id: usize) -> Hrid {
        format!("R-{id}").parse().unwrap()
    }

    #[test]
    fn plans_follow_the_mode() {
        let (_tmp, mut directory) = store();
        let plan = |directory: &Directory, mode| directory.plan_deletion(&r(1), mode);

        let error = plan(&directory, DeleteMode::Refuse).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Cannot delete R-001: requirement has 2 children"
        );
        let expected = |deleted: &[usize], unlinked: &[usize]| Deletion {
            deleted: deleted.iter().copied().map(r).collect(),
            unlinked: unlinked.iter().copied().map(r).collect(),
        };
        assert_eq!(
            plan(&directory, DeleteMode::Orphan).unwrap(),
            expected(&[1], &[2, 3])
        );
        assert_eq!(
            plan(&directory, DeleteMode::Cascade).unwrap(),
            expected(&[1, 2], &[3, 4])
        );

        directory.unlink_requirement(&r(3), &r(5)).unwrap();
        assert_eq!(
            plan(&directory, DeleteMode::Cascade).unwrap(),
            expected(&[1, 2, 3, 4], &[])
        );
    }

    #[test]
    fn deletion_matches_its_plan() {
        let (tmp, mut directory) = store();
        let deletion = directory.plan_deletion(&r(1), DeleteMode::Cascade).unwrap();
        directory.delete(&deletion).unwrap();
        directory.flush().unwrap();

        let reloaded = Directory::new(tmp.path().to_path_buf()).unwrap();
        for hrid in &deletion.deleted {
            assert!(reloaded.find_by_hrid(hrid).is_none());
        }
        for hrid in &deletion.unlinked {
            assert_eq!(reloaded.find_by_hrid(hrid).unwrap().parents.len(), 1);
        }
    }

    #[test]
    fn outdated_plan_deletes_nothing() {
        let (_tmp, mut directory) = store();
        let outdated = directory.plan_deletion(&r(1), DeleteMode::Cascade).unwrap();
        let other = directory.plan_deletion(&r(2), DeleteMode::Orphan).unwrap();
        directory.delete(&other).unwrap();

        let error = directory.delete(&outdated).unwrap_err();
        assert_eq!(error.to_string(), "Requirement R-002 not found");
        assert!(directory.find_by_hrid(&r(1)).is_some());
    }
}
