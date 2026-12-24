//! `req complete`.

use std::path::Path;

use super::{assert_code, req};

#[cfg(not(feature = "unstable-hrid-completion"))]
#[test]
fn scripts_cover_commands_and_options() {
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let script = super::req_ok(Path::new("."), &["complete", shell]);
        for word in ["validate", "unlink", "cascade"] {
            assert!(script.contains(word), "{shell}: {word}");
        }
    }
}

#[test]
fn unknown_shell_is_a_usage_error() {
    assert_code(&req(Path::new("."), &["complete", "tcsh"]), 2);
}

#[cfg(feature = "unstable-hrid-completion")]
mod hrids {
    use std::{
        path::Path,
        process::{Command, Stdio},
    };

    use tempfile::TempDir;

    use crate::{A, B, C, assert_code, req, req_ok, requirement, stdout, write};

    /// The completions for the last word, requested the way the fish script
    /// does.
    fn complete(root: &Path, words: &[&str]) -> Vec<String> {
        let output = Command::new(env!("CARGO_BIN_EXE_req"))
            .env("COMPLETE", "fish")
            .current_dir(root)
            .args(["--", "req"])
            .args(words)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_code(&output, 0);
        stdout(&output).lines().map(ToOwned::to_owned).collect()
    }

    fn store() -> TempDir {
        let tmp = TempDir::new().unwrap();
        write(&tmp, "USR-002.md", &requirement(A, "USR-002", None));
        write(&tmp, "USR-001.md", &requirement(B, "USR-001", None));
        write(&tmp, "SYS-001.md", &requirement(C, "SYS-001", None));
        tmp
    }

    #[test]
    fn every_shell_has_a_script() {
        for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
            let script = req_ok(Path::new("."), &["complete", shell]);
            assert!(script.contains("COMPLETE"), "{shell}: {script}");
        }
    }

    #[test]
    fn every_hrid_argument_is_completed() {
        let tmp = store();
        for words in [
            &["create", "SYS", "--parent", "S"][..],
            &["delete", "S"],
            &["link", "S"],
            &["link", "USR-001", "S"],
            &["list", "S"],
            &["move", "S"],
            &["rename", "S"],
            &["review", "--child", "S"],
            &["review", "--parent", "S"],
            &["show", "S"],
            &["unlink", "S"],
            &["unlink", "USR-001", "S"],
        ] {
            assert_eq!(complete(tmp.path(), words), ["SYS-001\tTitle"], "{words:?}");
        }
        assert_eq!(complete(tmp.path(), &["rename", "SYS-001", "S"]), [""; 0]);
    }

    #[test]
    fn commands_and_options_are_completed() {
        let tmp = store();
        let commands = complete(tmp.path(), &["unl"]);
        assert_eq!(commands, ["unlink\tRemove a link between two requirements"]);
        let options = complete(tmp.path(), &["delete", "--cas"]);
        assert!(options[0].starts_with("--cascade\t"), "{options:?}");
    }

    #[test]
    fn hrids_are_completed_with_their_titles() {
        let tmp = store();
        let usr = ["USR-001\tTitle", "USR-002\tTitle"];
        for words in [
            &["show", "USR"][..],
            &["show", "usr-"],
            &["link", "SYS-001", "U"],
            &["review", "--accept", "--parent", "U"],
        ] {
            assert_eq!(complete(tmp.path(), words), usr, "{words:?}");
        }

        let parents = complete(tmp.path(), &["create", "SYS", "--parent", "USR-001,S"]);
        assert_eq!(parents, ["USR-001,SYS-001\tTitle"]);
    }

    #[test]
    fn hrids_come_from_the_given_root() {
        let tmp = store();
        let elsewhere = TempDir::new().unwrap();
        let root = tmp.path().to_str().unwrap();
        let words = ["--root", root, "show", "S"];
        assert_eq!(complete(elsewhere.path(), &words), ["SYS-001\tTitle"]);
    }

    #[test]
    fn unloadable_repository_has_no_hrids() {
        let tmp = store();
        write(&tmp, "broken.md", "---\n_version: '1'\n---\n");
        assert_code(&req(tmp.path(), &["list"]), 1);
        assert_eq!(complete(tmp.path(), &["show", "U"]), [""; 0]);
    }
}
