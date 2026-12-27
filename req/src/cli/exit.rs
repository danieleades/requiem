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

/// Choose the exit code, reporting the reason if the command was stopped.
///
/// Other errors are returned, for `main` to report.
pub fn exit_code(result: anyhow::Result<Outcome>) -> anyhow::Result<ExitCode> {
    let code = match result {
        Ok(Outcome::Success) => 0,
        Ok(Outcome::IssuesFound) => 2,
        // The status that shells report for programs stopped by a closed pipe.
        Err(error) if is_broken_pipe(&error) => 141,
        Err(error) => {
            let stop = error.downcast::<Stop>()?;
            // The exit code matters more than a failure to print the reason.
            let _ = writeln!(io::stderr(), "{stop}");
            match stop {
                Stop::Cancelled => 130,
                // `EX_USAGE` from `sysexits.h`
                Stop::Usage(_) => 64,
            }
        }
    };
    Ok(ExitCode::from(code))
}

/// Whether the reader of a pipe closed it, as in `req list | head`.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|error| error.kind() == io::ErrorKind::BrokenPipe)
}
