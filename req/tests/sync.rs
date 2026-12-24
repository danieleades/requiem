//! End-to-end tests of `req sync`, run against the `req` binary because they
//! depend on exit codes and files on disk.

use std::{
    fs,
    process::{Command, Output},
};

use tempfile::TempDir;

fn sync_paths(tmp: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_req"))
        .arg("-r")
        .arg(tmp.path())
        .args(["sync", "--what", "paths"])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn sync_paths_refuses_to_overwrite_and_moves_nothing() {
    let tmp = TempDir::new().unwrap();
    // USR-001 and USR-002 are at each other's locations; USR-003 could move.
    let files = [("USR-002.md", 1), ("USR-001.md", 2), ("USR-009.md", 3)].map(|(name, id)| {
        let content = format!(
            "---\n_version: '1'\nuuid: 00000000-0000-4000-8000-00000000000{id}\ncreated: \
             2025-01-01T00:00:00Z\n---\n# USR-00{id} Title\n"
        );
        fs::write(tmp.path().join(name), &content).unwrap();
        (name, content)
    });

    for args in [&["--yes"][..], &["--dry-run"]] {
        let output = sync_paths(&tmp, args);
        assert!(!output.status.success(), "{output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("would overwrite"), "{stderr}");
    }

    for (name, content) in files {
        assert_eq!(fs::read_to_string(tmp.path().join(name)).unwrap(), content);
    }
    assert!(!tmp.path().join("USR-003.md").exists());
}
