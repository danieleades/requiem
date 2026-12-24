//! Shared server state for the MCP server.
//!
//! The filesystem is the source of truth: every tool call reloads the
//! requirements directory before using it. There is deliberately no
//! change-detection shortcut (file timestamps can miss edits) and no
//! filesystem watcher; a full load is parallel and cheap enough to run on each
//! call.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use requiem_core::Directory;
use rmcp::ErrorData as McpError;
use serde_json::json;
use tokio::{sync::Mutex, task::spawn_blocking};

/// Shared state for the MCP server.
///
/// The directory is only reachable through [`Self::read`] and
/// [`Self::mutate`], so no tool can act on it without refreshing it first.
#[derive(Clone)]
pub struct ServerState {
    /// The last state successfully loaded from disk. It is only ever replaced
    /// wholesale by a new load, never edited in place.
    ///
    /// The lock is held for the whole of each call, so calls never observe
    /// each other's partially written changes.
    last_good: Arc<Mutex<Directory>>,
}

/// The outcome of [`ServerState::read`].
pub struct Read<T> {
    /// The value produced by the query.
    pub value: T,
    /// Why the current disk state could not be loaded, if the query ran
    /// against the last good state instead.
    pub stale: Option<String>,
}

impl ServerState {
    /// Create a new server state by loading the requirements directory.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory cannot be loaded.
    pub fn new(root: impl AsRef<Path>) -> anyhow::Result<Self> {
        let directory = Directory::new(root.as_ref().to_path_buf())?;
        tracing::info!("Loaded {} requirements", directory.requirements().count());
        Ok(Self {
            last_good: Arc::new(Mutex::new(directory)),
        })
    }

    /// Run a query against the current disk state.
    ///
    /// If the current state cannot be loaded, the query runs against the last
    /// good state and the result is marked as stale.
    ///
    /// # Errors
    ///
    /// Returns an error if the query panics.
    pub async fn read<T, F>(&self, query: F) -> Result<Read<T>, McpError>
    where
        T: Send + 'static,
        F: FnOnce(&Directory) -> T + Send + 'static,
    {
        let mut last_good = Arc::clone(&self.last_good).lock_owned().await;
        spawn_blocking(move || {
            let stale = match reload(&last_good) {
                Ok(current) => {
                    *last_good = current;
                    None
                }
                Err(reason) => {
                    tracing::warn!("Serving stale requirements: {reason}");
                    Some(reason)
                }
            };
            Read {
                value: query(&last_good),
                stale,
            }
        })
        .await
        .map_err(|error| task_failed(&error))
    }

    /// Apply a change to the current disk state and persist it.
    ///
    /// The change is applied to a fresh copy that is discarded afterwards, so
    /// a failed change or flush cannot affect later calls. The work runs to
    /// completion on a blocking thread even if the calling task is cancelled.
    ///
    /// # Errors
    ///
    /// Returns an error, without running `change`, if the current disk state
    /// cannot be loaded. Otherwise returns any error from `change` or from
    /// writing the result to disk.
    pub async fn mutate<T, F>(&self, change: F) -> Result<T, McpError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Directory) -> Result<T, McpError> + Send + 'static,
    {
        let mut last_good = Arc::clone(&self.last_good).lock_owned().await;
        spawn_blocking(move || {
            let mut working = reload(&last_good).map_err(|reason| {
                McpError::internal_error(
                    format!(
                        "no changes were made, because the requirements on disk could not be \
                         loaded: {reason}"
                    ),
                    Some(json!({ "reason": reason })),
                )
            })?;

            let result = change(&mut working).and_then(|value| {
                working.flush().map_err(|error| {
                    McpError::internal_error(
                        "failed to persist changes; some files may already have been written",
                        Some(json!({ "reason": error.to_string() })),
                    )
                })?;
                Ok(value)
            });

            // Pick up what is now on disk, whether or not the change
            // succeeded. If this fails the next call will report it.
            if let Ok(current) = reload(&last_good) {
                *last_good = current;
            }

            result
        })
        .await
        .map_err(|error| task_failed(&error))?
    }
}

/// Load the current disk state, rejecting states that look half-written.
///
/// `Directory::new` treats a missing root as an empty store and, with
/// `allow_unrecognised`, silently skips requirement files that don't parse.
/// Either would make existing requirements appear to have been deleted.
fn reload(previous: &Directory) -> Result<Directory, String> {
    let root = previous.root();
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }

    let current = Directory::new(root.to_path_buf()).map_err(|error| error.to_string())?;

    let loaded: HashSet<&Path> = paths(&current).collect();
    let mut unreadable: Vec<PathBuf> = paths(previous)
        .filter(|path| !loaded.contains(path) && !current.is_excluded(path) && path.exists())
        .map(Path::to_path_buf)
        .collect();
    drop(loaded);

    if unreadable.is_empty() {
        return Ok(current);
    }
    unreadable.sort();
    let files = unreadable
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "previously loaded files are no longer valid requirements: {files} (fix or delete them, \
         or restart the server if this is intentional)"
    ))
}

/// The files that requirements were loaded from.
fn paths(directory: &Directory) -> impl Iterator<Item = &Path> {
    directory
        .requirements()
        .filter_map(|requirement| directory.path_for(requirement.hrid))
}

fn task_failed(error: &tokio::task::JoinError) -> McpError {
    McpError::internal_error(
        "tool call failed unexpectedly",
        Some(json!({ "reason": error.to_string() })),
    )
}
