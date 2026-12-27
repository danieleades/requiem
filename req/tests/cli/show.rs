//! `req show`.

use std::fs;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{A, B, C, assert_code, req, req_ok, requirement, stderr, stdout, write};

/// SYS-001 has the parent USR-001 and the child TST-001.
fn store() -> TempDir {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let content = requirement(B, "SYS-001", Some((A, "USR-001"))) + "\nThe body.\n";
    write(&tmp, "SYS-001.md", &content);
    write(
        &tmp,
        "TST-001.md",
        &requirement(C, "TST-001", Some((B, "SYS-001"))),
    );
    tmp
}

#[test]
fn json_describes_the_requirement_and_its_links() {
    let tmp = store();
    let show = |args: &[&str]| -> Value {
        let args = [&["show", "SYS-001", "--output", "json"], args].concat();
        serde_json::from_str(&req_ok(tmp.path(), &args)).unwrap()
    };

    let mut expected = json!({
        "hrid": "SYS-001",
        "kind": "SYS",
        "uuid": B,
        "created": "2025-01-01T00:00:00Z",
        "title": "Title",
        "tags": [],
        "parents": [{ "uuid": A, "hrid": "USR-001", "fingerprint": "x" }],
        "children": [{ "uuid": C, "hrid": "TST-001" }],
        "path": tmp.path().join("SYS-001.md"),
    });
    assert_eq!(show(&[]), expected);

    expected["body"] = json!("The body.");
    assert_eq!(show(&["--with-content"]), expected);
}

#[test]
fn text_formats_include_links_and_only_requested_content() {
    let tmp = store();
    for (format, parent, child) in [
        (
            "pretty",
            format!("• USR-001 ({A}) ⚠️"),
            format!("• TST-001 ({C})"),
        ),
        (
            "markdown",
            "- [USR-001](USR-001.md)".to_string(),
            "- [TST-001](TST-001.md)".to_string(),
        ),
    ] {
        let args = ["show", "SYS-001", "--output", format];
        let output = req_ok(tmp.path(), &args);
        assert!(output.contains(&parent), "{output}");
        assert!(output.contains(&child), "{output}");
        assert!(!output.contains("The body."), "{output}");

        let output = req_ok(tmp.path(), &[&args[..], &["--with-content"]].concat());
        assert!(output.contains("The body."), "{output}");
    }
}

#[test]
fn raw_prints_the_file_unchanged() {
    let tmp = store();
    let file = fs::read_to_string(tmp.path().join("SYS-001.md")).unwrap();
    assert_eq!(
        req_ok(tmp.path(), &["show", "SYS-001", "--output", "raw"]),
        file
    );
}

#[test]
fn unknown_requirement_is_an_error() {
    let output = req(store().path(), &["show", "SYS-009"]);
    assert_code(&output, 1);
    assert!(stderr(&output).contains("Requirement SYS-009 not found"));
}

#[test]
fn renamed_parent_is_shown_by_its_current_hrid() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let child = requirement(B, "SYS-001", Some((A, "USR-009")));
    write(&tmp, "SYS-001.md", &child);

    for args in [
        &["show", "SYS-001"][..],
        &["show", "SYS-001", "--output", "json"],
        &["show", "SYS-001", "--output", "markdown"],
        &["list"],
        &["list", "--output", "json"],
        &["graph"],
        &["review"],
    ] {
        let output = stdout(&req(tmp.path(), args));
        assert!(output.contains("USR-001"), "{args:?}: {output}");
        assert!(!output.contains("USR-009"), "{args:?}: {output}");
    }
}

#[test]
fn metadata_is_shown_once_wherever_the_file_is() {
    let tmp = store();
    let expected = req_ok(tmp.path(), &["show", "SYS-001"]);
    assert_eq!(expected.matches("UUID:").count(), 1, "{expected}");

    fs::rename(tmp.path().join("SYS-001.md"), tmp.path().join("moved.md")).unwrap();
    let output = req_ok(tmp.path(), &["show", "SYS-001"]);
    assert_eq!(output.replace("moved.md", "SYS-001.md"), expected);
}

#[test]
fn metadata_is_shown_before_a_load_error() {
    let tmp = store();
    write(&tmp, "USR-002.md", "---\n_version: '1'\n---\n");
    let output = req(tmp.path(), &["show", "SYS-001"]);
    assert_code(&output, 1);
    assert!(stdout(&output).contains(B), "{output:?}");
    assert!(!stdout(&output).contains("Parents"), "{output:?}");
    assert!(stderr(&output).contains("USR-002.md"), "{output:?}");

    let json = req(tmp.path(), &["show", "SYS-001", "--output", "json"]);
    assert_code(&json, 1);
    assert_eq!(stdout(&json), "");
}
