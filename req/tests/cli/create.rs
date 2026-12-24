//! `req create`.

use tempfile::TempDir;

use super::{req_ok, snapshot};

#[test]
fn only_the_kind_is_uppercased() {
    let tmp = TempDir::new().unwrap();
    for (kind, hrid) in [
        ("usr", "USR-001"),
        ("auth-SYS", "auth-SYS-001"),
        ("Auth-api-sys", "Auth-api-SYS-001"),
    ] {
        let output = req_ok(tmp.path(), &["create", kind, "--title", "A"]);
        assert_eq!(output, format!("Added requirement {hrid}\n"));
        let file = format!("{hrid}.md");
        assert!(snapshot(&tmp).iter().any(|(name, _)| *name == file));
    }
}
