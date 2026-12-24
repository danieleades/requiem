//! The `exclude` setting.

use std::fs;

use tempfile::TempDir;

use super::{A, B, assert_code, req, req_ok, requirement, stderr, write};

const README: &str = "# Read me\n";

/// A store with one requirement, a README and a draft.
fn store(exclude: &str) -> TempDir {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join(".req")).unwrap();
    fs::create_dir_all(tmp.path().join("drafts/old")).unwrap();
    write(
        &tmp,
        ".req/config.toml",
        &format!("_version = \"1\"\nexclude = {exclude}\n"),
    );
    write(&tmp, "README.md", README);
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(
        &tmp,
        "drafts/old/USR-009.md",
        &requirement(B, "USR-009", None),
    );
    tmp
}

#[test]
fn excluded_files_are_skipped_but_broken_requirements_are_not() {
    let tmp = store(r#"["README.md", "drafts/**"]"#);

    let list = req_ok(tmp.path(), &["list"]);
    assert!(list.contains("USR-001"), "{list}");
    assert!(!list.contains("USR-009"), "{list}");
    req_ok(tmp.path(), &["status"]);
    req_ok(tmp.path(), &["validate"]);

    write(&tmp, "USR-002.md", "---\ncreated: never\n---\n# USR-002\n");
    let output = req(tmp.path(), &["list"]);
    assert_code(&output, 1);
    assert!(stderr(&output).contains("USR-002.md"), "{output:?}");
}

#[test]
fn create_refuses_excluded_paths() {
    let tmp = store(r#"["README.md", "drafts", "SYS-*.md"]"#);

    let output = req(tmp.path(), &["create", "SYS", "--title", "New"]);
    assert_code(&output, 1);
    let stderr = stderr(&output);
    assert!(stderr.contains("SYS-001.md is excluded"), "{stderr}");
    assert!(!tmp.path().join("SYS-001.md").exists());
}

#[test]
fn sync_refuses_excluded_paths() {
    let tmp = store(r#"["README.md", "drafts", "SYS-*.md"]"#);
    write(&tmp, "misplaced.md", &requirement(B, "SYS-001", None));

    let output = req(tmp.path(), &["sync", "--what", "paths", "--yes"]);
    assert_code(&output, 1);
    assert!(stderr(&output).contains("is excluded"), "{output:?}");
    assert!(tmp.path().join("misplaced.md").exists());
}

#[test]
fn move_does_not_overwrite_an_excluded_file() {
    let tmp = store(r#"["README.md", "drafts", "USR-005.md"]"#);
    write(&tmp, "USR-005.md", README);

    let target = tmp.path().join("USR-005.md");
    let target = target.to_str().unwrap();
    for args in [
        ["move", "USR-001", target, "--yes"],
        ["rename", "USR-001", "USR-005", "--yes"],
    ] {
        let output = req(tmp.path(), &args);
        assert_code(&output, 1);
        assert!(stderr(&output).contains("overwritten"), "{output:?}");
    }
    assert_eq!(fs::read_to_string(target).unwrap(), README);
    assert!(tmp.path().join("USR-001.md").exists());
}

#[test]
fn invalid_pattern_is_named() {
    let tmp = store(r#"["drafts/**x"]"#);
    for command in ["list", "validate"] {
        let output = req(tmp.path(), &[command]);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("invalid exclude pattern 'drafts/**x'"),
            "{output:?}"
        );
    }
}

#[test]
fn config_shows_patterns() {
    let tmp = store(r#"["README.md", "drafts/**"]"#);
    let all = req_ok(tmp.path(), &["config", "show"]);
    assert!(
        all.contains(r#"exclude: ["README.md", "drafts/**"]"#),
        "{all}"
    );
    let get = |tmp: &TempDir| req_ok(tmp.path(), &["config", "get", "exclude"]);
    assert_eq!(get(&tmp), "README.md\ndrafts/**\n");
    assert_eq!(get(&store("[]")), "[]\n");
}
