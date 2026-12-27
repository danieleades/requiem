//! The `req status` command: requirement counts and suspect-link totals.

use std::{
    collections::BTreeMap,
    io::{self, Write},
    mem::ManuallyDrop,
    path::PathBuf,
};

use clap::Parser;
use req_core::Directory;
use tracing::instrument;

use super::{
    exit::Outcome,
    terminal::{Colorize, is_narrow},
};

#[derive(Debug, Parser, Default)]
#[command(about = "Show requirement counts and suspect link totals")]
pub struct Command {
    /// Output format (table, json)
    #[arg(long, value_name = "FORMAT", default_value = "table")]
    output: OutputFormat,

    /// Suppress headers and format for scripting
    #[arg(long)]
    quiet: bool,
}

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum)]
enum OutputFormat {
    #[default]
    Table,
    Json,
}

/// The figures reported by `req status`.
struct Summary {
    kinds: BTreeMap<String, usize>,
    total: usize,
    suspect_count: usize,
    path_issues: usize,
}

impl Command {
    #[instrument(level = "debug", skip(self, out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        // Freeing a large store delays the exit.
        let directory = ManuallyDrop::new(Directory::new(root)?);

        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for hrid in directory.hrids() {
            *kinds.entry(hrid.kind().to_string()).or_insert(0) += 1;
        }

        if kinds.is_empty() && !self.quiet && matches!(self.output, OutputFormat::Table) {
            writeln!(
                out,
                "No requirements found yet. Create one with 'req create'."
            )?;
            return Ok(Outcome::Success);
        }

        let summary = Summary {
            total: kinds.values().sum(),
            kinds,
            suspect_count: directory.suspect_links().len(),
            // Files not at their canonical locations
            path_issues: directory.check_path_drift().len(),
        };

        match self.output {
            OutputFormat::Json => Self::output_json(&summary, out)?,
            OutputFormat::Table if self.quiet => Self::output_quiet(&summary, out)?,
            OutputFormat::Table => Self::output_table(&summary, out)?,
        }

        if summary.suspect_count > 0 || summary.path_issues > 0 {
            return Ok(Outcome::IssuesFound);
        }

        Ok(Outcome::Success)
    }

    fn output_json(summary: &Summary, out: &mut impl Write) -> anyhow::Result<()> {
        use serde_json::json;

        let kinds: Vec<_> = summary
            .kinds
            .iter()
            .map(|(kind, count)| json!({"kind": kind, "count": count}))
            .collect();

        let output = json!({
            "kinds": kinds,
            "total": {"count": summary.total},
            "suspect_links": summary.suspect_count,
            "path_issues": summary.path_issues
        });

        writeln!(out, "{}", serde_json::to_string_pretty(&output)?)?;
        Ok(())
    }

    fn output_quiet(summary: &Summary, out: &mut impl Write) -> io::Result<()> {
        writeln!(
            out,
            "total={} suspect={} paths={}",
            summary.total, summary.suspect_count, summary.path_issues
        )
    }

    /// Formats the counts, stacked if the terminal is narrow and as a table
    /// otherwise.
    fn count_lines(summary: &Summary, narrow: bool) -> Vec<String> {
        let header = (!narrow).then(|| format!("{:<10} Count", "Kind"));
        let rows = summary
            .kinds
            .iter()
            .map(|(kind, count)| (kind.as_str(), *count))
            .chain([("Total", summary.total)])
            .map(|(label, count)| {
                if narrow {
                    format!("{label}: {count}")
                } else {
                    format!("{label:<10} {count}")
                }
            });
        header.into_iter().chain(rows).collect()
    }

    fn output_table(summary: &Summary, out: &mut impl Write) -> io::Result<()> {
        writeln!(out, "Requirement counts")?;
        writeln!(out, "{}", "──────────────────".dim())?;
        for line in Self::count_lines(summary, is_narrow()) {
            writeln!(out, "{line}")?;
        }

        let &Summary {
            suspect_count,
            path_issues,
            ..
        } = summary;

        writeln!(out)?;
        writeln!(out, "Health checks:")?;

        // Suspect links summary with emoji
        if suspect_count == 0 {
            writeln!(out, "  Suspect links: {} ✅", "0".success())?;
        } else {
            writeln!(
                out,
                "  Suspect links: {} ⚠️",
                suspect_count.to_string().warning()
            )?;
        }

        // Path issues summary with emoji
        if path_issues == 0 {
            writeln!(out, "  Path issues:   {} ✅", "0".success())?;
        } else {
            writeln!(
                out,
                "  Path issues:   {} ⚠️",
                path_issues.to_string().warning()
            )?;
        }

        // Show help hints if there are any issues
        if suspect_count > 0 || path_issues > 0 {
            writeln!(out)?;
            if suspect_count > 0 {
                writeln!(
                    out,
                    "{}",
                    "Run 'req review' to investigate suspect links.".dim()
                )?;
            }
            if path_issues > 0 {
                writeln!(
                    out,
                    "{}",
                    "Run 'req validate --check paths' to see path details.".dim()
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Command, Summary};

    #[test]
    fn narrow_layout_is_stacked() {
        let summary = Summary {
            kinds: BTreeMap::from([("SYS".to_string(), 20), ("USR".to_string(), 12)]),
            total: 32,
            suspect_count: 0,
            path_issues: 0,
        };
        assert_eq!(
            Command::count_lines(&summary, true),
            ["SYS: 20", "USR: 12", "Total: 32"]
        );
    }
}
