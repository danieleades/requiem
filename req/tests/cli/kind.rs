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
fn invalid_kinds_and_uninitialised_stores_are_errors() {
    let tmp = TempDir::new().unwrap();
    let add = |kind| stderr(&req(tmp.path(), &["kind", "add", kind]));
    assert!(add("USR").contains("not initialized"));
    req_ok(tmp.path(), &["init"]);
    assert!(add("US1").contains("Invalid kind 'US1'"));
}
