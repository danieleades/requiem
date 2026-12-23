//! The `req status` command: requirement counts and suspect-link totals.

use std::{collections::BTreeMap, path::PathBuf, process};

use clap::Parser;
use requiem_core::Directory;
use tracing::instrument;

use super::terminal::{is_narrow, Colorize};

mod baseline;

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
    kinds: Vec<KindSummary>,
    total: usize,
    /// Change in the total since the latest commit, if there is a baseline.
    total_delta: Option<i64>,
    suspect_count: usize,
    path_issues: usize,
}

struct KindSummary {
    kind: String,
    count: usize,
    /// Change since the latest commit, if there is a baseline.
    delta: Option<i64>,
}

impl Summary {
    fn new(
        mut counts: BTreeMap<String, usize>,
        baseline: Option<&BTreeMap<String, usize>>,
        suspect_count: usize,
        path_issues: usize,
    ) -> Self {
        // Report kinds that have lost all their requirements since the
        // baseline.
        for kind in baseline.into_iter().flat_map(BTreeMap::keys) {
            counts.entry(kind.clone()).or_insert(0);
        }

        let total = counts.values().sum();
        let total_delta = baseline.map(|baseline| delta(total, baseline.values().sum()));
        let kinds = counts
            .into_iter()
            .map(|(kind, count)| KindSummary {
                delta: baseline
                    .map(|baseline| delta(count, baseline.get(&kind).copied().unwrap_or(0))),
                kind,
                count,
            })
            .collect();

        Self {
            kinds,
            total,
            total_delta,
            suspect_count,
            path_issues,
        }
    }
}

/// The signed change from `before` to `now`.
fn delta(now: usize, before: usize) -> i64 {
    let magnitude = i64::try_from(now.abs_diff(before)).unwrap_or(i64::MAX);
    if now < before {
        -magnitude
    } else {
        magnitude
    }
}

/// Formats a delta for display, with `–` standing for an unknown one.
fn format_delta(delta: Option<i64>) -> String {
    match delta {
        None => "–".dim(),
        Some(0) => "0".dim(),
        Some(delta) if delta > 0 => format!("+{delta}").success(),
        Some(delta) => delta.to_string().warning(),
    }
}

impl Command {
    #[instrument(level = "debug", skip(self))]
    pub fn run(self, root: PathBuf) -> anyhow::Result<()> {
        let directory = Directory::new(root)?;

        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for requirement in directory.requirements() {
            *counts
                .entry(requirement.hrid.kind().to_string())
                .or_insert(0) += 1;
        }

        // Quiet table output has no deltas, so doesn't need git.
        let needs_baseline = !self.quiet || matches!(self.output, OutputFormat::Json);
        let baseline = needs_baseline
            .then(|| baseline::counts_at_head(directory.root()))
            .flatten();

        let summary = Summary::new(
            counts,
            baseline.as_ref(),
            directory.suspect_links().len(),
            // Files not at their canonical locations
            directory.check_path_drift().len(),
        );

        // Check if we have an empty repository, and always had
        if summary.kinds.is_empty() {
            println!("No requirements found yet. Create one with 'req create'.");
            return Ok(());
        }

        match self.output {
            OutputFormat::Json => Self::output_json(&summary)?,
            OutputFormat::Table if self.quiet => Self::output_quiet(&summary),
            OutputFormat::Table => Self::output_table(&summary),
        }

        // Exit with code 2 if suspect links or path issues exist (for CI)
        if summary.suspect_count > 0 || summary.path_issues > 0 {
            process::exit(2);
        }

        Ok(())
    }

    fn output_json(summary: &Summary) -> anyhow::Result<()> {
        use serde_json::json;

        let kinds: Vec<_> = summary
            .kinds
            .iter()
            .map(|row| {
                json!({
                    "kind": row.kind,
                    "count": row.count,
                    "delta": row.delta
                })
            })
            .collect();

        let output = json!({
            "kinds": kinds,
            "total": {
                "count": summary.total,
                "delta": summary.total_delta
            },
            "suspect_links": summary.suspect_count,
            "path_issues": summary.path_issues
        });

        println!("{}", serde_json::to_string_pretty(&output)?);
        Ok(())
    }

    fn output_quiet(summary: &Summary) {
        println!(
            "total={} suspect={} paths={}",
            summary.total, summary.suspect_count, summary.path_issues
        );
    }

    /// Formats the counts, stacked if the terminal is narrow and as a table
    /// otherwise.
    fn count_lines(summary: &Summary, narrow: bool) -> Vec<String> {
        let header = (!narrow).then(|| format!("{:<10} {:<6} Δ", "Kind", "Count"));
        let rows = summary
            .kinds
            .iter()
            .map(|row| (row.kind.as_str(), row.count, row.delta))
            .chain([("Total", summary.total, summary.total_delta)])
            .map(|(label, count, delta)| {
                let delta = format_delta(delta);
                if narrow {
                    format!("{label}: {count} (Δ {delta})")
                } else {
                    format!("{label:<10} {count:<6} {delta}")
                }
            });
        header.into_iter().chain(rows).collect()
    }

    fn output_table(summary: &Summary) {
        println!("Requirement counts");
        println!("{}", "──────────────────".dim());
        for line in Self::count_lines(summary, is_narrow()) {
            println!("{line}");
        }

        let &Summary {
            suspect_count,
            path_issues,
            ..
        } = summary;

        println!();
        println!("Health checks:");

        // Suspect links summary with emoji
        if suspect_count == 0 {
            println!("  Suspect links: {} ✅", "0".success());
        } else {
            println!(
                "  Suspect links: {} ⚠️",
                suspect_count.to_string().warning()
            );
        }

        // Path issues summary with emoji
        if path_issues == 0 {
            println!("  Path issues:   {} ✅", "0".success());
        } else {
            println!("  Path issues:   {} ⚠️", path_issues.to_string().warning());
        }

        // Show help hints if there are any issues
        if suspect_count > 0 || path_issues > 0 {
            println!();
            if suspect_count > 0 {
                println!("{}", "Run 'req review' to investigate suspect links.".dim());
            }
            if path_issues > 0 {
                println!("{}", "Run 'req diagnose paths' to see path details.".dim());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, fs};

    use requiem_core::Directory;
    use tempfile::tempdir;

    use super::{format_delta, Command, Summary};

    #[test]
    fn narrow_layout_shows_deltas() {
        let counts = BTreeMap::from([("SYS".to_string(), 20), ("USR".to_string(), 12)]);
        let baseline = BTreeMap::from([
            ("SYS".to_string(), 20),
            ("TST".to_string(), 3),
            ("USR".to_string(), 11),
        ]);

        let summary = Summary::new(counts.clone(), Some(&baseline), 0, 0);
        assert_eq!(
            Command::count_lines(&summary, true),
            [
                format!("SYS: 20 (Δ {})", format_delta(Some(0))),
                format!("TST: 0 (Δ {})", format_delta(Some(-3))),
                format!("USR: 12 (Δ {})", format_delta(Some(1))),
                format!("Total: 32 (Δ {})", format_delta(Some(-2))),
            ]
        );

        let summary = Summary::new(counts, None, 0, 0);
        assert_eq!(
            Command::count_lines(&summary, true).last().unwrap(),
            &format!("Total: 32 (Δ {})", format_delta(None))
        );
    }

    #[test]
    fn status_run_reports_counts_without_exit() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        let mut directory = Directory::new(root.clone()).expect("failed to load directory");
        let parent = directory
            .add_requirement("SYS", "# Parent".to_string())
            .unwrap();
        let child = directory
            .add_requirement("USR", "# Child".to_string())
            .unwrap();
        directory
            .flush()
            .expect("failed to flush initial requirements");

        // Create a parent-child relationship to ensure we exercise counting
        // logic.
        let mut directory = Directory::new(root.clone()).unwrap();
        directory
            .link_requirement(child.hrid(), parent.hrid())
            .unwrap();
        directory.flush().unwrap();

        Command::default()
            .run(root)
            .expect("status should succeed when no suspect links exist");
    }

    #[test]
    fn status_detects_path_issues_in_path_based_mode() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        // Create .req/config.toml with path-based mode and allow_unrecognised
        let config_dir = root.join(".req");
        fs::create_dir(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.toml"),
            "_version = \"1\"\nsubfolders_are_namespaces = true\ndigits = 3\nallow_unrecognised = \
             true\n",
        )
        .unwrap();

        // Create a requirement using the API (will be at canonical location)
        let mut directory = Directory::new(root.clone()).unwrap();
        let req = directory
            .add_requirement("REQ", "# Test Requirement\n\nBody content".to_string())
            .unwrap();
        directory.flush().unwrap();

        // Now move the file to a non-canonical location
        let canonical_path = directory.canonical_path_for(req.hrid());
        let non_canonical_path = root.join("moved").join("REQ-001.md");
        fs::create_dir_all(non_canonical_path.parent().unwrap()).unwrap();
        fs::rename(&canonical_path, &non_canonical_path).unwrap();

        // Reload directory - it should load from the non-canonical location
        let directory = Directory::new(root).unwrap();

        // Run status check
        let mut path_issues = 0;
        for req in directory.requirements() {
            if let Some(actual_path) = directory.path_for(req.hrid) {
                let canonical_path = directory.canonical_path_for(req.hrid);
                if actual_path != canonical_path {
                    path_issues += 1;
                }
            }
        }

        assert_eq!(
            path_issues, 1,
            "Should detect one path issue for non-canonical location"
        );
    }

    #[test]
    fn status_no_path_issues_when_files_at_canonical_locations() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        // Create .req/config.toml with path-based mode
        let config_dir = root.join(".req");
        fs::create_dir(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.toml"),
            "_version = \"1\"\nsubfolders_are_namespaces = true\ndigits = 3\n",
        )
        .unwrap();

        // Create a requirement using the API (will be at canonical location)
        let mut directory = Directory::new(root.clone()).unwrap();
        directory
            .add_requirement("REQ", "# Test Requirement\n\nBody content".to_string())
            .unwrap();
        directory.flush().unwrap();

        // Reload directory
        let directory = Directory::new(root).unwrap();

        // Run status check
        let mut path_issues = 0;
        for req in directory.requirements() {
            if let Some(actual_path) = directory.path_for(req.hrid) {
                let canonical_path = directory.canonical_path_for(req.hrid);
                if actual_path != canonical_path {
                    path_issues += 1;
                }
            }
        }

        assert_eq!(
            path_issues, 0,
            "Should detect no path issues when file is at canonical location"
        );
    }

    #[test]
    fn status_detects_path_issues_filename_based_mode() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();

        // Create .req/config.toml with filename-based mode (default)
        let config_dir = root.join(".req");
        fs::create_dir(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.toml"),
            "_version = \"1\"\nsubfolders_are_namespaces = false\ndigits = 3\nallow_unrecognised \
             = true\n",
        )
        .unwrap();

        // Create requirement in a subdirectory (non-canonical for filename
        // mode)
        let subdir = root.join("subdir");
        fs::create_dir(&subdir).unwrap();
        fs::write(
            subdir.join("REQ-001.md"),
            r#"---
_version: '1'
uuid: "550e8400-e29b-41d4-a716-446655440000"
created: 2024-01-01T00:00:00Z
---
# REQ-001 Test Requirement

This is a test.
"#,
        )
        .unwrap();

        let directory = Directory::new(root.to_path_buf()).unwrap();

        // Check for path issues
        let mut path_issues = 0;
        for req in directory.requirements() {
            if let Some(actual_path) = directory.path_for(req.hrid) {
                let canonical_path = directory.canonical_path_for(req.hrid);
                if actual_path != canonical_path {
                    path_issues += 1;
                }
            }
        }

        assert!(
            path_issues > 0,
            "Should detect path issues in filename mode"
        );
    }
}
