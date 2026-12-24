//! `req move` and `req rename`.

use std::fs;

use tempfile::TempDir;

use super::{assert_code, req, req_ok, snapshot};

/// SYS-001 and SYS-002 are children of USR-001. SYS-002 is also a child of
/// USR-002.
fn store() -> TempDir {
    let tmp = TempDir::new().unwrap();
    for args in [
        &["create", "USR", "--title", "A"][..],
        &["create", "USR", "--title", "B"],
        &["create", "SYS", "--title", "C", "--parent", "USR-001"],
        &[
            "create",
            "SYS",
            "--title",
            "D",
            "--parent",
            "USR-001,USR-002",
        ],
    ] {
        req_ok(tmp.path(), args);
    }
    tmp
}

/// The sorted parent HRIDs stored in a requirement file.
fn parent_hrids(tmp: &TempDir, name: &str) -> Vec<String> {
    let content = fs::read_to_string(tmp.path().join(name)).unwrap();
    let mut hrids: Vec<_> = content
        .lines()
        .filter_map(|line| line.trim().strip_prefix("hrid: "))
        .map(str::to_string)
        .collect();
    hrids.sort();
    hrids
}

#[test]
fn changing_the_hrid_updates_every_child() {
    for args in [
        ["rename", "USR-001", "USR-005", "--yes"],
        ["move", "USR-001", "USR-005.md", "--yes"],
    ] {
        let tmp = store();
        let output = req_ok(tmp.path(), &args);
        assert!(output.contains("2 children"), "{output}");

        assert_eq!(parent_hrids(&tmp, "SYS-001.md"), ["USR-005"], "{args:?}");
        assert_eq!(
            parent_hrids(&tmp, "SYS-002.md"),
            ["USR-002", "USR-005"],
            "{args:?}"
        );
        req_ok(tmp.path(), &["validate"]);
    }
}

#[test]
fn moving_without_changing_the_hrid_leaves_children_unchanged() {
    let tmp = store();
    let mut expected = snapshot(&tmp);
    expected.retain(|(name, _)| name != "USR-001.md");

    req_ok(
        tmp.path(),
        &["move", "USR-001", "archive/USR-001.md", "--yes"],
    );

    assert!(fs::exists(tmp.path().join("archive/USR-001.md")).unwrap());
    assert_eq!(snapshot(&tmp), expected);
}

#[test]
fn rename_moves_the_file_to_its_canonical_path() {
    let tmp = store();
    req_ok(
        tmp.path(),
        &["move", "USR-001", "archive/USR-001.md", "--yes"],
    );
    req_ok(tmp.path(), &["rename", "USR-001", "USR-005", "--yes"]);

    assert!(fs::exists(tmp.path().join("USR-005.md")).unwrap());
    assert!(!fs::exists(tmp.path().join("archive/USR-001.md")).unwrap());
}

#[test]
fn nothing_changes_when_refused_or_cancelled() {
    let tmp = store();
    let before = snapshot(&tmp);
    for (args, code) in [
        // Another requirement has the HRID.
        (&["rename", "USR-001", "USR-002", "--yes"][..], 1),
        (&["move", "USR-001", "USR-002.md", "--yes"], 1),
        // Stdin is empty, so the prompt is cancelled.
        (&["rename", "USR-001", "USR-005"], 130),
        (&["move", "USR-001", "USR-005.md"], 130),
    ] {
        assert_code(&req(tmp.path(), args), code);
        assert_eq!(snapshot(&tmp), before, "{args:?}");
    }
}
