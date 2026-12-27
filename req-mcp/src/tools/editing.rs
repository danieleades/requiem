//! Editing tools: create, update, link, delete, and review requirements.
//!
//! Each submodule holds one operation with its parameters and response. The
//! helpers they share live here.

use req_core::{Directory, Hrid, LinkRequirementError};
use rmcp::ErrorData as McpError;
use serde_json::json;

use super::discovery::RequirementDetails;
use crate::server::ReqMcpServer;

mod create;
mod delete;
mod kind;
mod link;
mod review;
#[cfg(test)]
mod tests;
mod update;

pub use create::{CreateRequirementParams, create_requirement};
pub use delete::{DeleteRequirementParams, delete_requirement};
pub use kind::{CreateRequirementKindParams, create_requirement_kind};
pub use link::{
    LinkRequirementParams, UnlinkRequirementParams, link_requirement, unlink_requirement,
};
pub use review::{ReviewRequirementParams, review_requirement};
pub use update::{UpdateRequirementParams, update_requirement};

/// Fail unless a requirement exists. `role` says what the caller needs it for,
/// such as "parent".
fn require(directory: &Directory, hrid: &Hrid, role: &str) -> Result<(), McpError> {
    if directory.find_by_hrid(hrid).is_some() {
        return Ok(());
    }
    Err(not_found(hrid, role, directory.config().digits()))
}

fn not_found(hrid: &Hrid, role: &str, digits: usize) -> McpError {
    McpError::resource_not_found(
        format!("{role} requirement not found"),
        Some(json!({ role: ReqMcpServer::format_hrid(hrid, digits) })),
    )
}

fn link_error(error: &LinkRequirementError, digits: usize) -> McpError {
    match error {
        LinkRequirementError::ChildNotFound(hrid) => not_found(hrid, "child", digits),
        LinkRequirementError::ParentNotFound(hrid) => not_found(hrid, "parent", digits),
        LinkRequirementError::WouldCreateCycle(cycle) => McpError::invalid_params(
            "cannot create link: would form a cycle",
            Some(json!({ "reason": cycle.to_string() })),
        ),
    }
}

/// Build the full details view for a requirement that is known to exist.
fn requirement_details(
    directory: &Directory,
    hrid: &Hrid,
    digits: usize,
) -> Result<RequirementDetails, McpError> {
    let Some(view) = directory.find_by_hrid(hrid) else {
        return Err(McpError::internal_error(
            "requirement could not be reloaded",
            Some(json!({ "hrid": ReqMcpServer::format_hrid(hrid, digits) })),
        ));
    };

    let parents = view
        .parents
        .iter()
        .map(|(_, parent)| ReqMcpServer::format_hrid(&parent.hrid, digits))
        .collect();

    let children = directory
        .children_of(hrid)
        .iter()
        .map(|child| ReqMcpServer::format_hrid(child, digits))
        .collect();

    Ok(RequirementDetails {
        hrid: ReqMcpServer::format_hrid(hrid, digits),
        title: view.content.title.clone(),
        body: view.content.body.clone(),
        tags: view.content.tags.iter().cloned().collect(),
        parents,
        children,
    })
}
