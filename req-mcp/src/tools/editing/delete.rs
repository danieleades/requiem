//! Delete requirements.

use std::collections::BTreeSet;

use requiem_core::Hrid;
use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::server::ReqMcpServer;

/// How `delete_requirement` handles children of the deleted requirement.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum DeleteMode {
    /// Fail if the requirement has children (default).
    #[default]
    Refuse,
    /// Delete the requirement and unlink it from its children; the children
    /// are kept.
    Orphan,
    /// Delete the requirement together with all descendants that would be
    /// left without any parent.
    Cascade,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRequirementParams {
    /// HRID of the requirement to delete.
    pub hrid: String,
    /// How to handle children: "refuse" (default), "orphan", or "cascade".
    #[serde(default)]
    pub mode: DeleteMode,
    /// Preview what would be deleted without changing anything.
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRequirementResponse {
    /// Mode that was applied.
    pub mode: DeleteMode,
    /// Whether this was a dry run (nothing was changed).
    pub dry_run: bool,
    /// HRIDs deleted (or that would be deleted for a dry run).
    pub deleted: Vec<String>,
    /// Children that were unlinked from a deleted requirement but kept.
    pub unlinked_children: Vec<String>,
}

pub async fn delete_requirement(
    server: &ReqMcpServer,
    params: Parameters<DeleteRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;
    let hrid = ReqMcpServer::parse_hrid(&params.hrid)?;

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            if directory.find_by_hrid(&hrid).is_none() {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.hrid })),
                ));
            }

            let children = directory.children_of(&hrid);

            if params.mode == DeleteMode::Refuse && !children.is_empty() {
                return Err(McpError::invalid_params(
                    "requirement has children; use mode `orphan` to keep them or `cascade` to \
                     also delete orphaned descendants",
                    Some(json!({
                        "hrid": ReqMcpServer::format_hrid(&hrid, digits),
                        "children": children
                            .iter()
                            .map(|child| ReqMcpServer::format_hrid(child, digits))
                            .collect::<Vec<_>>()
                    })),
                ));
            }

            // What the delete will remove: just this requirement, or (for
            // cascade) this requirement plus every descendant left without a
            // parent.
            let deleted = if params.mode == DeleteMode::Cascade {
                directory.find_orphaned_descendants(&hrid)
            } else {
                vec![hrid.clone()]
            };

            // Children that survive the delete but lose a parent link.
            let unlinked_children: Vec<String> = match params.mode {
                DeleteMode::Refuse => Vec::new(),
                DeleteMode::Orphan => children
                    .iter()
                    .map(|child| ReqMcpServer::format_hrid(child, digits))
                    .collect(),
                DeleteMode::Cascade => {
                    let deleted_set: BTreeSet<&Hrid> = deleted.iter().collect();
                    let survivors: BTreeSet<String> = deleted
                        .iter()
                        .flat_map(|hrid| directory.children_of(hrid))
                        .filter(|child| !deleted_set.contains(child))
                        .map(|child| ReqMcpServer::format_hrid(&child, digits))
                        .collect();
                    survivors.into_iter().collect()
                }
            };

            if !params.dry_run {
                let result = match params.mode {
                    DeleteMode::Refuse => directory.delete_requirement(&hrid),
                    DeleteMode::Orphan => directory.delete_and_orphan(&hrid),
                    // Deleting via `delete_and_orphan` is order-independent:
                    // edges to already-removed members are gone, and surviving
                    // children are unlinked as their deleted parents go.
                    DeleteMode::Cascade => deleted
                        .iter()
                        .try_for_each(|hrid| directory.delete_and_orphan(hrid)),
                };
                result.map_err(|error| {
                    McpError::internal_error(
                        "failed to delete requirement",
                        Some(json!({ "reason": error.to_string() })),
                    )
                })?;
            }

            let response = DeleteRequirementResponse {
                mode: params.mode,
                dry_run: params.dry_run,
                deleted: deleted
                    .iter()
                    .map(|hrid| ReqMcpServer::format_hrid(hrid, digits))
                    .collect(),
                unlinked_children,
            };

            let summary = if params.dry_run {
                format!("Would delete {} requirement(s)", response.deleted.len())
            } else {
                format!("Deleted {} requirement(s)", response.deleted.len())
            };

            Ok((summary, response))
        })
        .await
}
