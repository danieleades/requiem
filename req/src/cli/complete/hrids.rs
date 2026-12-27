//! Completion of HRIDs, which are read from the repository.
//!
//! The script makes the shell run `req` with the `COMPLETE` variable set, which
//! [`run_if_requested`] handles.

use std::{
    env,
    ffi::{OsStr, OsString},
    io,
    path::PathBuf,
};

use clap::{CommandFactory, builder::ValueParser};
use clap_complete::{ArgValueCompleter, CompleteEnv, CompletionCandidate, Shell, env::Shells};
use req_core::Directory;

use crate::cli::{Cli, parse_hrid};

const VARIABLE: &str = "COMPLETE";

pub fn write_script(shell: Shell, script: &mut Vec<u8>) -> io::Result<()> {
    let shells = Shells::builtins();
    let shell = shells
        .completer(&shell.to_string())
        .ok_or(io::ErrorKind::Unsupported)?;
    shell.write_registration(VARIABLE, "req", "req", "req", script)
}

/// If a shell is asking for completions, print them and exit.
pub fn run_if_requested() {
    CompleteEnv::with_factory(|| with_completer(Cli::command()))
        .var(VARIABLE)
        .complete();
}

/// Attach the completer to all arguments that take an existing HRID.
fn with_completer(command: clap::Command) -> clap::Command {
    let hrid = ValueParser::new(parse_hrid).type_id();
    command
        .mut_args(|arg| {
            if arg.get_value_parser().type_id() == hrid && arg.get_id() != "new_hrid" {
                arg.add(ArgValueCompleter::new(candidates))
            } else {
                arg
            }
        })
        .mut_subcommands(with_completer)
}

fn candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let current = current.to_string_lossy().to_uppercase();
    // There is nowhere to report errors while completing.
    let Ok(directory) = Directory::new(root(env::args_os())) else {
        return Vec::new();
    };
    let digits = directory.config().digits();
    let mut candidates: Vec<_> = directory
        .requirements()
        .map(|requirement| {
            (
                requirement.hrid.display(digits).to_string(),
                &requirement.content.title,
            )
        })
        .filter(|(hrid, _)| hrid.to_uppercase().starts_with(&current))
        .map(|(hrid, title)| CompletionCandidate::new(hrid).help(Some(title.clone().into())))
        .collect();
    candidates.sort();
    candidates
}

/// The `--root` in the command line being completed, which follows `--`.
///
/// Clap can't parse this because the line is usually incomplete.
fn root(args: impl Iterator<Item = OsString>) -> PathBuf {
    let mut root = PathBuf::from(".");
    let mut words = args.skip_while(|arg| arg != "--").skip(1);
    while let Some(word) = words.next() {
        let word = word.to_string_lossy();
        let value = if let Some(long) = word.strip_prefix("--root") {
            long
        } else if let Some(short) = word
            .strip_prefix('-')
            .and_then(|flags| flags.trim_start_matches('v').strip_prefix('r'))
        {
            short
        } else {
            continue;
        };
        let value = value.strip_prefix('=').unwrap_or(value);
        if !value.is_empty() {
            root = value.into();
        } else if let Some(next) = words.next() {
            root = next.into();
        }
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_is_found_in_incomplete_commands() {
        for (line, expected) in [
            ("req -- req show US", "."),
            ("req -- req -r docs show US", "docs"),
            ("req -- req show --root docs US", "docs"),
            ("req -- req show US --root=docs", "docs"),
            ("req -- req show US -rdocs", "docs"),
            ("req -- req -vr docs review --parent ", "docs"),
            ("req -- req -r docs link USR-001 ", "docs"),
            ("req -- req -r docs create USR --parent USR-001,", "docs"),
        ] {
            let args = line.split(' ').map(OsString::from);
            assert_eq!(root(args), PathBuf::from(expected), "{line}");
        }
    }
}
