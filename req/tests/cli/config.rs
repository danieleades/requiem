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
        (&["set", "digits", "four"], "must be a whole number"),
        (&["set", "digits", "10"], "must be from 1 to 9, not 10"),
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

#[test]
fn the_cache_is_opt_in_and_not_used_to_validate() {
    let tmp = TempDir::new().unwrap();
    let cache = tmp.path().join(".req/cache");
    req_ok(tmp.path(), &["create", "USR", "--title", "A"]);
    let expected = req_ok(tmp.path(), &["list"]);
    assert!(!cache.exists());

    let message = req_ok(tmp.path(), &["config", "set", "cache", "true"]);
    assert!(!message.contains("req sync"), "{message}");
    assert_eq!(req_ok(tmp.path(), &["config", "get", "cache"]), "true\n");
    req_ok(tmp.path(), &["validate"]);
    assert!(!cache.exists());

    assert_eq!(req_ok(tmp.path(), &["list"]), expected);
    let ignore = std::fs::read_to_string(cache.join(".gitignore")).unwrap();
    assert_eq!(ignore, "*\n");
}
