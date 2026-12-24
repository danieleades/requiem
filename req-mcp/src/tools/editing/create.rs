//! Create requirements.

use requiem_core::{Hrid, storage::directory::AddRequirementError};
use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{link_error, require, requirement_details};
use crate::server::ReqMcpServer;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequirementParams {
    /// Optional namespace segments preceding the kind.
    #[serde(default)]
    pub namespace: Vec<String>,
    /// Requirement kind, e.g. "USR".
    pub kind: String,
    /// Title for the new requirement.
    pub title: String,
    /// Markdown body for the new requirement.
    pub body: String,
    /// Optional parent HRIDs to link to.
    #[serde(default)]
    pub parents: Vec<String>,
}

fn add_requirement_error(kind: &str, error: &AddRequirementError) -> McpError {
    match error {
        AddRequirementError::Hrid(reason) => McpError::invalid_params(
            "invalid kind or namespace",
            Some(json!({ "kind": kind, "reason": reason.to_string() })),
        ),
        AddRequirementError::Duplicate(reason) => McpError::invalid_params(
            "requirement already exists",
            Some(json!({ "reason": reason.to_string() })),
        ),
        AddRequirementError::DisallowedKind {
            kind,
            allowed_kinds,
        } => McpError::invalid_params(
            "kind is not allowed by configuration",
            Some(json!({ "kind": kind, "allowed_kinds": allowed_kinds })),
        ),
        AddRequirementError::ExcludedPath { path } => McpError::invalid_params(
            "the requirement's path is excluded by configuration",
            Some(json!({ "path": path.display().to_string() })),
        ),
    }
}

pub async fn create_requirement(
    server: &ReqMcpServer,
    params: Parameters<CreateRequirementParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;

    if params.kind.trim().is_empty() {
        return Err(McpError::invalid_params(
            "`kind` is required",
            Some(json!({ "field": "kind" })),
        ));
    }

    let namespace: Vec<String> = params
        .namespace
        .into_iter()
        .map(|segment| segment.trim().to_string())
        .filter(|segment| !segment.is_empty())
        .collect();
    let kind = params.kind.trim().to_uppercase();

    let content = match (
        params.title.trim().is_empty(),
        params.body.trim().is_empty(),
    ) {
        (false, false) => format!("# {}\n\n{}", params.title.trim(), params.body),
        (false, true) => format!("# {}", params.title.trim()),
        (true, false) => params.body,
        (true, true) => String::new(),
    };

    let parent_hrids: Vec<Hrid> = params
        .parents
        .iter()
        .map(|parent| ReqMcpServer::parse_hrid(parent))
        .collect::<Result<_, _>>()?;

    server
        .mutate(move |directory| {
            let digits = directory.config().digits();

            // Validate all parent HRIDs before creating anything to avoid
            // partial inserts.
            for parent in &parent_hrids {
                require(directory, parent, "parent")?;
            }

            let requirement = directory
                .add_requirement_with_namespace(namespace, &kind, content)
                .map_err(|error| add_requirement_error(&kind, &error))?;

            // The new file's path can already be taken by a file that isn't
            // loaded under this HRID, such as one that is half-written.
            if let Some(path) = directory.path_for(requirement.hrid())
                && path.exists()
            {
                return Err(McpError::invalid_params(
                    "cannot create requirement: a file already exists at its path",
                    Some(json!({ "path": path })),
                ));
            }

            for parent in parent_hrids {
                directory
                    .link_requirement(requirement.hrid(), &parent)
                    .map_err(|error| link_error(&error, digits))?;
            }

            let hrid = requirement.hrid().clone();
            let response = requirement_details(directory, &hrid, digits)?;

            let summary = format!("Created requirement {}", response.hrid);
            Ok((summary, response))
        })
        .await
}
