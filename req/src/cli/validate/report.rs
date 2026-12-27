//! Output formatting for validation results.

use std::io::{self, Write};

use serde_json::json;

use super::{
    ALL_CHECKS, CheckType, LinkIssue, StructureIssue, StructureIssueKind, Validate,
    ValidationResult,
};
use crate::cli::terminal::Colorize;

impl Validate {
    pub(super) fn output_table(
        result: &ValidationResult,
        checks: &[CheckType],
        out: &mut impl Write,
    ) -> io::Result<()> {
        if checks.contains(&CheckType::Structure) {
            if result.structure.is_empty() {
                writeln!(
                    out,
                    "✓ Structure:  {} requirements, all valid",
                    result.total_requirements
                )?;
            } else {
                let line = format!("✗ Structure:  {} issues found", result.structure.len());
                writeln!(out, "{}", line.warning())?;
            }
        }

        if checks.contains(&CheckType::Paths) {
            if result.paths.is_empty() {
                writeln!(out, "✓ Paths:      All files at canonical locations")?;
            } else {
                let line = format!(
                    "✗ Paths:      {} files not at canonical locations",
                    result.paths.len()
                );
                writeln!(out, "{}", line.warning())?;
            }
        }

        if checks.contains(&CheckType::Links) {
            if result.links.is_empty() {
                writeln!(
                    out,
                    "✓ Links:      No broken references, cycles, or stale HRIDs"
                )?;
            } else {
                let line = format!(
                    "✗ Links:      {} ({})",
                    result.links.len(),
                    describe_link_counts(&result.links)
                );
                writeln!(out, "{}", line.warning())?;
            }
        }

        if checks.contains(&CheckType::Suspect) {
            if result.suspect.is_empty() {
                writeln!(out, "✓ Suspect:    No suspect links")?;
            } else {
                let line = format!("✗ Suspect:    {} suspect links found", result.suspect.len());
                writeln!(out, "{}", line.warning())?;
            }
        }

        write_details(result, out)?;

        // Summary
        let total_issues = result.count_total_issues();
        if total_issues > 0 {
            writeln!(
                out,
                "\n{}",
                format!("Summary: {total_issues} issues found").warning()
            )?;
            if result.count_fixable_issues() > 0 {
                writeln!(
                    out,
                    "\n{}",
                    "Run 'req validate --fix' to automatically repair fixable issues".dim()
                )?;
            }
        } else if ALL_CHECKS.iter().all(|check| checks.contains(check)) {
            writeln!(out, "\n{}", "Repository is healthy (0 issues)".success())?;
        } else {
            writeln!(out, "\n{}", "No issues found".success())?;
        }
        Ok(())
    }

    pub(super) fn output_json(
        result: &ValidationResult,
        out: &mut impl Write,
    ) -> anyhow::Result<()> {
        let structure_issues: Vec<_> = result.structure.iter().map(structure_json).collect();
        let unblocked = result.fix_blocker.is_none();

        let path_issues: Vec<_> = result
            .paths
            .iter()
            .map(|issue| {
                json!({
                    "type": "path",
                    "hrid": issue.hrid,
                    "current_path": issue.current_path,
                    "expected_path": issue.expected_path,
                    "fixable": unblocked
                })
            })
            .collect();

        let link_issues: Vec<_> = result
            .links
            .iter()
            .map(|issue| match issue {
                LinkIssue::CircularDependency { cycle } => json!({
                    "type": "circular_dependency",
                    "cycle": cycle,
                    "fixable": false
                }),
                LinkIssue::BrokenReference {
                    child,
                    parent,
                    parent_uuid,
                } => json!({
                    "type": "broken_reference",
                    "child": child,
                    "parent": parent,
                    "parent_uuid": parent_uuid,
                    "fixable": false
                }),
                LinkIssue::StaleHrid { child } => json!({
                    "type": "stale_hrid",
                    "child": child,
                    "fixable": unblocked
                }),
            })
            .collect();

        let suspect_issues: Vec<_> = result
            .suspect
            .iter()
            .map(|issue| {
                json!({
                    "type": "suspect",
                    "child": issue.child,
                    "parent": issue.parent,
                    "stored_fingerprint": issue.stored_fingerprint,
                    "current_fingerprint": issue.current_fingerprint,
                    "fixable": false
                })
            })
            .collect();

        let total_issues = result.count_total_issues();
        let fixable_issues = result.count_fixable_issues();

        let output = json!({
            "status": if total_issues == 0 { "healthy" } else { "issues_found" },
            "total_requirements": result.total_requirements,
            "issues": {
                "structure": structure_issues,
                "paths": path_issues,
                "links": link_issues,
                "suspect": suspect_issues
            },
            "summary": {
                "total_issues": total_issues,
                "fixable_issues": fixable_issues,
                "manual_issues": total_issues - fixable_issues
            }
        });

        writeln!(out, "{}", serde_json::to_string_pretty(&output)?)?;
        Ok(())
    }

    pub(super) fn output_summary(
        result: &ValidationResult,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let total = result.count_total_issues();
        writeln!(out, "issues={total}")
    }
}

fn structure_json(issue: &StructureIssue) -> serde_json::Value {
    let mut value = json!({
        "path": issue.path,
        "reason": issue.reason,
        "guidance": issue.guidance,
        "fixable": false
    });
    match &issue.kind {
        StructureIssueKind::InvalidFile => value["type"] = json!("invalid_file"),
        StructureIssueKind::DuplicateUuid {
            uuid,
            existing_path,
        } => {
            value["type"] = json!("duplicate_uuid");
            value["uuid"] = json!(uuid);
            value["existing_path"] = json!(existing_path);
        }
        StructureIssueKind::DuplicateHrid {
            hrid,
            existing_path,
        } => {
            value["type"] = json!("duplicate_hrid");
            value["hrid"] = json!(hrid);
            value["existing_path"] = json!(existing_path);
        }
        StructureIssueKind::DisallowedKind { hrid } => {
            value["type"] = json!("disallowed_kind");
            value["hrid"] = json!(hrid);
        }
    }
    value
}

pub(super) fn write_structure_issue(
    issue: &StructureIssue,
    out: &mut impl Write,
) -> io::Result<()> {
    writeln!(out, "{}", issue.path.display())?;
    writeln!(out, "  ✗ {}", issue.reason)?;
    writeln!(out, "  → {}", issue.guidance)
}

/// List the issues found after loading, grouped by check, with how to resolve
/// them.
fn write_details(result: &ValidationResult, out: &mut impl Write) -> io::Result<()> {
    // Invalid files were listed while loading.
    let mut structure = result
        .structure
        .iter()
        .filter(|issue| !matches!(issue.kind, StructureIssueKind::InvalidFile))
        .peekable();
    if structure.peek().is_some() {
        writeln!(out, "\n[Structure Issues]")?;
        for issue in structure {
            writeln!(out)?;
            write_structure_issue(issue, out)?;
        }
    }

    if !result.paths.is_empty() {
        writeln!(out, "\n[Path Issues]\n")?;
        for issue in &result.paths {
            writeln!(out, "{}", issue.current_path.display())?;
            writeln!(out, "  Expected: {}", issue.expected_path.display())?;
        }
    }

    if !result.links.is_empty() {
        writeln!(out, "\n[Link Issues]\n")?;
        for issue in &result.links {
            match issue {
                LinkIssue::CircularDependency { cycle } => {
                    writeln!(out, "Circular dependency: {}", cycle.join(" → "))?;
                    writeln!(
                        out,
                        "  → Remove one of these links: req unlink <CHILD> <PARENT>"
                    )?;
                }
                LinkIssue::BrokenReference {
                    child,
                    parent,
                    parent_uuid,
                } => {
                    writeln!(
                        out,
                        "Broken reference: {child} references parent {parent} (UUID: \
                         {parent_uuid}), which does not exist"
                    )?;
                    writeln!(
                        out,
                        "  → Restore the parent, or remove it from {child}'s frontmatter"
                    )?;
                }
                LinkIssue::StaleHrid { child } => {
                    writeln!(out, "Stale parent HRID in {child}")?;
                }
            }
        }
    }

    if !result.suspect.is_empty() {
        writeln!(out, "\n[Suspect Links]\n")?;
        for issue in &result.suspect {
            let note = if issue.current_fingerprint.is_none() {
                " (parent does not exist)"
            } else {
                ""
            };
            writeln!(out, "{} → {}{note}", issue.child, issue.parent)?;
        }
        writeln!(
            out,
            "  → Run 'req review' to see details and accept changes"
        )?;
    }
    Ok(())
}

fn describe_link_counts(links: &[LinkIssue]) -> String {
    let mut cycles = 0;
    let mut broken = 0;
    let mut stale = 0;
    for link in links {
        match link {
            LinkIssue::CircularDependency { .. } => cycles += 1,
            LinkIssue::BrokenReference { .. } => broken += 1,
            LinkIssue::StaleHrid { .. } => stale += 1,
        }
    }

    [
        (cycles, "cycle(s)"),
        (broken, "broken ref(s)"),
        (stale, "stale HRID(s)"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, name)| format!("{count} {name}"))
    .collect::<Vec<_>>()
    .join(", ")
}
