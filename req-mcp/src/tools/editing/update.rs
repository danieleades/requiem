//! Edit a requirement's title, body and tags.

use std::collections::BTreeSet;

use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::requirement_details;
use crate::{server::ReqMcpServer, tools::discovery::RequirementDetails};

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRequirementParams {
    /// HRID of the requirement to update.
    pub hrid: String,
    /// New title (omit to leave unchanged).
    #[serde(default)]
    pub title: Option<String>,
    /// New markdown body (omit to leave unchanged).
    #[serde(default)]
    pub body: Option<String>,
    /// Replacement set of tags (omit to leave unchanged).
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRequirementResponse {
    /// Whether any field actually changed.
    pub changed: bool,
    /// The requirement after the update.
    pub requirement: RequirementDetails,
}

pub async fn update_requirement(
    server: &ReqMcpServer,
    params: Parameters<UpdateRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;

    if params.title.is_none() && params.body.is_none() && params.tags.is_none() {
        return Err(McpError::invalid_params(
            "at least one of `title`, `body`, or `tags` is required",
            Some(json!({ "fields": ["title", "body", "tags"] })),
        ));
    }

    // The title lives on the requirement's single markdown heading line, so a
    // multi-line value cannot round-trip through storage.
    if let Some(title) = &params.title
        && title.trim().contains(['\n', '\r'])
    {
        return Err(McpError::invalid_params(
            "`title` must be a single line",
            Some(json!({ "field": "title" })),
        ));
    }

    let hrid = ReqMcpServer::parse_hrid(&params.hrid)?;
    let tags: Option<BTreeSet<String>> = params.tags.map(|tags| {
        tags.into_iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect()
    });

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            if directory.find_by_hrid(&hrid).is_none() {
                return Err(McpError::resource_not_found(
                    "requirement not found",
                    Some(json!({ "hrid": params.hrid })),
                ));
            }

            let changed = directory
                .update_requirement(&hrid, params.title, params.body, tags)
                .map_err(|error| {
                    McpError::internal_error(
                        "failed to update requirement",
                        Some(json!({ "reason": error.to_string() })),
                    )
                })?;

            let response = UpdateRequirementResponse {
                changed,
                requirement: requirement_details(directory, &hrid, digits)?,
            };

            let summary = if changed {
                format!(
                    "Updated requirement {}; links from its children may now be suspect (see \
                     review)",
                    response.requirement.hrid
                )
            } else {
                format!("No changes applied to {}", response.requirement.hrid)
            };

            Ok((summary, response))
        })
        .await
}
