//! `req list` table output.

use super::{A, B, req, req_ok, requirement, stderr, stdout, write};

#[test]
fn table_shows_default_columns() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);

    assert_eq!(
        req_ok(tmp.path(), &["list"]),
        [
            "Listing requirements (view: summary, filters: none, limit: 200)\n",
            "HRID     Title  Kind  Parents  Children  Tags  \n",
            "-------  -----  ----  -------  --------  ----  \n",
            "SYS-001  Title  SYS   USR-001                  \n",
            "USR-001  Title  USR            SYS-001         \n",
        ]
        .concat()
    );
}

#[test]
fn ids_are_sorted_as_numbers() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp, "USR-1000.md", &requirement(A, "USR-1000", None));
    write(&tmp, "USR-999.md", &requirement(B, "USR-999", None));

    let list = req_ok(tmp.path(), &["list", "--quiet"]);
    assert_eq!(list, "USR-999\nUSR-1000\n");
}

#[test]
fn tree_includes_requirements_whose_parents_are_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);

    let tree = req_ok(tmp.path(), &["list", "--view", "tree", "--quiet"]);
    assert_eq!(tree, "SYS-001 Title\n");
}

#[test]
fn logs_do_not_mix_with_output() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    // Skipping this file is logged by another thread.
    write(&tmp, "README.md", "# Read me\n");

    let output = req(tmp.path(), &["-vv", "list", "--quiet"]);
    assert_eq!(stdout(&output), "USR-001\n");
    assert!(stderr(&output).contains("README.md"), "{output:?}");
}
