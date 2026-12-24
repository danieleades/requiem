//! `req status`.

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{A, B, C, assert_code, req, req_ok, requirement, stdout, write};

#[test]
fn counts_are_reported() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(&tmp, "USR-002.md", &requirement(B, "USR-002", None));
    write(&tmp, "SYS-001.md", &requirement(C, "SYS-001", None));

    let table = req_ok(tmp.path(), &["status"]);
    let counts = "Kind       Count\nSYS        1\nUSR        2\nTotal      3\n";
    assert!(table.contains(counts), "{table}");

    let status: Value =
        serde_json::from_str(&req_ok(tmp.path(), &["status", "--output", "json"])).unwrap();
    assert_eq!(
        status,
        json!({
            "kinds": [{"kind": "SYS", "count": 1}, {"kind": "USR", "count": 2}],
            "total": {"count": 3},
            "suspect_links": 0,
            "path_issues": 0
        })
    );
}

#[test]
fn issues_are_reported_and_exit_with_code_two() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "misplaced.md", &requirement(A, "USR-001", None));
    let quiet = req(tmp.path(), &["status", "--quiet"]);
    assert_code(&quiet, 2);
    assert_eq!(stdout(&quiet), "total=1 suspect=0 paths=1\n");

    // The link has an outdated fingerprint.
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);
    let table = req(tmp.path(), &["status"]);
    assert_code(&table, 2);
    for hint in ["req review", "req validate --check paths"] {
        assert!(stdout(&table).contains(hint), "{}", stdout(&table));
    }

    req_ok(tmp.path(), &["sync", "--what", "paths", "--yes"]);
    let quiet = req(tmp.path(), &["status", "--quiet"]);
    assert_code(&quiet, 2);
    assert_eq!(stdout(&quiet), "total=2 suspect=1 paths=0\n");
}
