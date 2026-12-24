//! MCP server implementation exposing requirement discovery, navigation, and
//! editing tools.

use requiem_core::{Directory, Hrid};
use rmcp::{
    ErrorData as McpError,
    model::{CallToolResult, ContentBlock},
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::state::{Read, ServerState};

/// MCP server backed by a loaded requirements directory.
#[derive(Clone)]
pub struct ReqMcpServer {
    /// Shared directory and configuration state. Private so that tools have to
    /// go through [`Self::read`] and [`Self::mutate`].
    state: ServerState,
}

impl ReqMcpServer {
    /// Create a new server with the provided state.
    #[must_use]
    pub const fn new(state: ServerState) -> Self {
        Self { state }
    }

    pub(crate) fn format_hrid(hrid: &Hrid, digits: usize) -> String {
        hrid.display(digits).to_string()
    }

    pub(crate) fn parse_hrid(raw: &str) -> Result<Hrid, McpError> {
        Hrid::parse_lenient(raw).map_err(|error| {
            McpError::invalid_params(
                "invalid HRID provided",
                Some(json!({ "hrid": raw, "reason": error.to_string() })),
            )
        })
    }

    /// Run a read-only tool against the current disk state.
    ///
    /// `query` returns a one-line summary and the structured response. If the
    /// current state can't be loaded, the outcome (success or error) is
    /// flagged as stale so the client can see it.
    pub(crate) async fn read<T, F>(&self, query: F) -> Result<CallToolResult, McpError>
    where
        T: Serialize + Send + 'static,
        F: FnOnce(&Directory) -> Result<(String, T), McpError> + Send + 'static,
    {
        let Read { value, stale } = self.state.read(query).await?;
        let result = value.and_then(|(summary, response)| Self::success(summary, response));
        match stale {
            None => result,
            Some(reason) => Self::flag_stale(result, &reason),
        }
    }

    /// Run a mutating tool against the current disk state and persist the
    /// result.
    ///
    /// `change` returns a one-line summary and the structured response.
    pub(crate) async fn mutate<T, F>(&self, change: F) -> Result<CallToolResult, McpError>
    where
        T: Serialize + Send + 'static,
        F: FnOnce(&mut Directory) -> Result<(String, T), McpError> + Send + 'static,
    {
        let (summary, response) = self.state.mutate(change).await?;
        Self::success(summary, response)
    }

    fn success<T: Serialize>(summary: String, response: T) -> Result<CallToolResult, McpError> {
        let data = serde_json::to_value(response).map_err(|error| {
            McpError::internal_error(
                "failed to serialize response",
                Some(json!({ "reason": error.to_string() })),
            )
        })?;
        let mut result = CallToolResult::success(vec![ContentBlock::text(summary)]);
        result.structured_content = Some(data);
        Ok(result)
    }

    /// Flag an outcome as based on out-of-date requirements, in both the text
    /// and the structured data because clients may show either one.
    fn flag_stale(
        result: Result<CallToolResult, McpError>,
        reason: &str,
    ) -> Result<CallToolResult, McpError> {
        let warning = format!(
            "WARNING: stale data. The requirements on disk could not be loaded, so this is based \
             on the last valid state: {reason}"
        );
        let stale = json!({ "reason": reason });

        match result {
            Ok(mut result) => {
                result.content.insert(0, ContentBlock::text(warning));
                if let Some(Value::Object(data)) = &mut result.structured_content {
                    data.insert("stale".to_string(), stale);
                }
                Ok(result)
            }
            Err(mut error) => {
                error.message = format!("{} ({warning})", error.message).into();
                match &mut error.data {
                    Some(Value::Object(data)) => {
                        data.insert("stale".to_string(), stale);
                    }
                    _ => error.data = Some(json!({ "stale": stale })),
                }
                Err(error)
            }
        }
    }
}
