//! Accept suspect links after review.

use requiem_core::storage::directory::{AcceptResult, AcceptSuspectLinkError};
use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, ErrorData as McpError};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::server::ReqMcpServer;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRequirementParams {
    /// Child HRID whose link is being reviewed.
    pub child: String,
    /// Parent HRID the child references.
    pub parent: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRequirementResponse {
    /// Child HRID reviewed.
    pub child: String,
    /// Parent HRID reviewed.
    pub parent: String,
    /// Outcome of the review.
    pub status: String,
}

#[allow(clippy::unused_async)]
pub async fn review_requirement(
    server: &ReqMcpServer,
    params: Parameters<ReviewRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;
    let child = ReqMcpServer::parse_hrid(&params.child)?;
    let parent = ReqMcpServer::parse_hrid(&params.parent)?;

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            let result = directory
                .accept_suspect_link(child.clone(), parent.clone())
                .map_err(|error| match error {
                    AcceptSuspectLinkError::ChildNotFound(hrid) => McpError::resource_not_found(
                        "child requirement not found",
                        Some(json!({ "child": ReqMcpServer::format_hrid(&hrid, digits) })),
                    ),
                    AcceptSuspectLinkError::ParentNotFound(_) => McpError::resource_not_found(
                        "parent requirement not found",
                        Some(json!({ "parent": ReqMcpServer::format_hrid(&parent, digits) })),
                    ),
                    AcceptSuspectLinkError::LinkNotFound { child, parent } => {
                        McpError::invalid_params(
                            "link between child and parent does not exist",
                            Some(json!({
                                "child": ReqMcpServer::format_hrid(&child, digits),
                                "parent": ReqMcpServer::format_hrid(&parent, digits)
                            })),
                        )
                    }
                })?;

            let status = match result {
                AcceptResult::Updated => "updated",
                AcceptResult::AlreadyUpToDate => "already_up_to_date",
            }
            .to_string();

            let response = ReviewRequirementResponse {
                child: ReqMcpServer::format_hrid(&child, digits),
                parent: ReqMcpServer::format_hrid(&parent, digits),
                status,
            };

            Ok(("Suspect link marked as reviewed".to_string(), response))
        })
        .await
}
