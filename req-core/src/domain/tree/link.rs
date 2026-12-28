//! Creating, removing, and renaming parent-child links between requirements.

use uuid::Uuid;

use super::{LinkRequirementError, RenameError, Tree, UnlinkRequirementError};
use crate::domain::{Hrid, Parent};

impl Tree {
    /// Link two requirements identified by their HRIDs, or refresh the parent's
    /// fingerprint if they are already linked.
    ///
    /// Returns the UUID of the child, and whether the link is new.
    ///
    /// # Errors
    ///
    /// Returns an error when either HRID does not exist in the tree, or when
    /// the link would create a cycle.
    pub fn link_requirement(
        &mut self,
        child: &Hrid,
        parent: &Hrid,
    ) -> Result<(Uuid, bool), LinkRequirementError> {
        let child_uuid = self
            .find_by_hrid(child)
            .ok_or_else(|| LinkRequirementError::ChildNotFound(child.clone()))?
            .uuid;
        let parent = self
            .find_by_hrid(parent)
            .ok_or_else(|| LinkRequirementError::ParentNotFound(parent.clone()))?;
        let parent_uuid = parent.uuid;
        let link = Parent {
            hrid: parent.hrid.clone(),
            fingerprint: parent.fingerprint.clone(),
        };
        self.check_would_create_cycle(child_uuid, parent_uuid)?;

        let is_new = self
            .outlines
            .get_mut(&child_uuid)
            .is_some_and(|child| child.parents.insert(parent_uuid, link).is_none());
        if is_new {
            self.children
                .entry(parent_uuid)
                .or_default()
                .push(child_uuid);
        }
        Ok((child_uuid, is_new))
    }

    /// Unlink two requirements identified by their HRIDs.
    ///
    /// Removes the parent-child relationship between the two requirements.
    ///
    /// # Errors
    ///
    /// Returns an error when:
    /// - Either HRID does not exist in the tree
    /// - The link between child and parent does not exist
    pub fn unlink_requirement(
        &mut self,
        child: &Hrid,
        parent: &Hrid,
    ) -> Result<Uuid, UnlinkRequirementError> {
        let child_uuid = self
            .uuids
            .get(child)
            .copied()
            .ok_or_else(|| UnlinkRequirementError::ChildNotFound(child.clone()))?;

        let parent_uuid = self
            .uuids
            .get(parent)
            .copied()
            .ok_or_else(|| UnlinkRequirementError::ParentNotFound(parent.clone()))?;

        let removed = self
            .outlines
            .get_mut(&child_uuid)
            .and_then(|child| child.parents.remove(&parent_uuid));
        if removed.is_none() {
            return Err(UnlinkRequirementError::LinkNotFound {
                child: child.clone(),
                parent: parent.clone(),
            });
        }
        self.forget_child(parent_uuid, child_uuid);

        // Return child UUID so Directory can mark it unsaved
        Ok(child_uuid)
    }

    /// Renames a requirement by changing its HRID.
    ///
    /// This updates:
    /// - The HRID mapping for the requirement
    /// - The parent HRIDs stored in its children
    ///
    /// Returns the UUID of the renamed requirement and a list of children UUIDs
    /// (which need to be saved since their parent HRID changed).
    ///
    /// # Errors
    ///
    /// Returns an error when:
    /// - The old HRID does not exist
    /// - The new HRID already exists
    pub fn rename_requirement(
        &mut self,
        old_hrid: &Hrid,
        new_hrid: &Hrid,
    ) -> Result<(Uuid, Vec<Uuid>), RenameError> {
        // Check old HRID exists
        let uuid = self
            .uuids
            .get(old_hrid)
            .copied()
            .ok_or_else(|| RenameError::NotFound(old_hrid.clone()))?;

        // Check new HRID doesn't exist
        if self.uuids.contains_key(new_hrid) {
            return Err(RenameError::HridExists(new_hrid.clone()));
        }

        self.uuids.remove(old_hrid);
        self.uuids.insert(new_hrid.clone(), uuid);
        if let Some(outline) = self.outlines.get_mut(&uuid) {
            outline.hrid = new_hrid.clone();
        }

        let children: Vec<Uuid> = self.child_uuids(uuid).collect();
        for child in &children {
            self.refresh_parent_hrids(*child);
        }

        Ok((uuid, children))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{RemoveRequirementError, Requirement};

    /// A tree holding `USR-001` linked to parent `SYS-001`.
    fn linked_tree() -> (Tree, Hrid, Hrid) {
        let child: Hrid = "USR-001".parse().unwrap();
        let parent: Hrid = "SYS-001".parse().unwrap();
        let mut tree = Tree::default();
        for hrid in [&child, &parent] {
            let requirement = Requirement::new(hrid.clone(), String::new(), String::new());
            tree.insert(requirement.outline().clone()).unwrap();
        }
        tree.link_requirement(&child, &parent).unwrap();
        (tree, child, parent)
    }

    #[test]
    fn link_requirement_is_new_only_once() {
        let (mut tree, child, parent) = linked_tree();
        let uuid = tree.find_by_hrid(&child).unwrap().uuid;

        assert_eq!(
            tree.link_requirement(&child, &parent).unwrap(),
            (uuid, false)
        );
        assert_eq!(tree.parents(uuid).len(), 1);

        tree.unlink_requirement(&child, &parent).unwrap();
        assert_eq!(
            tree.link_requirement(&child, &parent).unwrap(),
            (uuid, true)
        );
        let parent = tree.find_by_hrid(&parent).unwrap().uuid;
        assert_eq!(tree.children(parent).len(), 1);
    }

    #[test]
    fn link_requirement_errors() {
        let (mut tree, child, parent) = linked_tree();
        let missing: Hrid = "USR-999".parse().unwrap();

        let error = tree.link_requirement(&missing, &parent).unwrap_err();
        assert!(matches!(error, LinkRequirementError::ChildNotFound(hrid) if hrid == missing));

        let error = tree.link_requirement(&child, &missing).unwrap_err();
        assert!(matches!(error, LinkRequirementError::ParentNotFound(hrid) if hrid == missing));

        let error = tree.link_requirement(&parent, &child).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Cannot create link: would form a cycle: SYS-001 → USR-001 → SYS-001"
        );
    }

    #[test]
    fn unlink_requirement_errors() {
        let (mut tree, child, parent) = linked_tree();
        let missing: Hrid = "USR-999".parse().unwrap();

        let error = tree.unlink_requirement(&missing, &parent).unwrap_err();
        assert_eq!(error.to_string(), "Child requirement USR-999 not found");
        assert!(matches!(error, UnlinkRequirementError::ChildNotFound(hrid) if hrid == missing));

        let error = tree.unlink_requirement(&child, &missing).unwrap_err();
        assert_eq!(error.to_string(), "Parent requirement USR-999 not found");
        assert!(matches!(error, UnlinkRequirementError::ParentNotFound(hrid) if hrid == missing));

        tree.unlink_requirement(&child, &parent).unwrap();
        let error = tree.unlink_requirement(&child, &parent).unwrap_err();
        assert_eq!(
            error.to_string(),
            "No link exists between USR-001 and SYS-001"
        );
        assert!(matches!(
            error,
            UnlinkRequirementError::LinkNotFound { child: c, parent: p } if c == child && p == parent
        ));
    }

    #[test]
    fn rename_requirement_errors() {
        let (mut tree, child, parent) = linked_tree();
        let missing: Hrid = "USR-999".parse().unwrap();

        let error = tree.rename_requirement(&missing, &child).unwrap_err();
        assert_eq!(error.to_string(), "Requirement USR-999 not found");
        assert!(matches!(error, RenameError::NotFound(hrid) if hrid == missing));

        let error = tree.rename_requirement(&child, &parent).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Cannot rename to SYS-001: HRID already exists"
        );
        assert!(matches!(error, RenameError::HridExists(hrid) if hrid == parent));
    }

    #[test]
    fn remove_requirement_errors_on_unknown_uuid() {
        let mut tree = Tree::default();
        let missing = Uuid::new_v4();
        let error = tree.remove_requirement(missing).unwrap_err();
        assert!(matches!(error, RemoveRequirementError::NotFound(uuid) if uuid == missing));
    }
}
