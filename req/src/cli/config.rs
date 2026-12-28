//! The `req config` command: show or modify repository configuration.

use std::{
    io::{self, Write},
    path::Path,
};

use req_core::{
    Config,
    storage::{load_config, save_config},
};
use tracing::instrument;

use crate::cli::terminal::Colorize;

#[derive(Debug, clap::Parser)]
/// Show or modify repository configuration
///
/// Configuration is stored in .req/config.toml and controls repository
/// behavior.
///
/// Available configuration keys:
///   `subfolders_are_namespaces`  Path mode (true) vs filename mode (false)
///   digits                      Number of digits for HRID padding (default: 3)
///   cache                       Load faster when large (default: false)
///
/// Note: Use 'req kind' commands to manage `allowed_kinds` configuration.
pub struct Command {
    #[command(subcommand)]
    command: ConfigCommand,
}

#[derive(Debug, clap::Parser)]
enum ConfigCommand {
    /// Show all configuration values
    Show,

    /// Get a specific configuration value
    Get {
        /// Configuration key to retrieve
        ///
        /// Available keys: `subfolders_are_namespaces`, digits, cache,
        /// `allowed_kinds`
        key: String,
    },

    /// Set a configuration value
    ///
    /// Examples:
    ///   req config set `subfolders_are_namespaces` true
    ///   req config set digits 4
    Set {
        /// Configuration key to set
        ///
        /// Settable keys: `subfolders_are_namespaces`, digits, cache
        key: String,

        /// Value to set
        value: String,
    },
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: &Path, out: &mut impl Write) -> anyhow::Result<()> {
        let mut config = load_config(root)?;

        match self.command {
            ConfigCommand::Show => show(&config, out)?,
            ConfigCommand::Get { key } => get(&config, &key, out)?,
            ConfigCommand::Set { key, value } => {
                let message = set(&mut config, &key, &value)?;
                save_config(root, &config)?;
                writeln!(out, "{}", message.success())?;
                if key != "cache" {
                    writeln!(
                        out,
                        "Run 'req sync --what paths' to move any files that are now misplaced."
                    )?;
                }
            }
        }
        Ok(())
    }
}

fn show(config: &Config, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "Configuration:")?;
    writeln!(
        out,
        "  subfolders_are_namespaces: {} ({})",
        config.subfolders_are_namespaces(),
        if config.subfolders_are_namespaces() {
            "path mode".dim()
        } else {
            "filename mode".dim()
        }
    )?;
    writeln!(out, "  digits: {}", config.digits())?;
    writeln!(out, "  cache: {}", config.cache())?;
    if config.allowed_kinds().is_empty() {
        writeln!(out, "  allowed_kinds: {} (all kinds allowed)", "[]".dim())?;
    } else {
        writeln!(out, "  allowed_kinds: {:?}", config.allowed_kinds())?;
    }
    Ok(())
}

fn get(config: &Config, key: &str, out: &mut impl Write) -> anyhow::Result<()> {
    match key {
        "subfolders_are_namespaces" => writeln!(out, "{}", config.subfolders_are_namespaces())?,
        "digits" => writeln!(out, "{}", config.digits())?,
        "cache" => writeln!(out, "{}", config.cache())?,
        "allowed_kinds" if config.allowed_kinds().is_empty() => writeln!(out, "[]")?,
        "allowed_kinds" => {
            for kind in config.allowed_kinds() {
                writeln!(out, "{kind}")?;
            }
        }
        _ => anyhow::bail!(
            "Unknown configuration key: '{key}'\nAvailable keys: subfolders_are_namespaces, \
             digits, cache, allowed_kinds"
        ),
    }
    Ok(())
}

/// Change a setting and return a message that describes the change.
fn set(config: &mut Config, key: &str, value: &str) -> anyhow::Result<String> {
    match key {
        "subfolders_are_namespaces" => {
            let value = parse_bool(value)?;
            config.set_subfolders_are_namespaces(value);
            Ok(if value {
                "Directory mode: path-based (namespaces are folders, as in system/USR/003.md)"
            } else {
                "Directory mode: filename-based (the full HRID is in the filename, as in \
                 system-USR-003.md)"
            }
            .to_string())
        }
        "digits" => {
            let digits = value
                .parse()
                .map_err(|_| anyhow::anyhow!("Value must be a whole number"))?;
            config.set_digits(digits)?;
            Ok(format!("Digits: {digits}"))
        }
        "cache" => {
            let value = parse_bool(value)?;
            config.set_cache(value);
            Ok(if value {
                "Cache: on (stored in .req/cache)"
            } else {
                "Cache: off (you can delete .req/cache)"
            }
            .to_string())
        }
        "allowed_kinds" => anyhow::bail!("Use 'req kind' to change the allowed kinds"),
        _ => anyhow::bail!(
            "Unknown configuration key: '{key}'\nSupported keys: subfolders_are_namespaces, \
             digits, cache"
        ),
    }
}

fn parse_bool(value: &str) -> anyhow::Result<bool> {
    value
        .parse()
        .map_err(|_| anyhow::anyhow!("Value must be 'true' or 'false'"))
}
