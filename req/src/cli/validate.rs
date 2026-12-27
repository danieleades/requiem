//! The `req validate` command: repository health checks.
//!
//! The individual checks live in the `check` submodule, output formatting in
//! `report`, and automatic repair in `fix`; this module holds the CLI surface
//! and the result model.

use std::{
    io::{self, Write},
    path::PathBuf,
};

use clap::Parser;
use req_core::{Directory, storage::LenientLoad};
use tracing::instrument;

use super::exit::Outcome;

mod check;
mod fix;
mod report;

#[derive(Debug, Parser)]
#[command(about = "Validate repository health across multiple dimensions")]
#[allow(clippy::struct_excessive_bools)]
pub struct Validate {
    /// Types of checks to run (can be specified multiple times)
    #[arg(long, value_name = "TYPE")]
    check: Vec<CheckType>,

    /// Attempt automatic repair of fixable issues
    #[arg(long)]
    fix: bool,

    /// Show what would be fixed without making changes
    #[arg(long)]
    dry_run: bool,

    /// Output format
    #[arg(long, value_name = "FORMAT", default_value = "table")]
    output: OutputFormat,

    /// Suppress all output except errors and the confirmation prompt
    #[arg(long, short)]
    quiet: bool,

    /// Skip confirmation prompts when fixing
    #[arg(long, short)]
    yes: bool,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum, PartialEq, Eq)]
enum CheckType {
    /// Check file structure (YAML, required fields, HRIDs, duplicates)
    Structure,
    /// Check files are at canonical locations
    Paths,
    /// Check for broken references and circular dependencies
    Links,
    /// Check parent fingerprints match current content
    Suspect,
    /// Run all checks
    All,
}

const ALL_CHECKS: [CheckType; 4] = [
    CheckType::Structure,
    CheckType::Paths,
    CheckType::Links,
    CheckType::Suspect,
];

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum)]
enum OutputFormat {
    #[default]
    Table,
    Json,
    Summary,
}

#[derive(Debug, Default)]
struct ValidationResult {
    total_requirements: usize,
    structure: Vec<StructureIssue>,
    paths: Vec<PathIssue>,
    links: Vec<LinkIssue>,
    suspect: Vec<SuspectIssue>,
    /// Why nothing can be repaired automatically, if that is the case.
    fix_blocker: Option<String>,
}

impl ValidationResult {
    /// Count the total number of issues across all categories.
    const fn count_total_issues(&self) -> usize {
        self.structure.len() + self.paths.len() + self.links.len() + self.suspect.len()
    }

    /// Count only the fixable issues (paths + stale HRIDs).
    fn count_fixable_issues(&self) -> usize {
        if self.fix_blocker.is_some() {
            0
        } else {
            self.paths.len() + self.count_stale_hrids()
        }
    }

    /// Count unfixable issues (structure + broken refs + cycles + suspect).
    fn count_unfixable_issues(&self) -> usize {
        self.count_total_issues() - self.count_fixable_issues()
    }

    /// Count only stale HRID issues (subset of links).
    fn count_stale_hrids(&self) -> usize {
        self.links
            .iter()
            .filter(|link| matches!(link, LinkIssue::StaleHrid { .. }))
            .count()
    }
}

#[derive(Debug)]
struct StructureIssue {
    kind: StructureIssueKind,
    path: PathBuf,
    reason: String,
    guidance: String,
}

#[derive(Debug)]
enum StructureIssueKind {
    InvalidFile,
    DuplicateUuid {
        uuid: String,
        existing_path: PathBuf,
    },
    DuplicateHrid {
        hrid: String,
        existing_path: PathBuf,
    },
    DisallowedKind {
        hrid: String,
    },
}

#[derive(Debug)]
struct PathIssue {
    hrid: String,
    current_path: PathBuf,
    expected_path: PathBuf,
}

#[derive(Debug)]
enum LinkIssue {
    BrokenReference {
        child: String,
        parent: String,
        parent_uuid: String,
    },
    CircularDependency {
        cycle: Vec<String>,
    },
    StaleHrid {
        child: String,
    },
}

#[derive(Debug)]
struct SuspectIssue {
    child: String,
    parent: String,
    stored_fingerprint: String,
    /// `None` if the parent does not exist.
    current_fingerprint: Option<String>,
}

impl Validate {
    /// Load the requirements, listing invalid files as they are found if the
    /// output is a table.
    fn load(
        &self,
        root: PathBuf,
        checks: &[CheckType],
        out: &mut impl Write,
    ) -> anyhow::Result<LenientLoad> {
        if self.quiet || !matches!(self.output, OutputFormat::Table) {
            return Ok(Directory::load_lenient(root)?);
        }

        writeln!(out, "Validating repository...\n")?;
        let list_files = checks.contains(&CheckType::Structure);
        let mut any_listed = false;
        let mut written = Ok(());
        let loaded = Directory::load_lenient_with(root, |file| {
            if !list_files || written.is_err() {
                return;
            }
            written = (|| {
                if !any_listed {
                    writeln!(out, "[Invalid Files]\n")?;
                    any_listed = true;
                }
                report::write_structure_issue(&check::invalid_file(file), out)?;
                writeln!(out)
            })();
        })?;
        written?;
        Ok(loaded)
    }

    #[instrument(level = "debug", skip(self, out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<Outcome> {
        // Determine which checks to run
        let checks = if self.check.is_empty() || self.check.contains(&CheckType::All) {
            ALL_CHECKS.as_slice()
        } else {
            self.check.as_slice()
        };

        let LenientLoad {
            directory,
            problems,
        } = self.load(root, checks, out)?;

        // Run checks and construct result immutably
        let structure = check::structure(&directory, &problems);
        let paths = if checks.contains(&CheckType::Paths) {
            check::paths(&directory)
        } else {
            vec![]
        };
        // Structural problems matter to repairs and to the other checks even
        // when they are not themselves being checked.
        let fix_blocker = check::fix_blocker(&directory, &problems);
        let structure = if checks.contains(&CheckType::Structure) {
            structure
        } else {
            if !structure.is_empty() && !self.quiet {
                writeln!(
                    io::stderr(),
                    "Note: {} structural issues may hide others; run 'req validate --check \
                     structure'",
                    structure.len()
                )?;
            }
            vec![]
        };
        let result = ValidationResult {
            total_requirements: directory.hrids().count(),
            structure,
            links: if checks.contains(&CheckType::Links) {
                check::links(&directory, &problems)
            } else {
                vec![]
            },
            suspect: if checks.contains(&CheckType::Suspect) {
                check::suspect(&directory, &problems)
            } else {
                vec![]
            },
            paths,
            fix_blocker,
        };

        // Output results
        if !self.quiet {
            match self.output {
                OutputFormat::Table => Self::output_table(&result, checks, out)?,
                OutputFormat::Json => Self::output_json(&result, out)?,
                OutputFormat::Summary => Self::output_summary(&result, out)?,
            }
        }

        // Handle --fix flag
        if self.fix {
            if let Some(blocker) = &result.fix_blocker {
                writeln!(io::stderr(), "Nothing was fixed: {blocker}")?;
            } else if result.count_fixable_issues() > 0 {
                self.apply_fixes(&result, directory)?;
            }
        }

        // What counts as "remaining" depends on what was actually executed:
        // - If --fix was actually applied: only unfixable issues remain
        //   (fixable were repaired)
        // - If --fix --dry-run or no --fix: all issues remain
        let remaining_issues = if self.fix && !self.dry_run {
            result.count_unfixable_issues()
        } else {
            result.count_total_issues()
        };

        if remaining_issues > 0 {
            return Ok(Outcome::IssuesFound);
        }

        Ok(Outcome::Success)
    }
}
