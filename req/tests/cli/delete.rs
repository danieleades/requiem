//! `req delete`.

use tempfile::TempDir;

use super::{req, req_ok, snapshot};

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
        req_ok(tmp.path(), args);
    }
    tmp
}

/// The HRIDs of the requirements left on disk.
fn remaining(tmp: &TempDir) -> Vec<String> {
    snapshot(tmp)
        .into_iter()
        .map(|(name, _)| name.trim_end_matches(".md").to_string())
        .collect()
}

const ALL: [&str; 5] = ["SYS-001", "SYS-002", "TST-001", "USR-001", "USR-002"];

#[test]
fn cascade_deletes_only_descendants_left_without_a_parent() {
    let tmp = store();
    req_ok(tmp.path(), &["delete", "USR-001", "--cascade", "--yes"]);
    assert_eq!(remaining(&tmp), ["SYS-002", "USR-002"]);

    // The surviving child no longer refers to the deleted parent.
    req_ok(tmp.path(), &["validate"]);
}

#[test]
fn orphan_keeps_children_and_unlinks_them() {
    let tmp = store();
    req_ok(tmp.path(), &["delete", "USR-001", "--orphan", "--yes"]);
    assert_eq!(
        remaining(&tmp),
        ["SYS-001", "SYS-002", "TST-001", "USR-002"]
    );
    req_ok(tmp.path(), &["validate"]);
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

#[test]
fn dry_run_lists_every_affected_requirement() {
    let tmp = store();
    for (mode, expected) in [
        (
            "--cascade",
            "\
Would delete:
  • SYS-001
  • TST-001
  • USR-001

Would keep, but unlink from deleted parents:
  • SYS-002

Total: 3 to delete, 1 to unlink
",
        ),
        (
            "--orphan",
            "\
Would delete:
  • USR-001

Would keep, but unlink from deleted parents:
  • SYS-001
  • SYS-002

Total: 1 to delete, 2 to unlink
",
        ),
    ] {
        // `--yes` must not override it.
        let args = ["delete", "USR-001", mode, "--dry-run", "--yes"];
        assert_eq!(req_ok(tmp.path(), &args), expected);
        assert_eq!(remaining(&tmp), ALL);
    }
}
