//! Tests that tool calls track the requirements on disk (MCP-SYS-005).

use std::{
    fs,
    path::{Path, PathBuf},
};

use rmcp::{ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult};
use serde_json::{Value, json};

use super::{discovery, editing, lineage, search};
use crate::{server::ReqMcpServer, state::ServerState};

const BROKEN: &str = "---\n_version: '1'\nuuid: 1234";

struct Fixture {
    tmp: tempfile::TempDir,
    server: ReqMcpServer,
}

impl Fixture {
    /// A store holding USR-001 (parent) and SYS-001 (child).
    fn new() -> Self {
        Self::with_config("_version = \"1\"\n")
    }

    fn with_config(config: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join(".req")).unwrap();
        fs::write(tmp.path().join(".req/config.toml"), config).unwrap();
        write_requirement(tmp.path(), "USR-001", 1, "parent body", None);
        write_requirement(tmp.path(), "SYS-001", 2, "child body", Some(("USR-001", 1)));
        let server = ReqMcpServer::new(ServerState::new(tmp.path()).unwrap());
        Self { tmp, server }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn write(&self, hrid: &str, id: u32, body: &str) {
        write_requirement(self.tmp.path(), hrid, id, body, None);
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    async fn get(&self, hrid: &str) -> Result<CallToolResult, McpError> {
        let hrid = hrid.to_string();
        discovery::get_requirement(
            &self.server,
            Parameters(discovery::GetRequirementParams { hrid }),
        )
        .await
    }

    async fn update(&self, hrid: &str, params: Value) -> Result<CallToolResult, McpError> {
        let mut params = params;
        params["hrid"] = json!(hrid);
        editing::update_requirement(
            &self.server,
            Parameters(serde_json::from_value(params).unwrap()),
        )
        .await
    }

    async fn create(&self, params: Value) -> Result<CallToolResult, McpError> {
        editing::create_requirement(
            &self.server,
            Parameters(serde_json::from_value(params).unwrap()),
        )
        .await
    }

    async fn create_kind(&self, kind: &str) -> Result<CallToolResult, McpError> {
        editing::create_requirement_kind(
            &self.server,
            Parameters(serde_json::from_value(json!({ "kind": kind })).unwrap()),
        )
        .await
    }
}

fn uuid(id: u32) -> String {
    format!("00000000-0000-4000-8000-{id:012}")
}

fn write_requirement(root: &Path, hrid: &str, id: u32, body: &str, parent: Option<(&str, u32)>) {
    let parents = parent.map_or_else(String::new, |(hrid, id)| {
        format!(
            "parents:\n- uuid: {}\n  fingerprint: stale\n  hrid: {hrid}\n",
            uuid(id)
        )
    });
    fs::write(
        root.join(format!("{hrid}.md")),
        format!(
            "---\n_version: '1'\nuuid: {}\ncreated: 2025-01-01T00:00:00Z\n{parents}---\n# {hrid} \
             Title\n\n{body}\n",
            uuid(id)
        ),
    )
    .unwrap();
}

fn data(result: &CallToolResult) -> &Value {
    result.structured_content.as_ref().unwrap()
}

#[tokio::test]
async fn reads_see_external_adds_edits_moves_and_deletes() {
    let f = Fixture::new();

    f.write("USR-002", 3, "added");
    assert_eq!(data(&f.get("USR-002").await.unwrap())["body"], "added");

    // Same size, and most likely the same mtime tick.
    f.write("USR-002", 3, "edits");
    assert_eq!(data(&f.get("USR-002").await.unwrap())["body"], "edits");

    fs::create_dir(f.path("sub")).unwrap();
    fs::rename(f.path("USR-002.md"), f.path("sub/USR-002.md")).unwrap();
    f.update("USR-002", json!({ "body": "moved" }))
        .await
        .unwrap();
    assert!(f.read("sub/USR-002.md").contains("moved"));
    assert!(!f.path("USR-002.md").exists());

    fs::remove_file(f.path("sub/USR-002.md")).unwrap();
    assert!(f.get("USR-002").await.is_err());
}

#[tokio::test]
async fn config_changes_apply_to_reads_and_writes() {
    let f = Fixture::new();
    fs::write(
        f.path(".req/config.toml"),
        "_version = \"1\"\ndigits = 5\nallowed_kinds = [\"USR\", \"SYS\"]\n",
    )
    .unwrap();

    assert_eq!(data(&f.get("USR-001").await.unwrap())["hrid"], "USR-00001");
    let rejected = f
        .create(json!({ "kind": "REQ", "title": "T", "body": "B" }))
        .await;
    assert!(rejected.is_err());
}

#[tokio::test]
async fn update_keeps_external_edits_to_the_same_requirement() {
    let f = Fixture::new();
    f.write("USR-001", 1, "edited in an editor");

    f.update("USR-001", json!({ "tags": ["safety"] }))
        .await
        .unwrap();

    let on_disk = f.read("USR-001.md");
    assert!(on_disk.contains("safety"));
    assert!(on_disk.contains("edited in an editor"), "{on_disk}");
}

#[tokio::test]
async fn create_does_not_overwrite_an_externally_added_requirement() {
    let f = Fixture::new();
    f.write("USR-002", 3, "added in an editor");

    let created = f
        .create(json!({ "kind": "USR", "title": "T", "body": "B" }))
        .await
        .unwrap();

    assert_eq!(data(&created)["hrid"], "USR-003");
    assert!(f.read("USR-002.md").contains("added in an editor"));
}

#[tokio::test]
async fn unloadable_store_serves_stale_reads_and_refuses_writes() {
    let f = Fixture::new();
    // The last good state includes changes seen since startup.
    f.write("USR-001", 1, "last good");
    f.get("USR-001").await.unwrap();
    f.write("USR-001", 1, "unseen");
    fs::write(f.path("SYS-001.md"), BROKEN).unwrap();

    let result = f.get("USR-001").await.unwrap();
    assert_eq!(data(&result)["body"], "last good");
    let reason = data(&result)["stale"]["reason"].as_str().unwrap();
    assert!(reason.contains("SYS-001.md"), "{reason}");
    let text = serde_json::to_string(&result.content).unwrap();
    assert!(text.contains("stale data"), "{text}");

    // Failed lookups may be wrong because of the staleness, so say so.
    let error = f.get("USR-009").await.unwrap_err();
    assert!(error.message.contains("stale data"), "{}", error.message);
    assert!(error.data.unwrap()["stale"]["reason"].is_string());

    let error = f
        .update("USR-001", json!({ "body": "lost" }))
        .await
        .unwrap_err();
    assert!(error.message.contains("no changes were made"));
    assert!(error.message.contains("SYS-001.md"));
    assert!(f.read("USR-001.md").contains("unseen"));
    assert_eq!(f.read("SYS-001.md"), BROKEN);

    // Everything recovers once the file is complete.
    f.write("SYS-001", 2, "complete");
    let result = f.get("USR-001").await.unwrap();
    assert_eq!(data(&result)["body"], "unseen");
    assert!(data(&result).get("stale").is_none());
    f.update("USR-001", json!({ "body": "saved" }))
        .await
        .unwrap();
}

#[tokio::test]
async fn every_read_tool_flags_stale_data() {
    let f = Fixture::new();
    fs::write(f.path(".req/config.toml"), "digits = ").unwrap();
    let hrid = || {
        Parameters(lineage::GetLineageParams {
            hrid: "USR-001".to_string(),
        })
    };

    let results = [
        discovery::list_requirement_kinds(&f.server).await,
        discovery::list_requirements(
            &f.server,
            Parameters(serde_json::from_value(json!({ "kind": "USR" })).unwrap()),
        )
        .await,
        f.get("USR-001").await,
        lineage::get_children(
            &f.server,
            Parameters(serde_json::from_value(json!({ "hrid": "USR-001" })).unwrap()),
        )
        .await,
        lineage::get_parents(&f.server, hrid()).await,
        lineage::get_ancestors(&f.server, hrid()).await,
        lineage::get_descendants(&f.server, hrid()).await,
        search::review(&f.server, Parameters(search::ReviewParams { kind: None })).await,
    ];
    for result in results {
        let result = result.unwrap();
        assert!(data(&result)["stale"]["reason"].is_string(), "{result:?}");
    }
}

#[tokio::test]
async fn half_written_file_is_not_a_deletion_when_unrecognised_files_are_allowed() {
    let f = Fixture::with_config("_version = \"1\"\nallow_unrecognised = true\n");
    fs::write(f.path("notes.md"), "not a requirement").unwrap();
    assert!(
        data(&f.get("USR-001").await.unwrap())
            .get("stale")
            .is_none()
    );

    fs::write(f.path("SYS-001.md"), BROKEN).unwrap();
    let result = f.get("USR-001").await.unwrap();
    assert_eq!(data(&result)["children"], json!(["SYS-001"]));
    assert!(data(&result)["stale"]["reason"].is_string());
    let created = f
        .create(json!({ "kind": "SYS", "title": "T", "body": "B" }))
        .await;
    assert!(created.is_err());
    assert_eq!(f.read("SYS-001.md"), BROKEN);

    // Actually deleting it is a normal change.
    fs::remove_file(f.path("SYS-001.md")).unwrap();
    let result = f.get("USR-001").await.unwrap();
    assert_eq!(data(&result)["children"], json!([]));
    assert!(data(&result).get("stale").is_none());
}

#[tokio::test]
async fn newly_excluded_file_is_treated_as_deleted() {
    let f = Fixture::new();
    fs::write(
        f.path(".req/config.toml"),
        "_version = \"1\"\nexclude = [\"SYS-*.md\"]\n",
    )
    .unwrap();

    let result = f.get("USR-001").await.unwrap();
    assert_eq!(data(&result)["children"], json!([]));
    assert!(data(&result).get("stale").is_none());

    let created = f
        .create(json!({ "kind": "SYS", "title": "T", "body": "B" }))
        .await;
    assert!(created.unwrap_err().message.contains("excluded"));
}

#[tokio::test]
async fn create_does_not_overwrite_a_file_that_was_never_readable() {
    let f = Fixture::with_config("_version = \"1\"\nallow_unrecognised = true\n");
    fs::write(f.path("USR-002.md"), BROKEN).unwrap();

    // Either failing or using another ID would be fine.
    let _ = f
        .create(json!({ "kind": "USR", "title": "T", "body": "B" }))
        .await;

    assert_eq!(f.read("USR-002.md"), BROKEN);
}

#[tokio::test]
async fn missing_root_is_not_an_empty_store() {
    let f = Fixture::new();
    let root = f.tmp.path();
    let moved = root.with_extension("moved");
    fs::rename(root, &moved).unwrap();

    let result = f.get("USR-001").await.unwrap();
    assert!(data(&result)["stale"]["reason"].is_string());
    let created = f
        .create(json!({ "kind": "USR", "title": "T", "body": "B" }))
        .await;
    assert!(created.is_err());
    assert!(!root.exists());

    fs::rename(&moved, root).unwrap();
}

#[tokio::test]
async fn failed_flush_does_not_leak_into_later_calls() {
    let f = Fixture::with_config("_version = \"1\"\nsubfolders_are_namespaces = true\n");
    // Creating REQ/001.md or REQ-001.md under NS fails: NS is a file.
    fs::write(f.path("NS"), "").unwrap();
    let params = json!({ "namespace": ["NS"], "kind": "REQ", "title": "T", "body": "B" });
    let error = f.create(params).await.unwrap_err();
    assert!(error.message.contains("failed to persist"), "{error:?}");

    assert!(f.get("NS-REQ-001").await.is_err());

    // A later, unrelated mutation doesn't retry the failed one.
    fs::remove_file(f.path("NS")).unwrap();
    f.update("USR-001", json!({ "body": "new" })).await.unwrap();
    assert!(!f.path("NS").exists());
}

#[tokio::test]
async fn failed_change_does_not_leak_into_later_calls() {
    let f = Fixture::new();
    let failed = f
        .server
        .mutate(|directory| -> Result<(String, ()), McpError> {
            let hrid = ReqMcpServer::parse_hrid("USR-001")?;
            directory.delete_and_orphan(&hrid).unwrap();
            Err(McpError::internal_error("failed part-way", None))
        })
        .await;
    assert!(failed.is_err());

    let panicked = f
        .server
        .mutate(|directory| -> Result<(String, ()), McpError> {
            let hrid = ReqMcpServer::parse_hrid("USR-001")?;
            directory.delete_and_orphan(&hrid).unwrap();
            panic!("panicked part-way")
        })
        .await;
    assert!(panicked.is_err());

    assert!(f.get("USR-001").await.is_ok());
    f.update("SYS-001", json!({ "body": "new" })).await.unwrap();
    assert!(f.path("USR-001.md").exists());
    assert!(f.read("SYS-001.md").contains("USR-001"));
}

#[tokio::test]
async fn create_kind_refuses_to_make_the_store_unloadable() {
    let f = Fixture::new();
    let before = f.read(".req/config.toml");
    assert!(f.create_kind("REQ").await.is_err());
    assert_eq!(f.read(".req/config.toml"), before);
    assert!(
        data(&f.get("USR-001").await.unwrap())
            .get("stale")
            .is_none()
    );
}

#[tokio::test]
async fn create_kind_keeps_external_config_edits() {
    let f = Fixture::new();
    fs::write(
        f.path(".req/config.toml"),
        "_version = \"1\"\ndigits = 5\nallowed_kinds = [\"USR\", \"SYS\"]\n",
    )
    .unwrap();

    let result = f.create_kind("req").await.unwrap();
    assert_eq!(data(&result)["allowedKinds"], json!(["USR", "SYS", "REQ"]));
    assert!(f.read(".req/config.toml").contains("digits = 5"));

    for kind in ["", "US1"] {
        assert!(f.create_kind(kind).await.is_err(), "{kind:?}");
    }
}

#[tokio::test]
async fn list_order_is_stable_across_reloads() {
    let f = Fixture::new();
    let expected: Vec<String> = (1..=20).map(|id| format!("REQ-{id:03}")).collect();
    for (hrid, id) in expected.iter().zip(10..) {
        f.write(hrid, id, "body");
    }

    let result = discovery::list_requirements(
        &f.server,
        Parameters(serde_json::from_value(json!({ "kind": "REQ" })).unwrap()),
    )
    .await
    .unwrap();
    let listed: Vec<&str> = data(&result)["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|summary| summary["hrid"].as_str().unwrap())
        .collect();
    assert_eq!(listed, expected);
}

/// Reports the cost of reloading on every call. Run with
/// `cargo test --release -p req-mcp reload_cost -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "measurement, not a check"]
async fn reload_cost() {
    for count in [100, 1_000, 10_000] {
        let f = Fixture::new();
        for id in 3..=count {
            f.write(&format!("REQ-{id:03}"), id, &"Some body text.\n".repeat(20));
        }
        f.get("USR-001").await.unwrap();

        let start = std::time::Instant::now();
        for _ in 0..10 {
            f.get("USR-001").await.unwrap();
        }
        let read = start.elapsed() / 10;

        let start = std::time::Instant::now();
        for i in 0..10 {
            f.update("USR-001", json!({ "body": format!("body {i}") }))
                .await
                .unwrap();
        }
        let write = start.elapsed() / 10;
        println!("{count} requirements: read {read:?}, update {write:?}");
    }
}
