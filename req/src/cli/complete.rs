//! The `req complete` command: generate shell completion scripts.

use std::io::{self, Write};

use clap_complete::Shell;

#[cfg(feature = "unstable-hrid-completion")]
pub mod hrids;

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// Shell to generate the script for
    shell: Shell,
}

impl Command {
    pub fn run(self, out: &mut impl Write) -> io::Result<()> {
        let mut script = Vec::new();

        #[cfg(feature = "unstable-hrid-completion")]
        hrids::write_script(self.shell, &mut script)?;

        // `generate` panics if it can't write, so don't give it stdout.
        #[cfg(not(feature = "unstable-hrid-completion"))]
        clap_complete::generate(
            self.shell,
            &mut <super::Cli as clap::CommandFactory>::command(),
            "req",
            &mut script,
        );

        out.write_all(&script)
    }
}
