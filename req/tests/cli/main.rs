//! End-to-end tests, run against the `req` binary because they depend on
//! arguments, exit codes, output and files on disk.

use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

use tempfile::TempDir;

mod complete;
mod config;
mod create;
mod delete;
mod frontmatter;
mod graph;
mod json;
mod kind;
mod link;
mod list;
mod r#move;
mod move_and_rename;
mod review;
mod show;
mod status;
mod sync;
mod validate;

/// Run `req` with an empty stdin, so that prompts are declined.
fn req(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_req"))
        .arg("--root")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("req should run")
}

/// Run `req`, check that it succeeds, and return its output.
#[track_caller]
fn req_ok(root: &Path, args: &[&str]) -> String {
    let output = req(root, args);
    assert_code(&output, 0);
    stdout(&output)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[track_caller]
fn assert_code(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        stdout(output),
        stderr(output)
    );
}

fn write(tmp: &TempDir, name: &str, content: &str) {
    fs::write(tmp.path().join(name), content).unwrap();
}

/// The content of a requirement file, with an outdated fingerprint for the
/// parent.
fn requirement(uuid: &str, hrid: &str, parent: Option<(&str, &str)>) -> String {
    let parents = parent.map_or_else(String::new, |(uuid, hrid)| {
        format!("parents:\n- uuid: {uuid}\n  fingerprint: x\n  hrid: {hrid}\n")
    });
    format!(
        "---\n_version: '1'\nuuid: {uuid}\ncreated: 2025-01-01T00:00:00Z\n{parents}---\n# {hrid} \
         Title\n"
    )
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

const A: &str = "00000000-0000-4000-8000-00000000000a";
const B: &str = "00000000-0000-4000-8000-00000000000b";
const C: &str = "00000000-0000-4000-8000-00000000000c";

#[test]
fn closed_pipe_stops_quietly() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    let child = requirement(B, "SYS-001", Some((A, "USR-001")));
    write(&tmp, "SYS-001.md", &child);

    for args in [
        &["status"][..],
        &["list"],
        &["list", "--output", "json"],
        &["show", "SYS-001"],
        &["graph"],
        &["config", "show"],
        &["complete", "bash"],
        // These would otherwise exit with 2 because of the suspect link.
        &["review"],
        &["validate"],
    ] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = Command::new(env!("CARGO_BIN_EXE_req"))
            .arg("--root")
            .arg(tmp.path())
            .args(args)
            .stdout(writer)
            .output()
            .unwrap();
        assert_eq!(stderr(&output), "", "{args:?}");
        assert_code(&output, 141);
    }

    // Here stderr is the closed pipe.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = Command::new(env!("CARGO_BIN_EXE_req"))
        .arg("--root")
        .arg(tmp.path())
        .args(["delete", "USR-001"])
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(141));
}
