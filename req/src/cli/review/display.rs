//! Output formatting for suspect links (table, detail, grouped, JSON).

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
};

use req_core::{Directory, Hrid, SuspectLink};
use serde::Serialize;

use crate::cli::terminal::Colorize;

/// A suspect link, as serialized in the JSON formats.
#[derive(Serialize)]
pub(super) struct Row {
    pub(super) child: Requirement,
    pub(super) parent: Requirement,
    status: &'static str,
    stored_fingerprint: String,
    current_fingerprint: String,
}

/// One end of a link. The title and path are unknown if it is missing.
#[derive(Serialize)]
pub(super) struct Requirement {
    #[serde(skip)]
    id: Hrid,
    pub(super) hrid: String,
    title: Option<String>,
    path: Option<String>,
    kind: String,
}

impl Requirement {
    fn new(id: &Hrid, directory: &Directory) -> Self {
        Self {
            id: id.clone(),
            hrid: id.display(directory.config().digits()).to_string(),
            title: directory.find_by_hrid(id).map(|r| r.content.title.clone()),
            path: directory.path_for(id).map(|p| p.display().to_string()),
            kind: id.kind().to_string(),
        }
    }

    fn title(&self) -> &str {
        self.title.as_deref().unwrap_or("(missing)")
    }
}

pub(super) fn rows(links: &[SuspectLink], directory: &Directory) -> Vec<Row> {
    links
        .iter()
        .map(|link| {
            let missing = directory.find_by_uuid(link.parent_uuid).is_none();
            Row {
                child: Requirement::new(&link.child_hrid, directory),
                parent: Requirement::new(&link.parent_hrid, directory),
                status: if missing {
                    "parent missing"
                } else {
                    "fingerprint drift"
                },
                stored_fingerprint: link.stored_fingerprint.clone(),
                current_fingerprint: link.current_fingerprint.clone(),
            }
        })
        .collect()
}

#[derive(Serialize)]
struct Summary<'a> {
    total_count: usize,
    unique_parents: usize,
    unique_children: usize,
    by_kind: BTreeMap<&'a str, usize>,
}

impl<'a> Summary<'a> {
    fn new(rows: &'a [Row]) -> Self {
        let mut by_kind = BTreeMap::new();
        for row in rows {
            *by_kind.entry(row.child.kind.as_str()).or_default() += 1;
        }
        let unique = |id: fn(&Row) -> &Hrid| rows.iter().map(id).collect::<BTreeSet<_>>().len();
        Self {
            total_count: rows.len(),
            unique_parents: unique(|row| &row.parent.id),
            unique_children: unique(|row| &row.child.id),
            by_kind,
        }
    }
}

pub(super) fn write_json(rows: &[Row], out: &mut impl Write) -> io::Result<()> {
    #[derive(Serialize)]
    struct Output<'a> {
        summary: Summary<'a>,
        links: &'a [Row],
    }

    let summary = Summary::new(rows);
    let output = Output {
        summary,
        links: rows,
    };
    writeln!(out, "{}", serde_json::to_string_pretty(&output)?)?;
    Ok(())
}

pub(super) fn write_stats(rows: &[Row], out: &mut impl Write) -> io::Result<()> {
    let summary = Summary::new(rows);
    writeln!(out, "Suspect Link Statistics")?;
    writeln!(out)?;
    writeln!(out, "Total suspect links:       {}", summary.total_count)?;
    writeln!(out, "Unique parents affected:   {}", summary.unique_parents)?;
    writeln!(
        out,
        "Unique children affected:  {}",
        summary.unique_children
    )?;
    writeln!(out)?;
    writeln!(out, "By child requirement kind:")?;
    for (kind, count) in &summary.by_kind {
        writeln!(out, "  {kind}  →  *     {count} links")?;
    }
    writeln!(out)?;

    if summary.unique_parents > 1 {
        let mut parents = group(rows, |row| (&row.parent, &row.child));
        parents.sort_by_key(|(_, children)| std::cmp::Reverse(children.len()));

        writeln!(out, "Most affected parents:")?;
        for (parent, children) in parents.iter().take(3) {
            writeln!(out, "  {}  (children: {})", parent.hrid, children.len())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

pub(super) fn write_detail(rows: &[Row], out: &mut impl Write) -> io::Result<()> {
    let rule = "━".repeat(70);
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            writeln!(out)?;
        }
        writeln!(out, "{}", rule.dim())?;
        writeln!(out, "Suspect Link #{} of {}", i + 1, rows.len())?;
        writeln!(out)?;
        for (label, requirement) in [("CHILD: ", &row.child), ("PARENT:", &row.parent)] {
            writeln!(
                out,
                "  {label}  {}  {}",
                requirement.hrid,
                requirement.title()
            )?;
            if let Some(path) = &requirement.path {
                writeln!(out, "           Path:     {path}")?;
            }
            writeln!(out)?;
        }
        if row.current_fingerprint.is_empty() {
            writeln!(out, "  REASON:  Parent is missing")?;
        } else {
            writeln!(out, "  REASON:  Parent content changed (fingerprint drift)")?;
            writeln!(out)?;
            writeln!(out, "  STORED:  {}", row.stored_fingerprint)?;
            writeln!(out, "  CURRENT: {}", row.current_fingerprint)?;
            writeln!(out)?;
            writeln!(out, "  ACTIONS:")?;
            writeln!(
                out,
                "    req review --accept --child {} --parent {}",
                row.child.hrid, row.parent.hrid
            )?;
        }
        writeln!(out, "{}", rule.dim())?;
    }
    Ok(())
}

pub(super) fn write_table(rows: &[Row], out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "Suspect Links Found: {}", rows.len())?;
    writeln!(out)?;
    writeln!(
        out,
        "{:<12} {} {:<12}     TITLE (CHILD → PARENT)",
        "CHILD",
        "→".dim(),
        "PARENT"
    )?;
    writeln!(out, "{}", "─".repeat(70).dim())?;
    for Row { child, parent, .. } in rows {
        writeln!(
            out,
            "{:<12} {arrow} {:<12}     {} {arrow} {}",
            child.hrid,
            parent.hrid,
            child.title(),
            parent.title(),
            arrow = "→".dim(),
        )?;
    }
    writeln!(out)?;
    writeln!(
        out,
        "{}",
        "Run 'req review --detail' for paths and fingerprints".dim()
    )?;
    writeln!(
        out,
        "{}",
        "Run 'req review --accept --all --yes' to accept all changes".dim()
    )?;
    Ok(())
}

/// Write the rows as trees. `split` returns the root and leaf of a row.
pub(super) fn write_groups(
    name: &str,
    plural: &str,
    rows: &[Row],
    split: fn(&Row) -> (&Requirement, &Requirement),
    out: &mut impl Write,
) -> io::Result<()> {
    let groups = group(rows, split);
    writeln!(
        out,
        "Suspect Links by {name} ({} {plural}, {} links total)",
        groups.len(),
        rows.len()
    )?;
    writeln!(out)?;
    for (root, leaves) in groups {
        writeln!(out, "{} ({})", root.hrid, root.title())?;
        for (i, leaf) in leaves.iter().enumerate() {
            let prefix = if i + 1 == leaves.len() {
                "└─"
            } else {
                "├─"
            };
            writeln!(out, "{prefix}  {}  {}", leaf.hrid, leaf.title())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn group(
    rows: &[Row],
    split: fn(&Row) -> (&Requirement, &Requirement),
) -> Vec<(&Requirement, Vec<&Requirement>)> {
    let mut groups = BTreeMap::new();
    for row in rows {
        let (root, leaf) = split(row);
        groups
            .entry(&root.id)
            .or_insert_with(|| (root, Vec::new()))
            .1
            .push(leaf);
    }
    groups.into_values().collect()
}
