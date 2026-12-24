//! End-to-end tests of `req delete`.

use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

use tempfile::TempDir;

fn req(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_req"))
        .arg("--root")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// USR-001 has children SYS-001, which has the child TST-001, and SYS-002,
/// which also has the parent USR-002.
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
        &["create", "TST", "--title", "E", "--parent", "SYS-001"],
    ] {
        let output = req(tmp.path(), args);
        assert!(output.status.success(), "{output:?}");
    }
    tmp
}

/// The HRIDs of the requirements left on disk.
fn remaining(tmp: &TempDir) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(tmp.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

const ALL: [&str; 5] = ["SYS-001", "SYS-002", "TST-001", "USR-001", "USR-002"];

#[test]
fn cascade_deletes_only_descendants_left_without_a_parent() {
    let tmp = store();
    let output = req(tmp.path(), &["delete", "USR-001", "--cascade", "--yes"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(remaining(&tmp), ["SYS-002", "USR-002"]);

    // The surviving child no longer refers to the deleted parent.
    let output = req(tmp.path(), &["validate"]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn orphan_keeps_children_and_unlinks_them() {
    let tmp = store();
    let output = req(tmp.path(), &["delete", "USR-001", "--orphan", "--yes"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        remaining(&tmp),
        ["SYS-001", "SYS-002", "TST-001", "USR-002"]
    );
    let output = req(tmp.path(), &["validate"]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn nothing_is_deleted_when_refused_previewed_or_cancelled() {
    let tmp = store();
    for (args, code) in [
        // Has children.
        (&["USR-001", "--yes"][..], 1),
        (&["USR-009", "--yes"], 1),
        (&["USR-001", "--cascade", "--dry-run"], 0),
        // Stdin is empty, so the prompt is cancelled.
        (&["TST-001"], 130),
    ] {
        let output = req(tmp.path(), &[&["delete"], args].concat());
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        assert_eq!(remaining(&tmp), ALL, "{args:?}");
    }
}
