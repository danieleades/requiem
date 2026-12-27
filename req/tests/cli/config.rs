//! `req config`.

use tempfile::TempDir;

use super::{assert_code, req, req_ok, snapshot, stderr};

#[test]
fn values_can_be_set_and_read_back() {
    let tmp = TempDir::new().unwrap();
    let get = |key| req_ok(tmp.path(), &["config", "get", key]);

    req_ok(tmp.path(), &["init"]);
    assert_eq!(get("digits"), "3\n");

    let key = "subfolders_are_namespaces";
    assert_eq!(get(key), "false\n");
    req_ok(tmp.path(), &["config", "set", key, "true"]);
    assert_eq!(get(key), "true\n");
    let all = req_ok(tmp.path(), &["config", "show"]);
    assert!(all.contains(&format!("{key}: true")), "{all}");
}

#[test]
fn unknown_keys_and_invalid_values_are_errors() {
    let tmp = TempDir::new().unwrap();
    for (args, message) in [
        (
            &["get", "colour"][..],
            "Unknown configuration key: 'colour'",
        ),
        (
            &["set", "colour", "red"],
            "Unknown configuration key: 'colour'",
        ),
        (
            &["set", "subfolders_are_namespaces", "yes"],
            "must be 'true' or 'false'",
        ),
        (&["set", "digits", "0"], "must be a number from 1 to 9"),
        (&["set", "digits", "10"], "must be a number from 1 to 9"),
        (&["set", "allowed_kinds", "USR"], "Use 'req kind'"),
    ] {
        let output = req(tmp.path(), &[&["config"], args].concat());
        assert_code(&output, 1);
        let stderr = stderr(&output);
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn settings_can_be_changed_without_init() {
    let tmp = TempDir::new().unwrap();
    let files = || -> Vec<_> { snapshot(&tmp).into_iter().map(|(name, _)| name).collect() };
    req_ok(tmp.path(), &["create", "auth-USR", "--title", "A"]);

    req_ok(tmp.path(), &["config", "set", "digits", "4"]);
    req_ok(tmp.path(), &["sync", "--what", "paths", "--yes"]);
    assert_eq!(files(), ["auth-USR-0001.md"]);

    let key = "subfolders_are_namespaces";
    for (value, expected) in [("true", "auth/USR/0001.md"), ("false", "auth-USR-0001.md")] {
        req_ok(tmp.path(), &["config", "set", key, value]);
        req_ok(tmp.path(), &["sync", "--what", "paths", "--yes"]);
        assert!(tmp.path().join(expected).exists(), "{expected}");
        req_ok(tmp.path(), &["validate"]);
    }

    // A mistyped root isn't created.
    let missing = tmp.path().join("missing");
    assert_code(&req(&missing, &["config", "set", "digits", "4"]), 1);
    assert!(!missing.exists());
}
