//! `req link`.

use tempfile::TempDir;

use super::{assert_code, req, req_ok, stderr};

#[test]
fn unknown_requirements_are_named_in_the_error() {
    let tmp = TempDir::new().unwrap();
    req_ok(tmp.path(), &["create", "USR", "--title", "A"]);
    for (child, parent, message) in [
        ("USR-001", "SYS-009", "Parent requirement SYS-009 not found"),
        ("SYS-009", "USR-001", "Child requirement SYS-009 not found"),
    ] {
        let output = req(tmp.path(), &["link", child, parent]);
        assert_code(&output, 1);
        let stderr = stderr(&output);
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn saved_parent_hrids_use_the_configured_digits() {
    let tmp = TempDir::new().unwrap();
    req_ok(tmp.path(), &["config", "set", "digits", "4"]);
    req_ok(tmp.path(), &["create", "USR", "--title", "A"]);
    req_ok(tmp.path(), &["create", "SYS", "--title", "B"]);
    req_ok(tmp.path(), &["link", "SYS-1", "USR-1"]);

    let child = std::fs::read_to_string(tmp.path().join("SYS-0001.md")).unwrap();
    assert!(child.contains("hrid: USR-0001\n"), "{child}");
}
