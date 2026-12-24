//! `req sync`.

use std::fs;

use tempfile::TempDir;

use super::{A, B, C, assert_code, req, req_ok, requirement, snapshot, stderr, stdout, write};

#[test]
fn paths_refuses_to_overwrite_and_moves_nothing() {
    let tmp = TempDir::new().unwrap();
    // USR-001 and USR-002 are at each other's locations; USR-003 could move.
    write(&tmp, "USR-002.md", &requirement(A, "USR-001", None));
    write(&tmp, "USR-001.md", &requirement(B, "USR-002", None));
    write(&tmp, "USR-009.md", &requirement(C, "USR-003", None));
    let before = snapshot(&tmp);

    for option in ["--yes", "--dry-run"] {
        let output = req(tmp.path(), &["sync", "--what", "paths", option]);
        assert_code(&output, 1);
        let stderr = stderr(&output);
        assert!(stderr.contains("would overwrite"), "{stderr}");
        assert_eq!(snapshot(&tmp), before);
    }
}

#[test]
fn updates_parent_hrids_and_paths() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "misplaced.md", &requirement(A, "USR-002", None));
    // The parent used to be USR-001.
    write(
        &tmp,
        "SYS-001.md",
        &requirement(B, "SYS-001", Some((A, "USR-001"))),
    );
    let before = snapshot(&tmp);

    for what in ["parents", "paths"] {
        assert_code(&req(tmp.path(), &["sync", "--what", what, "--check"]), 2);
        req_ok(tmp.path(), &["sync", "--what", what, "--dry-run"]);
        assert_eq!(snapshot(&tmp), before, "{what}");
    }

    for what in ["parents", "paths"] {
        req_ok(tmp.path(), &["sync", "--what", what, "--yes"]);
        req_ok(tmp.path(), &["sync", "--what", what, "--check"]);
    }
    let after = snapshot(&tmp);
    assert_eq!(after[0].0, "SYS-001.md");
    assert!(after[0].1.contains("hrid: USR-002"), "{}", after[0].1);
    assert_eq!(after[1].0, "USR-002.md");
}

#[test]
fn all_changes_nothing_if_a_file_cannot_be_moved() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "misplaced.md", &requirement(A, "USR-002", None));
    write(&tmp, "USR-002.md", "# Not a requirement\n");
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);
    let before = snapshot(&tmp);

    let output = req(tmp.path(), &["sync", "--what", "all", "--yes"]);
    assert_code(&output, 1);
    assert!(stderr(&output).contains("would overwrite"), "{output:?}");
    assert_eq!(snapshot(&tmp), before);

    fs::remove_file(tmp.path().join("USR-002.md")).unwrap();
    req_ok(tmp.path(), &["sync", "--what", "all", "--yes"]);
    req_ok(tmp.path(), &["sync", "--what", "all", "--check"]);
}

#[test]
fn quiet_does_not_skip_the_confirmation_before_moving_files() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "misplaced.md", &requirement(A, "USR-001", None));
    let before = snapshot(&tmp);

    for args in [
        &["sync", "--what", "paths", "--quiet"][..],
        &["sync", "--what", "all", "--quiet"],
        &["validate", "--fix", "--quiet"],
    ] {
        let output = req(tmp.path(), args);
        assert_code(&output, 130);
        let output = [stdout(&output), stderr(&output)].concat();
        assert!(output.contains("misplaced.md"), "{output}");
        assert_eq!(snapshot(&tmp), before, "{args:?}");
    }
}
