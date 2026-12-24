//! `req kind`.

use std::fs;

use tempfile::TempDir;

use super::{assert_code, req, req_ok, stderr, write};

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
fn kinds_in_use_cannot_be_disallowed() {
    let tmp = TempDir::new().unwrap();
    let refused = |args: &[&str], message| {
        let output = req(tmp.path(), args);
        assert_code(&output, 1);
        let stderr = stderr(&output);
        assert!(stderr.contains(message), "{stderr}");
    };
    req_ok(tmp.path(), &["init"]);
    req_ok(tmp.path(), &["create", "SYS", "--title", "A"]);

    // Adding the first kind would disallow all others.
    refused(&["kind", "add", "USR"], "req kind add USR SYS");
    assert_eq!(allowed(&tmp), "[]\n");
    req_ok(tmp.path(), &["kind", "add", "USR", "SYS"]);

    refused(&["kind", "remove", "SYS"], "in use: SYS");
    assert_eq!(allowed(&tmp), "USR\nSYS\n");
    req_ok(tmp.path(), &["kind", "remove", "USR"]);

    // Without any configured kinds, all are allowed.
    req_ok(tmp.path(), &["kind", "remove", "SYS"]);
    req_ok(tmp.path(), &["validate"]);
}

#[test]
fn adding_disallowed_kinds_repairs_the_store() {
    let tmp = TempDir::new().unwrap();
    for kind in ["SYS", "TST"] {
        req_ok(tmp.path(), &["create", kind, "--title", "A"]);
    }
    fs::create_dir(tmp.path().join(".req")).unwrap();
    write(
        &tmp,
        ".req/config.toml",
        "_version = \"1\"\nallowed_kinds = [\"USR\"]\n",
    );
    assert_code(&req(tmp.path(), &["list"]), 1);

    req_ok(tmp.path(), &["kind", "add", "SYS"]);
    req_ok(tmp.path(), &["kind", "add", "TST"]);
    req_ok(tmp.path(), &["list"]);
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
