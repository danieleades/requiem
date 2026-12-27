//! Plain-text Requirements Management
//!
//! Requirements are markdown documents stored in a directory.

// These panic if a pipe is closed.
#![deny(clippy::print_stdout, clippy::print_stderr)]

use std::{io, process::ExitCode};

use clap::Parser;

mod cli;

/// The status that shells report for programs stopped by a closed pipe.
const EXIT_BROKEN_PIPE: u8 = 141;

fn main() -> anyhow::Result<ExitCode> {
    #[cfg(feature = "unstable-hrid-completion")]
    cli::complete::hrids::run_if_requested();

    match cli::Cli::parse().run() {
        Err(error) if is_broken_pipe(&error) => Ok(ExitCode::from(EXIT_BROKEN_PIPE)),
        result => result.map(|()| ExitCode::SUCCESS),
    }
}

/// Whether the reader of a pipe closed it, as in `req list | head`.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|error| error.kind() == io::ErrorKind::BrokenPipe)
}
