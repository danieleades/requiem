//! Error types for tree operations.

use uuid::Uuid;

use crate::domain::Hrid;

/// Error type for tree insertion operations.
#[derive(Debug)]
pub enum TreeInsertError {
    /// Attempted to insert a requirement with a UUID that already exists in the
    /// tree.
    DuplicateUuid {
        /// The duplicate UUID
        uuid: Uuid,
    },
    /// Attempted to insert a requirement with an HRID that already exists in
    /// the tree.
    DuplicateHrid {
        /// The duplicate HRID
        hrid: Hrid,
        /// The UUID of the requirement being inserted
        new_uuid: Uuid,
        /// The UUID of the existing requirement with this HRID
        existing_uuid: Uuid,
    },
}

impl std::fmt::Display for TreeInsertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateUuid { uuid } => {
                write!(f, "Duplicate requirement UUID: {uuid}")
            }
            Self::DuplicateHrid {
                hrid,
                new_uuid,
                existing_uuid,
            } => {
                write!(
                    f,
                    "Duplicate requirement HRID: {} (attempting to insert UUID {}, but HRID \
                     already maps to UUID {})",
                    hrid.display(3),
                    new_uuid,
                    existing_uuid
                )
            }
        }
    }
}

impl std::error::Error for TreeInsertError {}

/// Error type for accepting suspect links.
#[derive(Debug, thiserror::Error)]
pub enum AcceptLinkError {
    /// The child requirement was not found in the tree.
    #[error("Child requirement {0} not found")]
    ChildNotFound(Uuid),

    /// The parent requirement was not found in the tree.
    #[error("Parent requirement {0} not found (may have failed to load or been deleted)")]
    ParentNotFound(Uuid),

    /// The link between child and parent does not exist.
    #[error("No link exists between child {child} and parent {parent}")]
    LinkNotFound {
        /// The child UUID
        child: Uuid,
        /// The parent UUID
        parent: Uuid,
    },
}

/// Error type for linking requirements.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// The child requirement was not found in the tree.
    #[error("Child UUID {0} not found in tree")]
    ChildNotFound(Uuid),

    /// The parent requirement was not found in the tree.
    #[error("Parent UUID {0} not found in tree")]
    ParentNotFound(Uuid),
}

/// Error type for linking requirements.
#[derive(Debug, thiserror::Error)]
pub enum LinkRequirementError {
    /// The child HRID was not found in the tree.
    #[error("Child requirement {} not found", .0.display(3))]
    ChildNotFound(Hrid),

    /// The parent HRID was not found in the tree.
    #[error("Parent requirement {} not found", .0.display(3))]
    ParentNotFound(Hrid),

    /// The link would create a cycle in the requirement graph.
    #[error(transparent)]
    WouldCreateCycle(#[from] CycleError),
}

/// Error returned when a new link would form a cycle in the requirement graph.
#[derive(Debug, thiserror::Error)]
#[error(
    "Cannot create link: would form a cycle: {} → {}",
    format_path(.path),
    format_child(*.child_uuid, .child_hrid.as_ref())
)]
pub struct CycleError {
    /// The UUID of the child requirement in the rejected link.
    pub child_uuid: Uuid,
    /// The HRID of the child requirement, if it is present in the tree.
    pub child_hrid: Option<Hrid>,
    /// The existing chain of links that the new link would close, from the
    /// proposed parent to the child (both inclusive).
    pub path: Vec<Hrid>,
}

fn format_path(path: &[Hrid]) -> String {
    path.iter()
        .map(|hrid| hrid.display(3).to_string())
        .collect::<Vec<_>>()
        .join(" → ")
}

fn format_child(uuid: Uuid, hrid: Option<&Hrid>) -> String {
    hrid.map_or_else(
        || format!("(UUID: {uuid})"),
        |hrid| hrid.display(3).to_string(),
    )
}

/// Error type for unlinking requirements.
#[derive(Debug, thiserror::Error)]
pub enum UnlinkRequirementError {
    /// The child HRID was not found in the tree.
    #[error("Child requirement {} not found", .0.display(3))]
    ChildNotFound(Hrid),

    /// The parent HRID was not found in the tree.
    #[error("Parent requirement {} not found", .0.display(3))]
    ParentNotFound(Hrid),

    /// The link between child and parent does not exist.
    #[error("No link exists between {} and {}", .child.display(3), .parent.display(3))]
    LinkNotFound {
        /// The child HRID
        child: Hrid,
        /// The parent HRID
        parent: Hrid,
    },
}

/// Error type for changing the HRID of a requirement in the tree.
#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    /// The requirement to rename was not found in the tree.
    #[error("Requirement {} not found", .0.display(3))]
    NotFound(Hrid),

    /// The new HRID is already used by a requirement in the tree.
    #[error("Cannot rename to {}: HRID already exists", .0.display(3))]
    HridExists(Hrid),
}

/// Error type for removing a requirement from the tree.
#[derive(Debug, thiserror::Error)]
pub enum RemoveRequirementError {
    /// The requirement was not found in the tree.
    #[error("Requirement with UUID {0} not found")]
    NotFound(Uuid),

    /// The requirement exists, but the tree has no HRID recorded for it.
    #[error("Requirement UUID {0} has no HRID mapping")]
    MissingHrid(Uuid),
}
