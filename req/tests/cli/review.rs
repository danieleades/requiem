//! `req review --accept` and the command aliases.

use std::{fs, path::Path};

use serde_json::Value;
use tempfile::TempDir;

use super::{assert_code, req, req_ok, stderr, stdout};

/// The remaining suspect links as sorted `CHILD PARENT` lines.
fn suspects(root: &Path) -> Vec<String> {
    let output = req(root, &["review", "--quiet"]);
    let mut lines: Vec<_> = stdout(&output).lines().map(ToOwned::to_owned).collect();
    assert_code(&output, if lines.is_empty() { 0 } else { 2 });
    lines.sort();
    lines
}

#[track_caller]
fn assert_no_suspects(root: &Path) {
    assert_eq!(suspects(root), Vec::<String>::new());
}

/// Change a requirement's content so that links to it become suspect.
fn touch(root: &Path, hrid: &str) {
    let path = root.join(format!("{hrid}.md"));
    let mut content = fs::read_to_string(&path).unwrap();
    content.push_str("\nChanged.\n");
    fs::write(path, content).unwrap();
}

/// A store with USR-001 and USR-002, where SYS-001 and TST-001 are children of
/// USR-001 and SYS-002 is a child of USR-002. No link is suspect.
fn clean_store() -> TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for args in [
        &["create", "USR", "--title", "One", "--body", "a"][..],
        &["create", "USR", "--title", "Two", "--body", "b"],
        &["create", "SYS", "--title", "C", "--parent", "USR-001"],
        &["create", "SYS", "--title", "D", "--parent", "USR-002"],
        &["create", "TST", "--title", "E", "--parent", "USR-001"],
    ] {
        req_ok(root, args);
    }
    assert_no_suspects(root);
    tmp
}

/// [`clean_store`] with all three links suspect.
fn suspect_store() -> TempDir {
    let tmp = clean_store();
    touch(tmp.path(), "USR-001");
    touch(tmp.path(), "USR-002");
    assert_eq!(
        suspects(tmp.path()),
        ["SYS-001 USR-001", "SYS-002 USR-002", "TST-001 USR-001"]
    );
    tmp
}

#[test]
fn accept_all_without_filters_accepts_everything() {
    let tmp = suspect_store();
    let output = req(tmp.path(), &["review", "--accept", "--all", "--yes"]);
    assert_code(&output, 0);
    assert!(stdout(&output).contains("Accepted 3 suspect links"));
    assert_no_suspects(tmp.path());
}

#[test]
fn accept_all_only_accepts_links_matching_the_filter() {
    for (filter, accepted, remaining) in [
        (["--kind", "SYS"], 2, &["TST-001 USR-001"][..]),
        (
            ["--child", "SYS-001"],
            1,
            &["SYS-002 USR-002", "TST-001 USR-001"],
        ),
        (["--parent", "USR-001"], 2, &["SYS-002 USR-002"]),
    ] {
        let tmp = suspect_store();
        let mut args = vec!["review", "--accept", "--all", "--yes"];
        args.extend(filter);
        let output = req(tmp.path(), &args);
        assert_code(&output, 0);
        assert!(stdout(&output).contains(&format!("Accepted {accepted} suspect links")));
        assert_eq!(suspects(tmp.path()), remaining, "filter: {filter:?}");
    }
}

#[test]
fn dry_run_lists_links_without_accepting_them() {
    let tmp = suspect_store();
    for (args, expected) in [
        (
            &["--all"][..],
            "Would accept 3 suspect links across 3 files:",
        ),
        // `--yes` must not override it.
        (&["--all", "--yes", "--kind", "TST"], "TST-001 ← USR-001"),
        (
            &["--child", "SYS-001", "--parent", "USR-001"],
            "SYS-001 ← USR-001",
        ),
    ] {
        let args = [&["review", "--accept", "--dry-run"], args].concat();
        let output = req(tmp.path(), &args);
        assert_code(&output, 2);
        assert!(stdout(&output).contains(expected), "{}", stdout(&output));
        assert_eq!(suspects(tmp.path()).len(), 3, "{args:?}");
    }

    let output = req(
        clean_store().path(),
        &["review", "--accept", "--all", "--dry-run"],
    );
    assert_code(&output, 0);
}

#[test]
fn accept_all_with_no_matching_links_changes_nothing() {
    let tmp = suspect_store();
    let output = req(
        tmp.path(),
        &["review", "--accept", "--all", "--yes", "--kind", "USR"],
    );
    assert_code(&output, 0);
    assert!(stdout(&output).contains("No suspect links to accept."));
    assert_eq!(suspects(tmp.path()).len(), 3);
}

#[test]
fn cancelled_accept_changes_nothing() {
    let tmp = suspect_store();
    // stdin is closed, which counts as declining the prompt.
    let output = req(tmp.path(), &["review", "--accept", "--all"]);
    assert_code(&output, 130);
    assert_eq!(suspects(tmp.path()).len(), 3);
}

#[test]
fn accept_all_reports_links_with_missing_parents() {
    let tmp = suspect_store();
    fs::remove_file(tmp.path().join("USR-002.md")).unwrap();

    let output = req(tmp.path(), &["review", "--accept", "--all", "--yes"]);
    assert_code(&output, 2);
    assert!(stdout(&output).contains("Accepted 2 suspect links"));
    assert!(
        stderr(&output).contains("Cannot accept SYS-002 ← USR-002: parent requirement is missing")
    );
    assert_eq!(suspects(tmp.path()), ["SYS-002 USR-002"]);

    // Nothing is left to accept, so nothing is claimed as accepted.
    let output = req(tmp.path(), &["review", "--accept", "--all", "--yes"]);
    assert_code(&output, 2);
    assert!(!stdout(&output).contains("Accepted"));

    // A missing parent outside the filter doesn't affect the result.
    touch(tmp.path(), "USR-001");
    let output = req(
        tmp.path(),
        &["review", "--accept", "--all", "--yes", "--kind", "TST"],
    );
    assert_code(&output, 0);
}

#[test]
fn accept_single_link() {
    let tmp = suspect_store();
    let args = [
        "review", "--accept", "--child", "SYS-001", "--parent", "USR-001", "--yes",
    ];
    let output = req(tmp.path(), &args);
    assert_code(&output, 0);
    assert!(stdout(&output).contains("Accepted SYS-001 ← USR-001"));
    assert_eq!(suspects(tmp.path()), ["SYS-002 USR-002", "TST-001 USR-001"]);

    let output = req(tmp.path(), &args);
    assert_code(&output, 0);
    assert_eq!(
        stdout(&output).trim(),
        "No changes: link already up-to-date."
    );
}

#[test]
fn accept_single_unknown_relationship_is_a_usage_error() {
    // Both with and without suspect links elsewhere in the store.
    for tmp in [clean_store(), suspect_store()] {
        for (child, parent) in [
            ("SYS-001", "USR-002"),
            ("SYS-001", "USR-999"),
            ("SYS-999", "USR-001"),
        ] {
            let output = req(
                tmp.path(),
                &[
                    "review", "--accept", "--child", child, "--parent", parent, "--yes",
                ],
            );
            assert_code(&output, 64);
            assert_eq!(
                stderr(&output).trim(),
                format!("Unable to find parent {parent} for child {child}")
            );
        }
    }
}

#[test]
fn accept_single_with_missing_parent_leaves_link_suspect() {
    let tmp = suspect_store();
    fs::remove_file(tmp.path().join("USR-002.md")).unwrap();
    let output = req(
        tmp.path(),
        &[
            "review", "--accept", "--child", "SYS-002", "--parent", "USR-002", "--yes",
        ],
    );
    assert_code(&output, 2);
    assert!(stderr(&output).contains("parent requirement is missing"));
}

#[test]
fn accept_without_a_complete_selection_is_a_usage_error() {
    let tmp = suspect_store();
    for extra in [
        &[][..],
        &["--child", "SYS-001"],
        &["--parent", "USR-001"],
        &["--kind", "SYS"],
        &["--child", "SYS-001", "--parent", "USR-001", "--kind", "TST"],
    ] {
        let mut args = vec!["review", "--accept", "--yes"];
        args.extend(extra);
        assert_code(&req(tmp.path(), &args), 64);
    }
    assert_eq!(suspects(tmp.path()).len(), 3);
}

#[test]
fn parents_renamed_on_disk_have_their_current_hrid() {
    let tmp = suspect_store();
    let root = tmp.path();

    // Swap the HRIDs of USR-001 and USR-002 without updating the children.
    let one = fs::read_to_string(root.join("USR-001.md")).unwrap();
    let two = fs::read_to_string(root.join("USR-002.md")).unwrap();
    fs::write(
        root.join("USR-001.md"),
        two.replace("# USR-002", "# USR-001"),
    )
    .unwrap();
    fs::write(
        root.join("USR-002.md"),
        one.replace("# USR-001", "# USR-002"),
    )
    .unwrap();

    assert_eq!(
        suspects(root),
        ["SYS-001 USR-002", "SYS-002 USR-001", "TST-001 USR-002"]
    );
    let output = req(
        root,
        &["review", "--child", "SYS-001", "--format", "ndjson"],
    );
    let link: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(link["parent"]["title"], "One");
    let path = link["parent"]["path"].as_str().unwrap();
    assert!(path.ends_with("USR-002.md"), "{path}");

    let accept = |parent| {
        let args = ["review", "--accept", "--yes", "--child", "SYS-001"];
        req(root, &[&args[..], &["--parent", parent]].concat())
    };
    assert_code(&accept("USR-001"), 64);
    assert_code(&accept("USR-002"), 0);
    assert_eq!(suspects(root), ["SYS-002 USR-001", "TST-001 USR-002"]);

    req_ok(root, &["review", "--accept", "--all", "--yes"]);
    assert_no_suspects(root);
}

#[test]
fn missing_parents_are_reported() {
    let tmp = suspect_store();
    fs::remove_file(tmp.path().join("USR-002.md")).unwrap();

    let review = |args: &[&str]| stdout(&req(tmp.path(), &[&["review"], args].concat()));
    let link: Value =
        serde_json::from_str(&review(&["--parent", "USR-002", "--format", "ndjson"])).unwrap();
    assert_eq!(link["status"], "parent missing");
    assert_eq!(link["parent"]["path"], Value::Null);
    assert!(review(&[]).contains("D → (missing)"));
    assert!(review(&["--detail"]).contains("Parent is missing"));
}

#[test]
fn links_can_be_summarised_and_grouped() {
    let tmp = suspect_store();
    let output = req(tmp.path(), &["review", "--stats", "--group-by", "parent"]);
    assert_code(&output, 2);
    assert_eq!(
        stdout(&output),
        "\
Suspect Link Statistics

Total suspect links:       3
Unique parents affected:   2
Unique children affected:  3

By child requirement kind:
  SYS  →  *     2 links
  TST  →  *     1 links

Most affected parents:
  USR-001  (children: 2)
  USR-002  (children: 1)

Suspect Links by Parent (2 parents, 3 links total)

USR-001 (One)
├─  SYS-001  C
└─  TST-001  E

USR-002 (Two)
└─  SYS-002  D

"
    );
}

#[test]
fn former_command_names_are_aliases() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    req_ok(root, &["add", "USR", "--title", "One", "--body", "a"]);
    req_ok(root, &["add", "SYS", "--title", "C", "--parent", "USR-001"]);
    req_ok(root, &["suspect"]);

    touch(root, "USR-001");
    let output = req(root, &["suspect", "--quiet"]);
    assert_code(&output, 2);
    assert_eq!(stdout(&output).trim(), "SYS-001 USR-001");
}
