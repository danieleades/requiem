//! In-memory graph of requirement outlines.
//!
//! The [`Tree`] knows nothing about the filesystem or the directory structure.
//! It holds everything needed to answer questions about the whole set of
//! requirements, but not their bodies.
//!
//! The core storage and accessors live here; related behaviour is split into
//! focused submodules:
//!
//! - `error`: error types for tree operations
//! - `link`: creating, removing, and renaming parent-child links
//! - `cycle`: cycle detection and prevention
//! - `suspect`: fingerprint-based change detection and HRID drift repair

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    num::NonZeroUsize,
};

use rustc_hash::{FxBuildHasher, FxHashMap};
use uuid::Uuid;

use crate::domain::{
    Hrid, Outline,
    hrid::{KindString, NamespaceSegment},
};

mod cycle;
mod error;
mod link;
mod suspect;

pub use error::{
    AcceptLinkError, CycleError, LinkError, LinkRequirementError, RemoveRequirementError,
    RenameError, TreeInsertError, UnlinkRequirementError,
};
pub use link::LinkOutcome;
pub use suspect::SuspectLink;

/// An in-memory graph of requirement outlines.
#[derive(Debug, Default)]
pub struct Tree {
    /// Every requirement. The parent links in here are the source of truth.
    outlines: FxHashMap<Uuid, Outline>,
    /// Lookup from HRID, ordered so that ranges can be searched.
    uuids: BTreeMap<Hrid, Uuid>,
    /// The reverse of the parent links. Includes parents that are missing.
    children: FxHashMap<Uuid, Vec<Uuid>>,
}

/// A link to a parent, with the parent's current HRID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParentLink<'a> {
    /// The parent's current HRID, or the stored one if the parent is missing.
    pub hrid: &'a Hrid,
    /// The parent's UUID.
    pub uuid: Uuid,
    /// The parent's fingerprint when the link was last reviewed.
    pub fingerprint: &'a str,
}

impl Tree {
    /// Creates a new tree with pre-allocated capacity for the given number of
    /// requirements.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            outlines: FxHashMap::with_capacity_and_hasher(capacity, FxBuildHasher),
            uuids: BTreeMap::new(),
            children: FxHashMap::default(),
        }
    }

    /// Inserts a requirement into the tree. Its parents don't have to exist.
    ///
    /// # Errors
    ///
    /// Returns an error if a requirement with the same UUID or HRID already
    /// exists.
    pub fn insert(&mut self, outline: Outline) -> Result<(), TreeInsertError> {
        let uuid = outline.uuid;
        if self.outlines.contains_key(&uuid) {
            return Err(TreeInsertError::DuplicateUuid { uuid });
        }
        match self.uuids.entry(outline.hrid.clone()) {
            Entry::Occupied(existing) => {
                return Err(TreeInsertError::DuplicateHrid {
                    hrid: outline.hrid,
                    new_uuid: uuid,
                    existing_uuid: *existing.get(),
                });
            }
            Entry::Vacant(entry) => entry.insert(uuid),
        };
        for parent in outline.parents.keys() {
            self.children.entry(*parent).or_default().push(uuid);
        }
        self.outlines.insert(uuid, outline);
        Ok(())
    }

    /// Retrieves a requirement by UUID.
    #[must_use]
    pub fn get(&self, uuid: Uuid) -> Option<&Outline> {
        self.outlines.get(&uuid)
    }

    /// Finds a requirement by its human-readable identifier.
    #[must_use]
    pub fn find_by_hrid(&self, hrid: &Hrid) -> Option<&Outline> {
        self.get(*self.uuids.get(hrid)?)
    }

    /// Retrieves just the HRID for a requirement by UUID.
    #[must_use]
    pub fn hrid(&self, uuid: Uuid) -> Option<&Hrid> {
        self.get(uuid).map(|outline| &outline.hrid)
    }

    /// Returns every requirement, sorted by HRID.
    pub fn iter(&self) -> impl Iterator<Item = &Outline> + '_ {
        self.uuids.values().map(|uuid| &self.outlines[uuid])
    }

    /// Returns the HRID of every requirement, sorted.
    pub fn hrids(&self) -> impl Iterator<Item = &Hrid> + '_ {
        self.uuids.keys()
    }

    /// Replaces the title, tags and fingerprint of the requirement with the
    /// same UUID, if there is one.
    pub(crate) fn update_content(&mut self, updated: &Outline) {
        if let Some(outline) = self.outlines.get_mut(&updated.uuid) {
            outline.title.clone_from(&updated.title);
            outline.tags.clone_from(&updated.tags);
            outline.fingerprint.clone_from(&updated.fingerprint);
        }
    }

    /// Returns the next available index for a requirement of the given
    /// namespace and kind.
    ///
    /// This method uses a range query on the `uuids` `BTreeMap` to find
    /// the maximum ID for the given namespace and kind combination. Time
    /// complexity is O(log n) where n is the total number of requirements.
    ///
    /// # Panics
    ///
    /// Panics if the next requirement ID would overflow `usize`.
    #[must_use]
    pub fn next_index(&self, namespace: &[NamespaceSegment], kind: &KindString) -> NonZeroUsize {
        // Construct range bounds for this namespace+kind combination
        // Start: namespace+kind with ID 1 (MIN), End: namespace+kind with ID
        // MAX
        let start = crate::domain::Hrid::new_with_namespace(
            namespace.to_vec(),
            kind.clone(),
            NonZeroUsize::MIN,
        );
        let end = crate::domain::Hrid::new_with_namespace(
            namespace.to_vec(),
            kind.clone(),
            NonZeroUsize::MAX,
        );

        // Use range query to find all HRIDs of this namespace+kind, then get
        // the last one
        self.uuids
            .range(start..=end)
            .next_back()
            .map_or(NonZeroUsize::MIN, |(hrid, _)| {
                hrid.id().checked_add(1).expect("requirement ID overflow!")
            })
    }

    /// Remove a requirement from the tree.
    ///
    /// This removes the requirement node and all its edges (both incoming and
    /// outgoing). Parent requirements will have this requirement removed
    /// from their children lists. Child requirements will have this
    /// requirement removed from their parent lists.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement doesn't exist.
    pub fn remove_requirement(&mut self, uuid: Uuid) -> Result<(), RemoveRequirementError> {
        let outline = self
            .outlines
            .remove(&uuid)
            .ok_or(RemoveRequirementError::NotFound(uuid))?;
        self.uuids.remove(&outline.hrid);

        for parent in outline.parents.keys() {
            self.forget_child(*parent, uuid);
        }
        for child in self.children.remove(&uuid).unwrap_or_default() {
            if let Some(child) = self.outlines.get_mut(&child) {
                child.parents.remove(&uuid);
            }
        }
        Ok(())
    }

    fn forget_child(&mut self, parent: Uuid, child: Uuid) {
        if let Some(children) = self.children.get_mut(&parent) {
            children.retain(|uuid| *uuid != child);
        }
    }

    /// Get all children of a requirement, sorted by HRID.
    #[must_use]
    pub fn children(&self, uuid: Uuid) -> Vec<&Outline> {
        let mut children: Vec<_> = self
            .child_uuids(uuid)
            .filter_map(|uuid| self.get(uuid))
            .collect();
        children.sort_unstable_by_key(|child| &child.hrid);
        children
    }

    /// Get all parent links of a requirement, sorted by HRID.
    #[must_use]
    pub fn parents(&self, uuid: Uuid) -> Vec<ParentLink<'_>> {
        let mut parents: Vec<_> = self
            .get(uuid)
            .into_iter()
            .flat_map(|outline| &outline.parents)
            .map(|(&uuid, stored)| ParentLink {
                hrid: self.hrid(uuid).unwrap_or(&stored.hrid),
                uuid,
                fingerprint: &stored.fingerprint,
            })
            .collect();
        parents.sort_unstable();
        parents
    }

    fn child_uuids(&self, uuid: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        self.children.get(&uuid).into_iter().flatten().copied()
    }

    fn parent_uuids(&self, uuid: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        self.get(uuid)
            .into_iter()
            .flat_map(|outline| outline.parents.keys().copied())
    }

    /// Return all ancestors (transitive parents) of a requirement, sorted by
    /// HRID. Parents that are missing are left out.
    #[must_use]
    pub fn ancestors_of(&self, uuid: Uuid) -> Vec<&Outline> {
        self.reachable(uuid, |uuid| self.parent_uuids(uuid).collect())
    }

    /// Return all descendants (transitive children) of a requirement, sorted by
    /// HRID.
    #[must_use]
    pub fn descendants_of(&self, uuid: Uuid) -> Vec<&Outline> {
        self.reachable(uuid, |uuid| self.child_uuids(uuid).collect())
    }

    /// Everything that can be reached by following `next` from a requirement.
    /// This only includes the requirement itself if it is in a cycle.
    fn reachable(&self, uuid: Uuid, next: impl Fn(Uuid) -> Vec<Uuid>) -> Vec<&Outline> {
        let mut visited = BTreeSet::new();
        let mut pending = next(uuid);
        while let Some(uuid) = pending.pop() {
            if visited.insert(uuid) {
                pending.extend(next(uuid));
            }
        }
        let mut outlines: Vec<_> = visited
            .into_iter()
            .filter_map(|uuid| self.get(uuid))
            .collect();
        outlines.sort_unstable_by_key(|outline| &outline.hrid);
        outlines
    }
}
