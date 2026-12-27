//! `req graph`.

use tempfile::TempDir;

use super::{A, B, C, assert_code, req, req_ok, requirement, write};

#[test]
fn graph_links_parents_to_children() {
    let tmp = TempDir::new().unwrap();
    let title = r#"# USR-001 Say "hi" \o/"#;
    let parent = requirement(A, "USR-001", None).replace("# USR-001 Title", title);
    write(&tmp, "USR-001.md", &parent);
    // The stored parent HRID is outdated.
    let child = requirement(B, "SYS-001", Some((A, "USR-009")));
    write(&tmp, "SYS-001.md", &child);
    write(&tmp, "USR-002.md", &requirement(C, "USR-002", None));

    assert_eq!(
        req_ok(tmp.path(), &["graph"]),
        r#"digraph requirements {
  node [shape=box];
  "SYS-001" [label="SYS-001\nTitle"];
  "USR-001" [label="USR-001\nSay \"hi\" \\o/"];
  "USR-002" [label="USR-002\nTitle"];
  "USR-001" -> "SYS-001";
}
"#
    );

    for hrid in ["USR-001", "sys-001"] {
        let graph = req_ok(tmp.path(), &["graph", hrid]);
        assert!(graph.contains(r#""USR-001" -> "SYS-001";"#), "{graph}");
        assert!(!graph.contains("USR-002"), "{graph}");
    }
    assert_code(&req(tmp.path(), &["graph", "USR-003"]), 1);
}

#[test]
fn graph_keeps_missing_parents_apart_from_a_requirement_with_the_same_hrid() {
    let tmp = TempDir::new().unwrap();
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);
    write(&tmp, "USR-001.md", &requirement(C, "USR-001", None));

    assert_eq!(
        req_ok(tmp.path(), &["graph"]),
        format!(
            r#"digraph requirements {{
  node [shape=box];
  "SYS-001" [label="SYS-001\nTitle"];
  "USR-001" [label="USR-001\nTitle"];
  "{A}" -> "SYS-001";
  "{A}" [label="USR-001\n(missing)"];
}}
"#
        )
    );
}

#[test]
fn graph_shows_only_ancestors_or_descendants() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let middle = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &middle);
    let leaf = requirement(C, "SWR-001", Some((B, "SYS-001")));
    write(&tmp, "SWR-001.md", &leaf);

    for (flag, shown, hidden) in [
        ("--ancestors", r#""USR-001" -> "SYS-001";"#, "SWR-001"),
        ("--descendants", r#""SYS-001" -> "SWR-001";"#, "USR-001"),
    ] {
        let graph = req_ok(tmp.path(), &["graph", "SYS-001", flag]);
        assert!(graph.contains(shown), "{graph}");
        assert!(!graph.contains(hidden), "{graph}");
        assert_code(&req(tmp.path(), &["graph", flag]), 2);
    }

    // A missing parent is an ancestor too.
    std::fs::remove_file(tmp.path().join("USR-001.md")).unwrap();
    let graph = req_ok(tmp.path(), &["graph", "SYS-001", "--descendants"]);
    assert!(!graph.contains("USR-001"), "{graph}");
}
