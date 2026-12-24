//! Link and unlink requirements.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, ErrorData as McpError};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{link_error, require};
use crate::server::ReqMcpServer;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LinkRequirementParams {
    /// Child HRID.
    pub child: String,
    /// Parent HRID to link the child to.
    pub parent: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LinkRequirementResponse {
    /// Child HRID.
    pub child: String,
    /// Parent HRID.
    pub parent: String,
    /// Whether the link already existed. Relinking an existing pair refreshes
    /// the stored parent fingerprint (equivalent to accepting a suspect link).
    pub already_linked: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnlinkRequirementParams {
    /// Child HRID.
    pub child: String,
    /// Parent HRID to unlink the child from.
    pub parent: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnlinkRequirementResponse {
    /// Child HRID.
    pub child: String,
    /// Parent HRID the child was unlinked from.
    pub parent: String,
}

pub async fn link_requirement(
    server: &ReqMcpServer,
    params: Parameters<LinkRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;
    let child = ReqMcpServer::parse_hrid(&params.child)?;
    let parent = ReqMcpServer::parse_hrid(&params.parent)?;

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            let already_linked = directory.children_of(&parent).contains(&child);

            directory
                .link_requirement(&child, &parent)
                .map_err(|error| link_error(&error, digits))?;

            let response = LinkRequirementResponse {
                child: ReqMcpServer::format_hrid(&child, digits),
                parent: ReqMcpServer::format_hrid(&parent, digits),
                already_linked,
            };

            let summary = if already_linked {
                format!(
                    "{} was already linked to {}; refreshed the stored parent fingerprint",
                    response.child, response.parent
                )
            } else {
                format!("Linked {} to parent {}", response.child, response.parent)
            };

            Ok((summary, response))
        })
        .await
}

pub async fn unlink_requirement(
    server: &ReqMcpServer,
    params: Parameters<UnlinkRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;
    let child = ReqMcpServer::parse_hrid(&params.child)?;
    let parent = ReqMcpServer::parse_hrid(&params.parent)?;

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            require(directory, &child, "child")?;
            require(directory, &parent, "parent")?;

            directory
                .unlink_requirement(&child, &parent)
                .map_err(|error| {
                    McpError::invalid_params(
                        "link between child and parent does not exist",
                        Some(json!({
                            "child": ReqMcpServer::format_hrid(&child, digits),
                            "parent": ReqMcpServer::format_hrid(&parent, digits),
                            "reason": error.to_string()
                        })),
                    )
                })?;

            let response = UnlinkRequirementResponse {
                child: ReqMcpServer::format_hrid(&child, digits),
                parent: ReqMcpServer::format_hrid(&parent, digits),
            };

            let summary = format!(
                "Unlinked {} from parent {}",
                response.child, response.parent
            );
            Ok((summary, response))
        })
        .await
}
