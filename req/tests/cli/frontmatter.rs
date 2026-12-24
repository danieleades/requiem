//! Unrecognised frontmatter fields.

use std::fs;

use tempfile::TempDir;

use super::{A, B, C, req_ok, requirement, write};

const FIELDS: &str = "owner: alice\nticket: '1'\npriority: 1\nmyst:\n  keywords: [a, b]\n";

fn requirement_with_fields(uuid: &str, hrid: &str, parent: Option<(&str, &str)>) -> String {
    requirement(uuid, hrid, parent).replacen("\n---\n", &format!("\n{FIELDS}---\n"), 1)
}

#[test]
fn commands_keep_unrecognised_fields() {
    let tmp = TempDir::new().unwrap();
    write(
        &tmp,
        "USR-001.md",
        &requirement_with_fields(A, "USR-001", None),
    );
    write(&tmp, "USR-002.md", &requirement(B, "USR-002", None));
    write(
        &tmp,
        "SYS-001.md",
        &requirement_with_fields(C, "SYS-001", Some((A, "USR-001"))),
    );

    for args in [
        &["link", "SYS-001", "USR-002"][..],
        &["review", "--accept", "--all", "--yes"],
        &["rename", "USR-001", "USR-003", "--yes"],
        &["unlink", "SYS-001", "USR-002", "--yes"],
    ] {
        let before = fs::read_to_string(tmp.path().join("SYS-001.md")).unwrap();
        req_ok(tmp.path(), args);
        let after = fs::read_to_string(tmp.path().join("SYS-001.md")).unwrap();
        assert_ne!(before, after, "{args:?}");
        assert!(after.contains(&format!("\n{FIELDS}---\n")), "{after}");
    }

    assert_eq!(
        fs::read_to_string(tmp.path().join("USR-003.md")).unwrap(),
        requirement_with_fields(A, "USR-003", None)
    );
}

#[test]
fn editing_an_unrecognised_field_does_not_make_links_suspect() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(&tmp, "SYS-001.md", &requirement(B, "SYS-001", None));
    req_ok(tmp.path(), &["link", "SYS-001", "USR-001"]);

    write(
        &tmp,
        "USR-001.md",
        &requirement_with_fields(A, "USR-001", None),
    );
    req_ok(tmp.path(), &["review", "--accept", "--all", "--dry-run"]);
}
