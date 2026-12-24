//! Machine-readable output, including when there is nothing to report.

use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{A, B, assert_code, req, req_ok, requirement, stdout, write};

fn json_ok(root: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&req_ok(root, args)).unwrap()
}

#[test]
fn empty_results_are_valid_json() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    assert_eq!(
        json_ok(root, &["status", "--output", "json"]),
        json!({"kinds": [], "total": {"count": 0}, "suspect_links": 0, "path_issues": 0})
    );
    assert_eq!(json_ok(root, &["list", "--output", "json"]), json!([]));
    let filtered = ["list", "--kind", "USR", "--output", "json"];
    assert_eq!(json_ok(root, &filtered), json!([]));
    let review = json_ok(root, &["review", "--format", "json"]);
    assert_eq!(review["summary"]["total_count"], 0);
    assert_eq!(review["links"], json!([]));

    assert_eq!(req_ok(root, &["review", "--format", "ndjson"]), "");
    assert_eq!(req_ok(root, &["review", "--quiet"]), "");
    let quiet = req_ok(root, &["status", "--quiet"]);
    assert_eq!(quiet, "total=0 suspect=0 paths=0\n");
}

#[test]
fn json_is_used_with_every_view_and_option() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);

    let tree = json_ok(tmp.path(), &["list", "--view", "tree", "--output", "json"]);
    assert_eq!(tree[0]["hrid"], "USR-001");
    assert_eq!(tree[1]["hrid"], "SYS-001");

    // The link has an outdated fingerprint.
    let review = req(tmp.path(), &["review", "--stats", "--format", "json"]);
    assert_code(&review, 2);
    let review: Value = serde_json::from_str(&stdout(&review)).unwrap();
    assert_eq!(review["summary"]["total_count"], 1);
}
