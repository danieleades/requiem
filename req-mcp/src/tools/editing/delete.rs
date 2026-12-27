//! Delete requirements.

use req_core::{
    Hrid,
    storage::directory::{self, DeleteRequirementError},
};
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

impl From<DeleteMode> for directory::DeleteMode {
    fn from(mode: DeleteMode) -> Self {
        match mode {
            DeleteMode::Refuse => Self::Refuse,
            DeleteMode::Orphan => Self::Orphan,
            DeleteMode::Cascade => Self::Cascade,
        }
    }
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

            let format = |hrids: &[Hrid]| -> Vec<String> {
                hrids
                    .iter()
                    .map(|hrid| ReqMcpServer::format_hrid(hrid, digits))
                    .collect()
            };

            let deletion = directory
                .plan_deletion(&hrid, params.mode.into())
                .map_err(|error| match error {
                    DeleteRequirementError::NotFound { .. } => McpError::resource_not_found(
                        "requirement not found",
                        Some(json!({ "hrid": params.hrid })),
                    ),
                    DeleteRequirementError::HasChildren { hrid, children, .. } => {
                        McpError::invalid_params(
                            "requirement has children; use mode `orphan` to keep them or \
                             `cascade` to also delete orphaned descendants",
                            Some(json!({
                                "hrid": ReqMcpServer::format_hrid(&hrid, digits),
                                "children": format(&children),
                            })),
                        )
                    }
                    error @ DeleteRequirementError::Remove(_) => delete_failed(&error),
                })?;

            if !params.dry_run {
                directory
                    .delete(&deletion)
                    .map_err(|error| delete_failed(&error))?;
            }

            let response = DeleteRequirementResponse {
                mode: params.mode,
                dry_run: params.dry_run,
                deleted: format(&deletion.deleted),
                unlinked_children: format(&deletion.unlinked),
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

fn delete_failed(error: &DeleteRequirementError) -> McpError {
    McpError::internal_error(
        "failed to delete requirement",
        Some(json!({ "reason": error.to_string() })),
    )
}
