//! Fingerprint-based change detection and HRID drift repair.
//!
//! A link is *suspect* when the fingerprint stored in the child no longer
//! matches the parent's current fingerprint, meaning the parent has changed
//! since the link was created or last reviewed.

use tracing::instrument;
use uuid::Uuid;

use super::{AcceptLinkError, Tree};
use crate::domain::{Hrid, Outline};

/// A suspect link in the requirement graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspectLink {
    /// The UUID of the child requirement.
    pub child_uuid: Uuid,
    /// The HRID of the child requirement.
    pub child_hrid: Hrid,
    /// The UUID of the parent requirement.
    pub parent_uuid: Uuid,
    /// The current HRID of the parent requirement, or the HRID stored in the
    /// child if the parent is missing.
    pub parent_hrid: Hrid,
    /// The fingerprint stored in the child's parent reference.
    pub stored_fingerprint: String,
    /// The current fingerprint of the parent requirement.
    ///
    /// If empty, indicates the parent requirement is missing (failed to load or
    /// was deleted).
    pub current_fingerprint: String,
}

impl Tree {
    /// Returns the requirements that have at least one parent link with an
    /// outdated HRID, sorted by HRID.
    #[instrument(skip(self))]
    pub fn check_hrid_drift(&self) -> impl Iterator<Item = &Outline> + '_ {
        self.iter().filter(|outline| {
            outline.parents.iter().any(|(uuid, stored)| {
                self.hrid(*uuid)
                    .is_some_and(|current| *current != stored.hrid)
            })
        })
    }

    /// Update parent HRIDs in all requirements.
    ///
    /// When requirements are renamed or moved, the stored parent HRIDs in child
    /// requirements can become stale. This method updates all outdated parent
    /// HRIDs to match their current values.
    ///
    /// Returns the UUIDs of the children that were updated. Links to missing
    /// parents are skipped with a warning.
    #[instrument(skip(self))]
    pub fn update_hrids(&mut self) -> Vec<Uuid> {
        for outline in self.iter() {
            for uuid in outline
                .parents
                .keys()
                .filter(|uuid| self.get(**uuid).is_none())
            {
                let child = outline.uuid;
                tracing::warn!("Skipping link with missing parent: child={child}, parent={uuid}");
            }
        }
        let outdated: Vec<_> = self
            .check_hrid_drift()
            .map(|outline| outline.uuid)
            .collect();
        for uuid in &outdated {
            self.refresh_parent_hrids(*uuid);
        }
        outdated
    }

    /// Update the parent HRIDs stored in one requirement. Those of missing
    /// parents are left as they are.
    pub(crate) fn refresh_parent_hrids(&mut self, uuid: Uuid) {
        let current: Vec<_> = self
            .parents(uuid)
            .into_iter()
            .map(|parent| (parent.uuid, parent.hrid.clone()))
            .collect();
        if let Some(outline) = self.outlines.get_mut(&uuid) {
            for (uuid, hrid) in current {
                if let Some(parent) = outline.parents.get_mut(&uuid) {
                    parent.hrid = hrid;
                }
            }
        }
    }

    /// Find all suspect links in the requirement graph.
    ///
    /// A link is suspect when the fingerprint stored in the child does not
    /// match the current fingerprint of the parent. The links are sorted by
    /// child, then parent.
    #[must_use]
    pub fn suspect_links(&self) -> Vec<SuspectLink> {
        let mut suspect = Vec::new();
        for child in self.outlines.values() {
            for (parent_uuid, stored) in &child.parents {
                let parent = self.get(*parent_uuid);
                // Empty if the parent is missing, which makes the link suspect
                let current_fingerprint = parent.map_or("", |parent| &parent.fingerprint);
                if stored.fingerprint != current_fingerprint {
                    suspect.push(SuspectLink {
                        child_uuid: child.uuid,
                        child_hrid: child.hrid.clone(),
                        parent_uuid: *parent_uuid,
                        parent_hrid: parent.map_or(&stored.hrid, |parent| &parent.hrid).clone(),
                        stored_fingerprint: stored.fingerprint.clone(),
                        current_fingerprint: current_fingerprint.to_string(),
                    });
                }
            }
        }

        suspect
            .sort_by(|a, b| (&a.child_hrid, &a.parent_hrid).cmp(&(&b.child_hrid, &b.parent_hrid)));
        suspect
    }

    /// Update the fingerprint for a specific parent link.
    ///
    /// Returns `Ok(true)` if the fingerprint was updated, `Ok(false)` if
    /// already up to date.
    ///
    /// # Errors
    ///
    /// Returns an error if the child or parent requirement is not found, or if
    /// the link doesn't exist.
    pub fn accept_suspect_link(
        &mut self,
        child_uuid: Uuid,
        parent_uuid: Uuid,
    ) -> Result<bool, AcceptLinkError> {
        let current = self
            .get(parent_uuid)
            .map(|parent| parent.fingerprint.clone());
        let child = self
            .outlines
            .get_mut(&child_uuid)
            .ok_or(AcceptLinkError::ChildNotFound(child_uuid))?;
        let current = current.ok_or(AcceptLinkError::ParentNotFound(parent_uuid))?;
        let link = child
            .parents
            .get_mut(&parent_uuid)
            .ok_or(AcceptLinkError::LinkNotFound {
                child: child_uuid,
                parent: parent_uuid,
            })?;

        let outdated = link.fingerprint != current;
        link.fingerprint = current;
        Ok(outdated)
    }
}
