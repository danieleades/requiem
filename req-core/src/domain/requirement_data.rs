//! Decomposed requirement data: the content-and-timestamp payload stored
//! per UUID by the [`Tree`](crate::domain::Tree).

use jiff::Timestamp;

use crate::{Requirement, domain::requirement::Content};

/// The core data of a requirement, excluding identity and relationship
/// information.
///
/// This struct contains only the mutable content of a requirement.
/// Identity (UUID, HRID) and relationships (parents) are stored separately
/// in the Tree structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementData {
    /// The title, body and tags.
    pub content: Content,
    /// When the requirement was created.
    pub created: Timestamp,
    /// YAML text of the frontmatter fields that Requiem doesn't recognise.
    pub extra_fields: String,
}

impl From<Requirement> for RequirementData {
    fn from(req: Requirement) -> Self {
        Self {
            content: req.content,
            created: req.metadata.created,
            extra_fields: req.metadata.extra_fields,
        }
    }
}
