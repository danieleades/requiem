//! `req move`.

use std::{fs, process::Command};

use tempfile::TempDir;

use super::{A, B, assert_code, req, req_ok, requirement, snapshot, stderr, stdout, write};

/// USR-001 and its child SYS-001, with only those kinds allowed.
fn store() -> TempDir {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join(".req")).unwrap();
    write(
        &tmp,
        ".req/config.toml",
        "_version = \"1\"\nallowed_kinds = [\"USR\", \"SYS\"]\n",
    );
    write(&tmp, "USR-001.md", &requirement(A, "USR-001", None));
    write(
        &tmp,
        "SYS-001.md",
        &requirement(B, "SYS-001", Some((A, "USR-001"))),
    );
    tmp
}

#[test]
fn refuses_paths_that_would_not_be_loaded() {
    let tmp = store();
    let before = snapshot(&tmp);

    for (path, message) in [
        ("FOO-001.md", "Kind 'FOO' is not allowed"),
        ("USR-002.txt", "not a .md file"),
        ("../USR-009.md", "not under root"),
        (".req/USR-002.md", "requirements cannot be stored in"),
    ] {
        // Without `--yes`, a prompt would be cancelled with a different code.
        for args in [
            &["move", "USR-001", path][..],
            &["move", "USR-001", path, "-y"],
        ] {
            let output = req(tmp.path(), args);
            assert_code(&output, 1);
            assert_eq!(stdout(&output), "", "{path}");
            assert!(stderr(&output).contains(message), "{}", stderr(&output));
            assert_eq!(snapshot(&tmp), before, "{path}");
        }
        assert!(!tmp.path().join(path).exists(), "{path}");
    }

    let listed = req_ok(tmp.path(), &["list"]);
    assert!(listed.contains("USR-001") && listed.contains("SYS-001"));
}

#[test]
fn accepts_an_absolute_path_with_the_default_root() {
    let tmp = store();
    // Unix reports the working directory with symlinks resolved.
    let root = if cfg!(unix) {
        tmp.path().canonicalize().unwrap()
    } else {
        tmp.path().to_path_buf()
    };

    let output = Command::new(env!("CARGO_BIN_EXE_req"))
        .current_dir(&root)
        .args(["move", "USR-001", "-y"])
        .arg(root.join("sub/USR-002.md"))
        .output()
        .unwrap();
    assert_code(&output, 0);

    assert!(root.join("sub/USR-002.md").exists());
    assert!(!root.join("USR-001.md").exists());
    assert!(
        fs::read_to_string(root.join("SYS-001.md"))
            .unwrap()
            .contains("hrid: USR-002")
    );
    req_ok(&root, &["list"]);
}
