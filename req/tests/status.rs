//! End-to-end tests for the git deltas reported by `req status`.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;
use tempfile::{TempDir, tempdir};

/// Runs git, independently of the machine's configuration.
fn git(dir: &Path, args: &[&str]) {
    let output = isolated(Command::new("git"))
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should be installed");
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// Removes git state inherited from the environment running the tests.
fn isolated(mut command: Command) -> Command {
    for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(variable);
    }
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn commit(dir: &Path) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "--allow-empty", "-m", "test"]);
}

fn init() -> TempDir {
    let tmp = tempdir().unwrap();
    git(tmp.path(), &["init", "--quiet"]);
    tmp
}

fn status_command(root: &Path) -> Command {
    let mut command = isolated(Command::new(env!("CARGO_BIN_EXE_req")));
    command
        .arg("--root")
        .arg(root)
        .arg("status")
        .env("NO_COLOR", "1");
    command
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn json(command: &mut Command) -> Value {
    let output = command.args(["--output", "json"]).output().unwrap();
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|_| panic!("not JSON: {output:?}"))
}

/// Returns `(count, delta)` for a kind, or for the total.
fn figures(status: &Value, kind: &str) -> (u64, Option<i64>) {
    let entry = if kind == "total" {
        &status["total"]
    } else {
        status["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {status}"))
    };
    assert!(entry.get("delta").is_some(), "no delta in {entry}");
    (entry["count"].as_u64().unwrap(), entry["delta"].as_i64())
}

/// Writes a requirement with a UUID derived from `id`.
fn write_requirement(path: &Path, hrid: &str, id: u32, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!(
            "---\n_version: '1'\nuuid: 00000000-0000-4000-8000-{id:012}\ncreated: \
             2025-01-01T00:00:00Z\n---\n# {hrid} Title\n\n{body}\n"
        ),
    )
    .unwrap();
}

#[test]
fn reports_changes_since_head() {
    let tmp = init();
    let root = tmp.path();
    write_requirement(&root.join("USR-001.md"), "USR-001", 1, "");
    write_requirement(&root.join("SYS-001.md"), "SYS-001", 2, "");
    write_requirement(&root.join("TST-001.md"), "TST-001", 3, "");
    write_requirement(&root.join("TST-002.md"), "TST-002", 4, "");
    commit(root);

    write_requirement(&root.join("USR-002.md"), "USR-002", 5, "");
    write_requirement(&root.join("SYS-001.md"), "SYS-001", 2, "edited");
    fs::remove_file(root.join("TST-001.md")).unwrap();
    fs::remove_file(root.join("TST-002.md")).unwrap();

    let status = json(&mut status_command(root));
    assert_eq!(figures(&status, "USR"), (2, Some(1)));
    assert_eq!(figures(&status, "SYS"), (1, Some(0)));
    assert_eq!(figures(&status, "TST"), (0, Some(-2)));
    assert_eq!(figures(&status, "total"), (3, Some(-1)));

    let output = status_command(root).output().unwrap();
    assert!(output.status.success());
    let table = stdout(&output);
    for line in [
        "USR        2      +1",
        "SYS        1      0",
        "TST        0      -2",
        "Total      3      -1",
    ] {
        assert!(table.lines().any(|l| l == line), "no {line:?} in {table}");
    }
}

#[test]
fn removing_every_requirement_still_reports_deltas() {
    let tmp = init();
    let root = tmp.path();
    write_requirement(&root.join("USR-001.md"), "USR-001", 1, "");
    commit(root);
    fs::remove_file(root.join("USR-001.md")).unwrap();

    let status = json(&mut status_command(root));
    assert_eq!(figures(&status, "USR"), (0, Some(-1)));
}

#[test]
fn delta_is_unknown_without_a_baseline() {
    let assert_unknown = |command: &dyn Fn() -> Command| {
        let status = json(&mut command());
        assert_eq!(figures(&status, "USR"), (1, None));
        assert_eq!(figures(&status, "total"), (1, None));

        let output = command().output().unwrap();
        assert!(output.status.success());
        let table = stdout(&output);
        assert!(table.contains("USR        1      –\n"), "{table}");
        assert!(table.contains("Total      1      –\n"), "{table}");
    };

    // Not a repository
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("reqs");
    write_requirement(&root.join("USR-001.md"), "USR-001", 1, "");
    assert_unknown(&|| {
        let mut command = status_command(&root);
        command.env("GIT_CEILING_DIRECTORIES", tmp.path());
        command
    });

    // No commits
    git(tmp.path(), &["init", "--quiet"]);
    assert_unknown(&|| status_command(&root));

    // Root not tracked
    fs::write(tmp.path().join("other.txt"), "").unwrap();
    git(tmp.path(), &["add", "other.txt"]);
    git(tmp.path(), &["commit", "--quiet", "-m", "test"]);
    assert_unknown(&|| status_command(&root));

    // Git not installed
    commit(tmp.path());
    assert_unknown(&|| {
        let mut command = status_command(&root);
        command.env("PATH", tmp.path());
        command
    });
}

#[test]
fn moves_and_renames_do_not_change_the_count() {
    let tmp = init();
    let root = tmp.path();
    write_requirement(&root.join("USR-001.md"), "USR-001", 1, "");
    write_requirement(&root.join("USR-002.md"), "USR-002", 2, "");
    commit(root);

    fs::create_dir(root.join("moved")).unwrap();
    // The new name suggests another kind, but only the heading counts.
    fs::rename(root.join("USR-001.md"), root.join("moved/SYS-009.md")).unwrap();
    fs::remove_file(root.join("USR-002.md")).unwrap();
    write_requirement(&root.join("USR-003.md"), "USR-003", 2, "");

    let status = json(&mut status_command(root));
    assert_eq!(status["kinds"].as_array().unwrap().len(), 1);
    assert_eq!(figures(&status, "USR"), (2, Some(0)));
    assert_eq!(status["path_issues"], 1);
}

#[test]
fn baseline_selects_the_same_files_as_the_loader() {
    let tmp = init();
    let root = tmp.path().join("docs/my réqs");
    write_requirement(&root.join("a b/ü.md"), "NS-USR-001", 1, "");
    write_requirement(&root.join(".req/templates/USR.md"), "USR-099", 2, "");
    write_requirement(&root.join("USR-098.txt"), "USR-098", 3, "");
    // Outside the root
    write_requirement(&tmp.path().join("USR-097.md"), "USR-097", 4, "");
    fs::write(root.join("README.md"), "# Not a requirement\n").unwrap();
    fs::write(
        root.join(".req/config.toml"),
        "_version = \"1\"\nallow_unrecognised = true\n",
    )
    .unwrap();
    commit(tmp.path());

    let status = json(&mut status_command(&root));
    assert_eq!(figures(&status, "USR"), (1, Some(0)));
    assert_eq!(figures(&status, "total"), (1, Some(0)));
}

#[cfg(target_os = "linux")]
#[test]
fn handles_unusual_paths_and_links() {
    use std::{ffi::OsStr, os::unix};

    let tmp = init();
    let root = tmp.path().join("reqs");
    let non_utf8: &OsStr = unix::ffi::OsStrExt::from_bytes(b"\xff\n\t.md");
    write_requirement(&root.join(non_utf8), "USR-001", 1, "");
    write_requirement(&tmp.path().join("shared/two.md"), "USR-002", 2, "");
    unix::fs::symlink("../shared/two.md", root.join("two words.md")).unwrap();
    commit(tmp.path());

    let status = json(&mut status_command(&root));
    assert_eq!(figures(&status, "USR"), (2, Some(0)));

    // The target's content at HEAD is unknown, so the baseline is too.
    let external = tempdir().unwrap();
    write_requirement(&external.path().join("three.md"), "USR-003", 3, "");
    unix::fs::symlink(external.path().join("three.md"), root.join("three.md")).unwrap();
    commit(tmp.path());
    let status = json(&mut status_command(&root));
    assert_eq!(figures(&status, "USR"), (3, None));
}

#[test]
fn delta_is_unknown_with_a_submodule_in_the_root() {
    let library = init();
    write_requirement(&library.path().join("USR-001.md"), "USR-001", 1, "");
    commit(library.path());

    let tmp = init();
    write_requirement(&tmp.path().join("USR-002.md"), "USR-002", 2, "");
    let url = library.path().to_str().unwrap();
    git(tmp.path(), &["submodule", "--quiet", "add", url, "library"]);
    commit(tmp.path());

    let status = json(&mut status_command(tmp.path()));
    assert_eq!(figures(&status, "USR"), (2, None));
}

#[test]
fn ignores_repository_environment_set_by_hooks() {
    let other = init();
    commit(other.path());

    let tmp = init();
    write_requirement(&tmp.path().join("USR-001.md"), "USR-001", 1, "");
    commit(tmp.path());

    let status = json(
        status_command(tmp.path())
            .env("GIT_DIR", other.path().join(".git"))
            .env("GIT_WORK_TREE", other.path())
            .env("GIT_INDEX_FILE", "missing"),
    );
    assert_eq!(figures(&status, "USR"), (1, Some(0)));
}

#[test]
fn large_baseline_does_not_deadlock() {
    let tmp = init();
    // Both the request and the response are well over the usual 64 KiB pipe
    // buffer.
    let body = "Lorem ipsum. ".repeat(50);
    for id in 1..=2500 {
        let hrid = format!("USR-{id:03}");
        write_requirement(&tmp.path().join(format!("{hrid}.md")), &hrid, id, &body);
    }
    commit(tmp.path());

    let status = json(&mut status_command(tmp.path()));
    assert_eq!(figures(&status, "USR"), (2500, Some(0)));
}

#[test]
fn path_issues_are_reported_and_exit_with_code_two() {
    let tmp = tempdir().unwrap();
    write_requirement(&tmp.path().join("moved/USR-001.md"), "USR-001", 1, "");

    let output = status_command(tmp.path()).arg("--quiet").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "total=1 suspect=0 paths=1\n");
}
