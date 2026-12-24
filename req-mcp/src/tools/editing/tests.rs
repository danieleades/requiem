//! Tests of the editing tools against a store on disk.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult};
use serde_json::Value;

use super::{delete::DeleteMode, *};
use crate::state::ServerState;

fn server_with_root() -> (tempfile::TempDir, ReqMcpServer) {
    let tmp = tempfile::tempdir().unwrap();
    let state = ServerState::new(tmp.path()).unwrap();
    (tmp, ReqMcpServer::new(state))
}

fn structured(result: &CallToolResult) -> Value {
    result
        .structured_content
        .clone()
        .expect("tool result should carry structured content")
}

async fn create(server: &ReqMcpServer, kind: &str, title: &str, parents: Vec<String>) -> String {
    let result = create_requirement(
        server,
        Parameters(CreateRequirementParams {
            namespace: vec![],
            kind: kind.to_string(),
            title: title.to_string(),
            body: "Body".to_string(),
            parents,
        }),
    )
    .await
    .expect("create_requirement should succeed");
    structured(&result)["hrid"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn update_requirement_edits_content_in_place() {
    let (tmp, server) = server_with_root();
    let hrid = create(&server, "REQ", "Old title", vec![]).await;

    let result = update_requirement(
        &server,
        Parameters(UpdateRequirementParams {
            hrid: hrid.clone(),
            title: Some("New title".to_string()),
            body: Some("New body".to_string()),
            tags: Some(vec!["safety".to_string()]),
        }),
    )
    .await
    .expect("update should succeed");

    let data = structured(&result);
    assert_eq!(data["changed"], Value::Bool(true));
    assert_eq!(data["requirement"]["title"], "New title");
    assert_eq!(data["requirement"]["body"], "New body");
    assert_eq!(data["requirement"]["tags"][0], "safety");

    // The change is persisted to disk.
    let on_disk = std::fs::read_to_string(tmp.path().join(format!("{hrid}.md"))).unwrap();
    assert!(on_disk.contains("New body"));

    // Repeating the same update reports no change.
    let result = update_requirement(
        &server,
        Parameters(UpdateRequirementParams {
            hrid,
            title: Some("New title".to_string()),
            body: Some("New body".to_string()),
            tags: Some(vec!["safety".to_string()]),
        }),
    )
    .await
    .expect("no-op update should succeed");
    assert_eq!(structured(&result)["changed"], Value::Bool(false));
}

#[tokio::test]
async fn update_requirement_normalizes_content() {
    let (_tmp, server) = server_with_root();
    let hrid = create(&server, "REQ", "Title", vec![]).await;

    // A multi-line title cannot round-trip through the markdown heading.
    let result = update_requirement(
        &server,
        Parameters(UpdateRequirementParams {
            hrid: hrid.clone(),
            title: Some("Line one\nLine two".to_string()),
            body: None,
            tags: None,
        }),
    )
    .await;
    assert!(result.is_err());

    // Padding is normalized to what a reload would produce.
    let result = update_requirement(
        &server,
        Parameters(UpdateRequirementParams {
            hrid,
            title: Some("  Padded title  ".to_string()),
            body: Some("\n\nPadded body\n\n".to_string()),
            tags: Some(vec!["  ".to_string(), "kept".to_string()]),
        }),
    )
    .await
    .expect("update should succeed");
    let data = structured(&result);
    assert_eq!(data["requirement"]["title"], "Padded title");
    assert_eq!(data["requirement"]["body"], "Padded body");
    assert_eq!(data["requirement"]["tags"], serde_json::json!(["kept"]));
}

#[tokio::test]
async fn update_requirement_requires_at_least_one_field() {
    let (_tmp, server) = server_with_root();
    let hrid = create(&server, "REQ", "Title", vec![]).await;

    let result = update_requirement(
        &server,
        Parameters(UpdateRequirementParams {
            hrid,
            title: None,
            body: None,
            tags: None,
        }),
    )
    .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn link_and_unlink_round_trip() {
    let (_tmp, server) = server_with_root();
    let parent = create(&server, "SYS", "Parent", vec![]).await;
    let child = create(&server, "USR", "Child", vec![]).await;

    let result = link_requirement(
        &server,
        Parameters(LinkRequirementParams {
            child: child.clone(),
            parent: parent.clone(),
        }),
    )
    .await
    .expect("link should succeed");
    assert_eq!(structured(&result)["alreadyLinked"], Value::Bool(false));

    // Relinking the same pair is reported, not an error.
    let result = link_requirement(
        &server,
        Parameters(LinkRequirementParams {
            child: child.clone(),
            parent: parent.clone(),
        }),
    )
    .await
    .expect("relink should succeed");
    assert_eq!(structured(&result)["alreadyLinked"], Value::Bool(true));

    // Linking the parent to its own descendant is rejected as a cycle.
    let result = link_requirement(
        &server,
        Parameters(LinkRequirementParams {
            child: parent.clone(),
            parent: child.clone(),
        }),
    )
    .await;
    assert!(result.is_err(), "cycle-forming link must be rejected");

    unlink_requirement(
        &server,
        Parameters(UnlinkRequirementParams {
            child: child.clone(),
            parent: parent.clone(),
        }),
    )
    .await
    .expect("unlink should succeed");

    // The link is gone, so unlinking again fails.
    let result = unlink_requirement(
        &server,
        Parameters(UnlinkRequirementParams { child, parent }),
    )
    .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn delete_refuses_requirement_with_children_by_default() {
    let (_tmp, server) = server_with_root();
    let parent = create(&server, "SYS", "Parent", vec![]).await;
    let _child = create(&server, "USR", "Child", vec![parent.clone()]).await;

    let result = delete_requirement(
        &server,
        Parameters(DeleteRequirementParams {
            hrid: parent,
            mode: DeleteMode::Refuse,
            dry_run: false,
        }),
    )
    .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn delete_cascade_removes_orphaned_descendants() {
    let (tmp, server) = server_with_root();
    let parent = create(&server, "SYS", "Parent", vec![]).await;
    let child = create(&server, "USR", "Child", vec![parent.clone()]).await;

    // Dry run reports both without deleting anything.
    let result = delete_requirement(
        &server,
        Parameters(DeleteRequirementParams {
            hrid: parent.clone(),
            mode: DeleteMode::Cascade,
            dry_run: true,
        }),
    )
    .await
    .expect("dry run should succeed");
    let data = structured(&result);
    assert_eq!(data["dryRun"], Value::Bool(true));
    assert_eq!(data["deleted"].as_array().unwrap().len(), 2);
    assert!(tmp.path().join(format!("{parent}.md")).exists());

    let result = delete_requirement(
        &server,
        Parameters(DeleteRequirementParams {
            hrid: parent.clone(),
            mode: DeleteMode::Cascade,
            dry_run: false,
        }),
    )
    .await
    .expect("cascade delete should succeed");
    let data = structured(&result);
    assert_eq!(data["deleted"].as_array().unwrap().len(), 2);
    assert!(!tmp.path().join(format!("{parent}.md")).exists());
    assert!(!tmp.path().join(format!("{child}.md")).exists());
}

#[tokio::test]
async fn delete_orphan_keeps_children() {
    let (tmp, server) = server_with_root();
    let parent = create(&server, "SYS", "Parent", vec![]).await;
    let child = create(&server, "USR", "Child", vec![parent.clone()]).await;

    let result = delete_requirement(
        &server,
        Parameters(DeleteRequirementParams {
            hrid: parent.clone(),
            mode: DeleteMode::Orphan,
            dry_run: false,
        }),
    )
    .await
    .expect("orphan delete should succeed");
    let data = structured(&result);
    assert_eq!(data["deleted"].as_array().unwrap().len(), 1);
    assert_eq!(data["unlinkedChildren"][0], child.clone());
    assert!(!tmp.path().join(format!("{parent}.md")).exists());
    assert!(tmp.path().join(format!("{child}.md")).exists());
}
