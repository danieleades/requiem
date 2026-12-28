//! Lineage tools: query children, parents, ancestors, and descendants.

use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::server::ReqMcpServer;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetChildrenParams {
    /// Human-readable identifier to retrieve children for.
    pub hrid: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetChildrenResponse {
    /// The requested HRID.
    pub hrid: String,
    /// Direct child HRIDs.
    pub children: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetParentsResponse {
    /// The requested HRID.
    pub hrid: String,
    /// Direct parent HRIDs.
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetAncestorsResponse {
    /// The requested HRID.
    pub hrid: String,
    /// All ancestor HRIDs (deduplicated).
    pub ancestors: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetDescendantsResponse {
    /// The requested HRID.
    pub hrid: String,
    /// All descendant HRIDs (deduplicated).
    pub descendants: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetLineageParams {
    /// Human-readable identifier to traverse from.
    pub hrid: String,
}

pub(super) async fn get_children(
    server: &ReqMcpServer,
    params: Parameters<GetChildrenParams>,
) -> Result<CallToolResult, McpError> {
    let hrid = ReqMcpServer::parse_hrid(&params.0.hrid)?;

    server
        .read(move |directory| {
            let digits = directory.config().digits();

            if directory.find_by_hrid(&hrid).is_none() {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.0.hrid })),
                ));
            }

            let children = directory
                .children_of(&hrid)
                .into_iter()
                .map(|child| ReqMcpServer::format_hrid(&child, digits))
                .collect();

            let response = GetChildrenResponse {
                hrid: ReqMcpServer::format_hrid(&hrid, digits),
                children,
            };

            let summary = format!("{} children returned", response.children.len());
            Ok((summary, response))
        })
        .await
}

pub(super) async fn get_parents(
    server: &ReqMcpServer,
    params: Parameters<GetLineageParams>,
) -> Result<CallToolResult, McpError> {
    let hrid = ReqMcpServer::parse_hrid(&params.0.hrid)?;

    server
        .read(move |directory| {
            let digits = directory.config().digits();

            let Some(view) = directory.find_by_hrid(&hrid) else {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.0.hrid })),
                ));
            };

            let parents = directory
                .parents(view.uuid)
                .into_iter()
                .map(|parent| ReqMcpServer::format_hrid(parent.hrid, digits))
                .collect();

            let response = GetParentsResponse {
                hrid: ReqMcpServer::format_hrid(&hrid, digits),
                parents,
            };

            let summary = format!("{} parent(s) returned", response.parents.len());
            Ok((summary, response))
        })
        .await
}

pub(super) async fn get_ancestors(
    server: &ReqMcpServer,
    params: Parameters<GetLineageParams>,
) -> Result<CallToolResult, McpError> {
    let hrid = ReqMcpServer::parse_hrid(&params.0.hrid)?;

    server
        .read(move |directory| {
            let digits = directory.config().digits();

            if directory.find_by_hrid(&hrid).is_none() {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.0.hrid })),
                ));
            }

            let ancestors = directory
                .ancestors_of(&hrid)
                .into_iter()
                .map(|hrid| ReqMcpServer::format_hrid(&hrid, digits))
                .collect();

            let response = GetAncestorsResponse {
                hrid: ReqMcpServer::format_hrid(&hrid, digits),
                ancestors,
            };

            let summary = format!("{} ancestor(s) returned", response.ancestors.len());
            Ok((summary, response))
        })
        .await
}

pub(super) async fn get_descendants(
    server: &ReqMcpServer,
    params: Parameters<GetLineageParams>,
) -> Result<CallToolResult, McpError> {
    let hrid = ReqMcpServer::parse_hrid(&params.0.hrid)?;

    server
        .read(move |directory| {
            let digits = directory.config().digits();

            if directory.find_by_hrid(&hrid).is_none() {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.0.hrid })),
                ));
            }

            let descendants = directory
                .descendants_of(&hrid)
                .into_iter()
                .map(|hrid| ReqMcpServer::format_hrid(&hrid, digits))
                .collect();

            let response = GetDescendantsResponse {
                hrid: ReqMcpServer::format_hrid(&hrid, digits),
                descendants,
            };

            let summary = format!("{} descendant(s) returned", response.descendants.len());
            Ok((summary, response))
        })
        .await
}
