//! The `req complete` command: generate shell completion scripts.

use std::io::{self, Write};

use clap::CommandFactory;
use clap_complete::Shell;

use super::Cli;

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// Shell to generate the script for
    shell: Shell,
}

impl Command {
    pub fn run(self) -> io::Result<()> {
        // `generate` panics if it can't write, so don't give it stdout.
        let mut script = Vec::new();
        clap_complete::generate(self.shell, &mut Cli::command(), "req", &mut script);
        io::stdout().write_all(&script)
    }
}
