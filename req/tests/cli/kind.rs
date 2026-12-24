//! `req kind`.

use tempfile::TempDir;

use super::{assert_code, req, req_ok, stderr};

fn allowed(tmp: &TempDir) -> String {
    req_ok(tmp.path(), &["config", "get", "allowed_kinds"])
}

#[test]
fn added_kinds_are_the_only_ones_allowed() {
    let tmp = TempDir::new().unwrap();
    req_ok(tmp.path(), &["init"]);
    req_ok(
        tmp.path(),
        &["kind", "add", "usr", "SYS", "--description", "Needs"],
    );
    assert_eq!(allowed(&tmp), "USR\nSYS\n");
    let list = req_ok(tmp.path(), &["kind", "list"]);
    assert!(list.contains("• USR\n     Needs\n"), "{list}");

    req_ok(tmp.path(), &["create", "USR", "--title", "A"]);
    assert_code(&req(tmp.path(), &["create", "TST", "--title", "B"]), 1);
}

#[test]
fn removing_a_kind_in_use_needs_confirmation() {
    let tmp = TempDir::new().unwrap();
    req_ok(tmp.path(), &["init"]);
    req_ok(tmp.path(), &["kind", "add", "USR", "SYS"]);
    req_ok(tmp.path(), &["create", "USR", "--title", "A"]);

    assert_code(&req(tmp.path(), &["kind", "remove", "USR"]), 130);
    assert_eq!(allowed(&tmp), "USR\nSYS\n");

    req_ok(tmp.path(), &["kind", "remove", "USR", "--yes"]);
    assert_eq!(allowed(&tmp), "SYS\n");
}

#[test]
fn a_store_must_be_initialised_first() {
    let tmp = TempDir::new().unwrap();
    let output = req(tmp.path(), &["kind", "add", "USR"]);
    assert!(stderr(&output).contains("not initialized"));
}

#[test]
fn invalid_kinds_are_refused_before_anything_is_written() {
    let tmp = TempDir::new().unwrap();
    for kind in ["", "US1", "A-B"] {
        let output = req(tmp.path(), &["init", "--kinds", "USR", kind]);
        assert_code(&output, 2);
        assert!(!tmp.path().join(".req").exists());
    }

    req_ok(tmp.path(), &["init"]);
    for kind in ["", "US1", "A-B"] {
        let output = req(tmp.path(), &["kind", "add", "USR", kind]);
        assert_code(&output, 2);
        let stderr = stderr(&output);
        let message = format!("Invalid kind string '{kind}'");
        assert!(stderr.contains(&message), "{stderr}");
    }
    assert_eq!(allowed(&tmp), "[]\n");
}
