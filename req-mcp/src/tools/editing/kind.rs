//! Add requirement kinds and describe them.

use std::{collections::BTreeSet, fs};

use requiem_core::domain::hrid::KindString;
use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::server::ReqMcpServer;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequirementKindParams {
    /// New kind identifier, e.g. "USR".
    pub kind: String,
    /// Optional human-readable description of the kind.
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequirementKindResponse {
    /// Kind identifier that was added or updated.
    pub kind: String,
    /// Optional description that was applied.
    #[serde(default)]
    pub description: Option<String>,
    /// Whether the kind was newly added (false if it already existed).
    pub added: bool,
    /// Updated list of allowed kinds.
    pub allowed_kinds: Vec<String>,
}

pub async fn create_requirement_kind(
    server: &ReqMcpServer,
    params: Parameters<CreateRequirementKindParams>,
) -> Result<CallToolResult, McpError> {
    let params = params.0;

    let kind = KindString::new(params.kind.trim().to_uppercase())
        .map_err(|error| {
            McpError::invalid_params(error.to_string(), Some(json!({ "field": "kind" })))
        })?
        .to_string();
    let description_input = params.description.map(|d| d.trim().to_string());

    server
        .mutate(move |directory| {
            let mut config = directory.config().clone();

            let added = config.add_kind(&kind);
            // An empty description clears the existing one.
            if description_input.is_some() {
                config.set_kind_description(&kind, description_input);
            }

            // Adding the first allowed kind disallows all others. If any are in
            // use, the saved config would make the store unloadable.
            let disallowed: BTreeSet<&str> = directory
                .requirements()
                .map(|requirement| requirement.hrid.kind())
                .filter(|kind| !config.is_kind_allowed(kind))
                .collect();
            if !disallowed.is_empty() {
                return Err(McpError::invalid_params(
                    "all kinds are currently allowed, and adding one would disallow kinds that \
                     are in use; list those in allowed_kinds in .req/config.toml first",
                    Some(json!({ "kind": kind, "kinds_in_use": disallowed })),
                ));
            }

            let config_dir = directory.root().join(".req");
            fs::create_dir_all(&config_dir).map_err(|error| {
                McpError::internal_error(
                    "failed to ensure .req directory",
                    Some(json!({ "path": config_dir, "reason": error.to_string() })),
                )
            })?;

            let config_path = config_dir.join("config.toml");
            config.save(&config_path).map_err(|reason| {
                McpError::internal_error(
                    "failed to write config.toml",
                    Some(json!({ "path": config_path, "reason": reason })),
                )
            })?;

            let description = config
                .metadata_for_kind(&kind)
                .and_then(|meta| meta.description.clone());

            let response = CreateRequirementKindResponse {
                kind: kind.clone(),
                description,
                added,
                allowed_kinds: config.allowed_kinds().to_vec(),
            };

            let summary = if added {
                format!("Kind {kind} added")
            } else {
                format!("Kind {kind} updated")
            };

            Ok((summary, response))
        })
        .await
}
