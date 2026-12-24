//! `req list` table output.

use super::{A, B, req_ok, requirement, write};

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
