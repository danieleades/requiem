//! Command-line interface: argument parsing, logging setup, and dispatch
//! to one submodule per subcommand.

use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
};

pub mod complete;
mod config;
mod create;
mod delete;
mod exit;
mod export;
mod graph;
mod init;
mod kind;
mod link;
mod list;
mod r#move;
mod rename;
mod review;
mod show;
mod status;
mod sync;
mod terminal;
mod unlink;
mod validate;

use clap::ArgAction;
pub use exit::exit_code;
use exit::{Outcome, Stop};
use list::List;
use req_core::{Hrid, domain::hrid::KindString};
use show::Show;
use validate::Validate;

/// Parse an HRID from a CLI argument, normalizing the KIND segment to
/// uppercase for user convenience: `auth-sys-001` → `auth-SYS-001`.
fn parse_hrid(s: &str) -> Result<Hrid, String> {
    Hrid::parse_lenient(s).map_err(|e| e.to_string())
}

/// Parse a kind from a CLI argument, converting it to uppercase.
fn parse_kind(s: &str) -> Result<KindString, String> {
    KindString::new(s.to_uppercase()).map_err(|e| e.to_string())
}

#[derive(Debug, clap::Parser)]
#[command(version, about)]
pub struct Cli {
    /// Verbosity (-v, -vv, -vvv)
    #[arg(short, long, action = ArgAction::Count, global=true)]
    verbose: u8,

    /// The path to the root of the requirements directory
    #[arg(short, long, default_value = ".", global = true)]
    root: PathBuf,

    #[command(subcommand)]
    command: Option<Command>,
}

impl Cli {
    pub fn run(self) -> anyhow::Result<Outcome> {
        Self::setup_logging(self.verbose);

        let command = self.command.unwrap_or_default();
        command.run(self.root, &mut io::stdout())
    }

    fn setup_logging(verbosity: u8) {
        use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

        let level = match verbosity {
            0 => tracing::Level::WARN,
            1 => tracing::Level::INFO,
            2 => tracing::Level::DEBUG,
            _ => tracing::Level::TRACE,
        };

        let filter = tracing_subscriber::EnvFilter::from_default_env().add_directive(level.into());

        // Keep stdout parseable, and usable while a command has it locked.
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_writer(io::stderr)
            //.pretty()
            .with_target(false)
            .with_thread_names(false)
            .with_line_number(false);

        tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer)
            .init();
    }
}

#[derive(Debug, clap::Parser)]
pub enum Command {
    /// Show repository status (default)
    Status(status::Command),

    /// Initialize a new requirements repository
    Init(init::Command),

    /// Create a new requirement
    #[command(visible_alias = "add")]
    Create(create::Command),

    /// Delete a requirement
    Delete(delete::Command),

    /// Create a link between two requirements
    ///
    /// Links are parent-child relationships.
    Link(link::Command),

    /// Remove a link between two requirements
    Unlink(unlink::Command),

    /// Synchronize parent HRIDs and file paths
    Sync(sync::Command),

    /// Review suspect links
    ///
    /// Suspect links are those where the parent requirement has changed
    /// since the link was created or last reviewed.
    // `suspect` is the command's deprecated former name, so it stays hidden.
    #[command(alias = "suspect")]
    Review(review::Command),

    /// Validate repository health
    Validate(Validate),

    /// Show detailed information about a requirement
    Show(Show),

    /// List requirements with filters and relationship views
    List(List),

    /// Show or modify configuration settings
    Config(config::Command),

    /// Manage requirement kinds
    Kind(kind::Command),

    /// Rename a requirement's HRID
    Rename(rename::Command),

    /// Move a requirement to a new file path
    Move(r#move::Command),

    /// Export documentation artifacts generated from the requirements graph
    #[command(subcommand)]
    Export(export::Command),

    Graph(graph::Command),

    /// Generate a shell completion script
    Complete(complete::Command),
}

impl Default for Command {
    fn default() -> Self {
        Self::Status(status::Command::default())
    }
}

impl Command {
    fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        match self {
            Self::Status(command) => return command.run(root, out),
            Self::Init(command) => command.run(&root, out)?,
            Self::Create(command) => command.run(root, out)?,
            Self::Delete(command) => command.run(root, out)?,
            Self::Link(command) => command.run(root, out)?,
            Self::Unlink(command) => command.run(root, out)?,
            Self::Sync(command) => return command.run(root, out),
            Self::Review(command) => return command.run(root, out),
            Self::Validate(command) => return command.run(root, out),
            Self::Show(command) => command.run(root, out)?,
            Self::List(command) => command.run(root, out)?,
            Self::Config(command) => command.run(&root, out)?,
            Self::Kind(command) => command.run(&root, out)?,
            Self::Rename(command) => command.run(root, out)?,
            Self::Move(command) => command.run(&root, out)?,
            Self::Export(command) => return command.run(root, out),
            Self::Graph(command) => command.run(root, out)?,
            Self::Complete(command) => command.run(out)?,
        }
        Ok(Outcome::Success)
    }
}

/// Ask a yes/no question on stderr; anything but "y" cancels the command.
fn confirm(question: &str) -> anyhow::Result<()> {
    write!(io::stderr(), "\n{question} (y/N) ")?;
    let stdin = std::io::stdin();
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    if !line.trim().eq_ignore_ascii_case("y") {
        anyhow::bail!(Stop::Cancelled);
    }
    Ok(())
}

fn prompt_to_proceed() -> anyhow::Result<()> {
    confirm("Proceed?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hrid_normalizes_kind_and_reports_errors_as_strings() {
        let result = parse_hrid("auth-sys-001").unwrap();
        assert_eq!(result.display(3).to_string(), "auth-SYS-001");

        assert!(parse_hrid("invalid").is_err());
    }
}
