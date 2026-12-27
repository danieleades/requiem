//! [`RequirementView`]: a borrowed view of a requirement for cheap read
//! access and serialization.

use jiff::Timestamp;
use uuid::Uuid;

use crate::{
    Requirement,
    domain::{
        Hrid,
        requirement::{Content, Metadata, Parent},
    },
};

/// A borrowed view of a requirement, suitable for serialization.
///
/// This struct holds references to requirement data from the Tree's decomposed
/// storage. It's used primarily for serialization to avoid cloning data.
#[derive(Debug, Clone)]
pub struct RequirementView<'a> {
    /// The requirement's UUID.
    pub uuid: &'a Uuid,
    /// The requirement's HRID.
    pub hrid: &'a Hrid,
    /// When the requirement was created.
    pub created: &'a Timestamp,
    /// The requirement's title, body and tags.
    pub content: &'a Content,
    /// Parent requirements (UUID → Parent info).
    ///
    /// Note: This is constructed on-demand from the graph, so it owns the data.
    pub parents: Vec<(Uuid, Parent)>,
    /// Child requirement UUIDs.
    ///
    /// Note: This is constructed on-demand from the graph, so it owns the data.
    pub children: Vec<Uuid>,
    /// YAML text of the frontmatter fields that Requiem doesn't recognise.
    pub(crate) extra_fields: &'a str,
}

impl RequirementView<'_> {
    /// Calculate the fingerprint of this requirement.
    ///
    /// The fingerprint is based on the body and tags only (not metadata like
    /// UUID, HRID, title, or parents).
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.content.fingerprint()
    }

    /// Convert this view to an owned `Requirement`, cloning the borrowed data.
    #[must_use]
    pub fn into_requirement(self) -> Requirement {
        Requirement {
            content: self.content.clone(),
            metadata: Metadata {
                uuid: *self.uuid,
                hrid: self.hrid.clone(),
                created: *self.created,
                parents: self.parents.into_iter().collect(),
                extra_fields: self.extra_fields.to_string(),
            },
        }
    }
}
