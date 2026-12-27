//! The `req kind list` subcommand: list configured kinds.

use std::io::Write;

use crate::cli::terminal::Colorize;

pub fn run(config_path: &std::path::Path, out: &mut impl Write) -> anyhow::Result<()> {
    let config = if config_path.exists() {
        req_core::Config::load(config_path).map_err(|e| anyhow::anyhow!("{e}"))?
    } else {
        req_core::Config::default()
    };

    let allowed_kinds = config.allowed_kinds();
    let metadata = config.kind_metadata();
    let kinds: Vec<String> = if allowed_kinds.is_empty() {
        let mut keys: Vec<String> = metadata.keys().cloned().collect();
        keys.sort_unstable();
        keys
    } else {
        allowed_kinds.to_vec()
    };

    if kinds.is_empty() {
        writeln!(out, "{}", "No kinds configured (all kinds allowed)".dim())?;
    } else {
        writeln!(out, "Registered requirement kinds:")?;
        for kind in kinds {
            writeln!(out, "  • {kind}")?;

            if let Some(meta) = metadata.get(&kind)
                && let Some(description) = &meta.description
            {
                writeln!(out, "     {description}")?;
            }
        }
    }

    Ok(())
}
