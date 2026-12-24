//! `req config`.

use tempfile::TempDir;

use super::{assert_code, req, req_ok, stderr};

#[test]
fn values_can_be_set_and_read_back() {
    let tmp = TempDir::new().unwrap();
    let get = |key| req_ok(tmp.path(), &["config", "get", key]);

    req_ok(tmp.path(), &["init"]);
    assert_eq!(get("digits"), "3\n");

    for key in ["subfolders_are_namespaces", "allow_unrecognised"] {
        assert_eq!(get(key), "false\n");
        req_ok(tmp.path(), &["config", "set", key, "true"]);
        assert_eq!(get(key), "true\n");
        let all = req_ok(tmp.path(), &["config", "show"]);
        assert!(all.contains(&format!("{key}: true")), "{all}");
    }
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
        (
            &["set", "allow_unrecognised", "yes"],
            "must be 'true' or 'false'",
        ),
    ] {
        let output = req(tmp.path(), &[&["config"], args].concat());
        assert_code(&output, 1);
        let stderr = stderr(&output);
        assert!(stderr.contains(message), "{stderr}");
    }
}
