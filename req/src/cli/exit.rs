//! How commands end, and the exit code for each way.

use std::{
    io::{self, Write},
    process::ExitCode,
};

/// The result of a command that did its job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Success,
    /// The repository has issues, or something is out of date.
    IssuesFound,
}

/// Reasons to stop that have their own exit code, unlike other errors.
#[derive(Debug, thiserror::Error)]
pub enum Stop {
    #[error("Cancelled")]
    Cancelled,
    #[error("{0}")]
    Usage(String),
}

impl From<Outcome> for ExitCode {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Success => Self::SUCCESS,
            Outcome::IssuesFound => Self::from(2),
        }
    }
}

/// Print an error, and choose the exit code for it.
pub fn report(error: &anyhow::Error) -> ExitCode {
    if is_broken_pipe(error) {
        // The status that shells report for programs stopped by a closed pipe.
        return ExitCode::from(141);
    }
    let (message, code) = match error.downcast_ref::<Stop>() {
        Some(stop @ Stop::Cancelled) => (stop.to_string(), 130),
        // `EX_USAGE` from `sysexits.h`
        Some(stop @ Stop::Usage(_)) => (stop.to_string(), 64),
        None => (format!("Error: {error:?}"), 1),
    };
    // The exit code matters more than a failure to print the message.
    let _ = writeln!(io::stderr(), "{message}");
    ExitCode::from(code)
}

/// Whether the reader of a pipe closed it, as in `req list | head`.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|error| error.kind() == io::ErrorKind::BrokenPipe)
}
