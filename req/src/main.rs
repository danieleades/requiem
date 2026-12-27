//! Plain-text Requirements Management
//!
//! Requirements are markdown documents stored in a directory.

// Printing with macros panics if a pipe is closed. The disallowed methods are
// in `clippy.toml`.
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::disallowed_methods)]

use std::process::ExitCode;

use clap::Parser;

mod cli;

fn main() -> ExitCode {
    #[cfg(feature = "unstable-hrid-completion")]
    cli::complete::hrids::run_if_requested();

    match cli::Cli::parse().run() {
        Ok(outcome) => outcome.into(),
        Err(error) => cli::report(&error),
    }
}
