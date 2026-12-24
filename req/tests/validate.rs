//! End-to-end tests of repository integrity checking, run against the `req`
//! binary because they depend on exit codes and output.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;
use tempfile::TempDir;

const A: &str = "00000000-0000-4000-8000-00000000000a";
const B: &str = "00000000-0000-4000-8000-00000000000b";
const C: &str = "00000000-0000-4000-8000-00000000000c";

fn store(config: &str) -> TempDir {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join(".req")).unwrap();
    write(
        &tmp,
        ".req/config.toml",
        &format!("_version = \"1\"\n{config}"),
    );
    tmp
}

fn write(tmp: &TempDir, name: &str, content: &str) {
    fs::write(tmp.path().join(name), content).unwrap();
}

fn requirement(uuid: &str, hrid: &str, parent: Option<(&str, &str)>) -> String {
    let parents = parent.map_or_else(String::new, |(uuid, hrid)| {
        format!("parents:\n- uuid: {uuid}\n  fingerprint: x\n  hrid: {hrid}\n")
    });
    format!(
        "---\n_version: '1'\nuuid: {uuid}\ncreated: 2025-01-01T00:00:00Z\n{parents}---\n# {hrid} \
         Title\n"
    )
}

fn req(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_req"))
        .arg("-r")
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// Run `req validate --output json`, checking the exit code.
fn validate_json(tmp: &TempDir, code: i32) -> Value {
    let output = req(tmp.path(), &["validate", "--output", "json"]);
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The names and contents of all files in the root.
fn snapshot(tmp: &TempDir) -> Vec<(String, String)> {
    let mut files: Vec<_> = fs::read_dir(tmp.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.file_name().unwrap().to_str().unwrap().to_string(),
                fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn broken_requirement_is_reported_but_other_markdown_is_not() {
    let tmp = store("allow_unrecognised = true\n");
    write(&tmp, "README.md", "# Read me\n");
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let healthy = validate_json(&tmp, 0);
    assert_eq!(healthy["status"], "healthy");
    assert_eq!(healthy["total_requirements"], 1);

    write(&tmp, "USR-002.md", "---\n_version: '1'\n---\n# USR-002\n");

    let report = validate_json(&tmp, 2);
    let structure = report["issues"]["structure"].as_array().unwrap();
    assert_eq!(structure.len(), 1);
    assert_eq!(structure[0]["type"], "invalid_file");
    assert!(structure[0]["path"]
        .as_str()
        .unwrap()
        .ends_with("USR-002.md"));
    assert!(structure[0]["reason"].as_str().unwrap().contains("uuid"));
    assert_eq!(report["summary"]["manual_issues"], 1);

    let table = req(tmp.path(), &["validate"]);
    assert_eq!(table.status.code(), Some(2));
    let table = stdout(&table);
    assert!(table.contains("✗ Structure:  1 issues found"), "{table}");
    assert!(table.contains("USR-002.md\n  ✗ invalid YAML"), "{table}");
    assert!(table.contains("  → Correct the YAML"), "{table}");

    let summary = req(tmp.path(), &["validate", "--output", "summary"]);
    assert_eq!(stdout(&summary), "issues=1\n");

    let quiet = req(tmp.path(), &["validate", "--quiet", "--output", "json"]);
    assert_eq!(quiet.status.code(), Some(2));
    assert_eq!(stdout(&quiet), "");
}

#[test]
fn all_problems_are_reported_together() {
    let tmp = store("allowed_kinds = [\"USR\", \"SYS\"]\n");
    write(&tmp, "README.md", "# Read me\n");
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(&tmp, "USR-002.md", &requirement(A, "USR-002", None));
    write(&tmp, "USR-003.md", &requirement(B, "USR-001", None));
    write(
        &tmp,
        "XYZ-001.md",
        &requirement("00000000-0000-4000-8000-00000000000d", "XYZ-001", None),
    );
    // The parent exists, in USR-003.md, so this must not be called broken.
    write(
        &tmp,
        "SYS-001.md",
        &requirement(C, "SYS-001", Some((B, "USR-001"))),
    );

    let report = validate_json(&tmp, 2);
    let types: Vec<_> = report["issues"]["structure"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        types,
        [
            "invalid_file",
            "duplicate_uuid",
            "duplicate_hrid",
            "disallowed_kind"
        ]
    );
    assert_eq!(report["issues"]["links"], serde_json::json!([]));
    assert_eq!(report["issues"]["suspect"], serde_json::json!([]));
}

#[test]
fn unloadable_repository_exits_with_1() {
    let tmp = store("not toml [[[");
    let output = req(tmp.path(), &["validate"]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn cycle_can_be_found_and_broken() {
    let tmp = store("");
    write(
        &tmp,
        "USR-001.md",
        &requirement(A, "USR-001", Some((B, "SYS-001"))),
    );
    write(
        &tmp,
        "SYS-001.md",
        &requirement(B, "SYS-001", Some((A, "USR-001"))),
    );

    let list = req(tmp.path(), &["list"]);
    assert_eq!(list.status.code(), Some(1));
    let stderr = String::from_utf8(list.stderr).unwrap();
    assert!(stderr.contains("SYS-001 → USR-001 → SYS-001"), "{stderr}");

    let report = validate_json(&tmp, 2);
    assert_eq!(
        report["issues"]["links"][0]["cycle"],
        serde_json::json!(["SYS-001", "USR-001", "SYS-001"])
    );
    let table = stdout(&req(tmp.path(), &["validate"]));
    assert!(table.contains("SYS-001 → USR-001 → SYS-001"), "{table}");

    let unlink = req(tmp.path(), &["unlink", "--yes", "USR-001", "SYS-001"]);
    assert!(unlink.status.success(), "{unlink:?}");
    assert!(req(tmp.path(), &["list"]).status.success());
}

#[test]
fn json_describes_broken_and_suspect_links() {
    let tmp = store("");
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(
        &tmp,
        "SYS-001.md",
        &requirement(B, "SYS-001", Some((A, "USR-001"))),
    );
    write(
        &tmp,
        "SYS-002.md",
        &requirement(
            C,
            "SYS-002",
            Some(("00000000-0000-4000-8000-0000000000ff", "USR-009")),
        ),
    );

    let issues = &validate_json(&tmp, 2)["issues"];
    assert_eq!(issues["links"][0]["type"], "broken_reference");
    assert_eq!(issues["links"][0]["parent"], "USR-009");
    assert_eq!(issues["suspect"][0]["stored_fingerprint"], "x");
    assert!(issues["suspect"][0]["current_fingerprint"].is_string());
    assert!(issues["suspect"][1]["current_fingerprint"].is_null());
}

#[test]
fn fix_changes_nothing_when_structure_is_damaged() {
    // Moving misplaced.md to its canonical path would overwrite the broken
    // or duplicate file there.
    for occupant in [
        "---\nuuid: broken\n---\n# USR-001\n".to_string(),
        requirement(B, "USR-001", None),
    ] {
        let tmp = store("allow_unrecognised = true\n");
        write(&tmp, "USR-001.md", &occupant);
        write(&tmp, "misplaced.md", &requirement(A, "USR-001", None));
        write(&tmp, "elsewhere.md", &requirement(C, "SYS-001", None));
        let before = snapshot(&tmp);

        // Not checking structure must not lift the protection.
        for args in [
            ["validate", "--fix", "--yes"].as_slice(),
            ["validate", "--fix", "--yes", "--check", "paths"].as_slice(),
        ] {
            let output = req(tmp.path(), args);
            assert_eq!(output.status.code(), Some(2), "{output:?}");
            assert_eq!(snapshot(&tmp), before);
        }
        assert_eq!(validate_json(&tmp, 2)["summary"]["fixable_issues"], 0);
    }
}

#[test]
fn fix_does_not_overwrite_an_occupied_path() {
    // Each file is at the other's canonical path.
    let tmp = store("");
    write(&tmp, "USR-001.md", &requirement(A, "USR-002", None));
    write(&tmp, "USR-002.md", &requirement(B, "USR-001", None));
    let before = snapshot(&tmp);

    let output = req(tmp.path(), &["validate", "--fix", "--yes"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(snapshot(&tmp), before);
}

#[test]
fn fix_still_repairs_undamaged_repositories() {
    let tmp = store("");
    write(&tmp, "misplaced.md", &requirement(A, "USR-001", None));

    let output = req(tmp.path(), &["validate", "--fix", "--yes"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(snapshot(&tmp)[0].0, "USR-001.md");
}
