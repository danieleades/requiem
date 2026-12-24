//! `req complete`.

use std::path::Path;

use super::{assert_code, req, req_ok};

#[test]
fn scripts_cover_commands_and_options() {
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let script = req_ok(Path::new("."), &["complete", shell]);
        for word in ["validate", "unlink", "cascade"] {
            assert!(script.contains(word), "{shell}: {word}");
        }
    }
}

#[test]
fn unknown_shell_is_a_usage_error() {
    assert_code(&req(Path::new("."), &["complete", "tcsh"]), 2);
}
