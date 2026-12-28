//! The `req list` command.
//!
//! Listing is a small pipeline, with one submodule per stage:
//!
//! - `filter`: select the requirements that match the command-line filters
//! - `row`: produce result rows (traversal, sorting, pagination)
//! - `render`: print rows as a table, JSON, CSV, or tree

use std::{
    io::{BufWriter, Write},
    path::PathBuf,
};

use anyhow::Context;
use clap::{Parser, ValueEnum};
use req_core::{Directory, Hrid};
use tracing::instrument;

use super::{parse_hrid, terminal::Colorize};

mod filter;
mod render;
mod row;

use filter::{Filters, Selection};
use render::{ListColumn, Renderer};
use row::{
    Direction, Row, apply_offset_limit, apply_sort, augment_with_context, produce_base_rows,
    produce_direction_rows, produce_tree_rows, resolve_depth, truncation_count,
};

const DEFAULT_LIMIT: usize = 200;

/// Command arguments for `req list`.
#[derive(Debug, Parser)]
#[command(about = "List requirements with filters and relationship views")]
#[allow(clippy::struct_excessive_bools)]
pub struct List {
    /// HRIDs to use as primary targets.
    #[arg(value_parser = parse_hrid)]
    targets: Vec<Hrid>,

    /// Columns to display (comma-separated).
    #[arg(long, value_delimiter = ',', value_name = "COL")]
    columns: Vec<ListColumn>,

    /// Sort field (default: hrid).
    #[arg(long, value_enum, default_value_t)]
    sort: SortField,

    /// Output format (default: table).
    #[arg(long, value_enum, default_value_t)]
    output: OutputFormat,

    /// Suppress headers and format rows for scripting.
    #[arg(long)]
    quiet: bool,

    /// Filter by requirement kind (comma-separated, case-insensitive).
    #[arg(long, value_delimiter = ',', value_name = "KIND")]
    kind: Vec<String>,

    /// Filter by namespace segment (comma-separated, case-insensitive).
    #[arg(long, value_delimiter = ',', value_name = "NS")]
    namespace: Vec<String>,

    /// Filter by tag (comma-separated, case-insensitive).
    #[arg(long, value_delimiter = ',', value_name = "TAG")]
    tag: Vec<String>,

    /// Show only requirements without parents.
    #[arg(long)]
    orphans: bool,

    /// Show only requirements without children.
    #[arg(long)]
    leaves: bool,

    /// Case-insensitive substring match against title/body.
    #[arg(long, conflicts_with = "regex")]
    contains: Option<String>,

    /// Regular expression match against title/body.
    #[arg(long)]
    regex: Option<String>,

    /// Relationship view to apply (default: summary table).
    #[arg(long, value_enum, default_value_t)]
    view: View,

    /// Depth limit for relationship views (0 = unlimited, defaults vary by
    /// view).
    #[arg(long, value_name = "N")]
    depth: Option<usize>,

    /// Limit number of rows returned.
    #[arg(long)]
    limit: Option<usize>,

    /// Skip the first N rows.
    #[arg(long)]
    offset: Option<usize>,

    /// Use ASCII characters instead of UTF-8 box drawing.
    #[arg(long)]
    ascii: bool,
}

/// Supported output formats.
#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum, Default)]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
    Csv,
}

/// Sortable fields.
#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum, Default)]
pub enum SortField {
    #[default]
    Hrid,
    Kind,
    Title,
    Created,
}

/// View applied to the listing results.
#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum, Default)]
pub enum View {
    #[default]
    Summary,
    Parents,
    Children,
    Ancestors,
    Descendants,
    Tree,
    Context,
}

impl View {
    const fn name(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Parents => "parents",
            Self::Children => "children",
            Self::Ancestors => "ancestors",
            Self::Descendants => "descendants",
            Self::Tree => "tree",
            Self::Context => "context",
        }
    }
}

impl List {
    #[instrument(level = "debug", skip_all)]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let mut out = BufWriter::new(out);
        self.write_to(root, &mut out)?;
        out.flush()?;
        Ok(())
    }

    fn write_to(&self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let directory = Directory::new(root)?;
        let filters = Filters::new(self)?;
        let selection = filters.select(&directory)?;

        let mut rows = self.produce_rows(&directory, &selection)?;
        if self.view != View::Tree {
            apply_sort(&mut rows, self.sort);
        }

        let limit = match self.limit {
            None => Some(DEFAULT_LIMIT),
            Some(0) => None, // Unlimited
            limit => limit,
        };
        let no_matches = rows.is_empty() && filters.any();
        let truncated = truncation_count(rows.len(), self.offset, limit);
        let rows = apply_offset_limit(rows, self.offset, limit);

        let decorate = !self.quiet && self.output == OutputFormat::Table;
        if decorate {
            let depth = match self.depth_limit() {
                _ if self.view == View::Summary => String::new(),
                usize::MAX => ", depth: unlimited".to_string(),
                depth => format!(", depth: {depth}"),
            };
            let limit = limit.map_or_else(|| "unlimited".to_string(), |limit| limit.to_string());
            let header = format!(
                "Listing requirements (view: {}{depth}, filters: {}, limit: {limit})",
                self.view.name(),
                filters.describe()
            );
            writeln!(out, "{}", header.dim())?;
            if no_matches {
                writeln!(out, "No requirements matched the filters provided.")?;
                return Ok(());
            }
        }

        Renderer {
            directory: &directory,
            columns: &self.columns,
            output: self.output,
            tree: self.view == View::Tree,
            quiet: self.quiet,
            ascii: self.ascii,
            highlight: filters.contains.as_deref(),
        }
        .render(&rows, out)?;

        if decorate && truncated > 0 {
            let ellipsis = "…".dim();
            writeln!(
                out,
                "\n{ellipsis} +{truncated} more (use --limit or --offset)"
            )?;
        }
        Ok(())
    }

    /// The maximum depth of relationship views, where `usize::MAX` is
    /// unlimited.
    fn depth_limit(&self) -> usize {
        let default = match self.view {
            View::Parents | View::Children | View::Context => 1,
            View::Summary | View::Ancestors | View::Descendants | View::Tree => usize::MAX,
        };
        resolve_depth(self.depth, default)
    }

    /// Produce the result rows for the selected relationship view.
    fn produce_rows<'a>(
        &self,
        directory: &'a Directory,
        selection: &Selection,
    ) -> anyhow::Result<Vec<Row<'a>>> {
        let digits = directory.config().digits();
        let targets = self
            .targets
            .iter()
            .map(|hrid| {
                directory
                    .find_by_hrid(hrid)
                    .with_context(|| format!("requirement {} not found", hrid.display(digits)))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let depth = self.depth_limit();

        // The tree view chooses its own roots when there are no targets.
        if self.view == View::Tree {
            return Ok(produce_tree_rows(directory, selection, &targets, depth));
        }

        let targets = if targets.is_empty() {
            directory.requirements().collect()
        } else {
            targets
        };
        let related =
            |direction| produce_direction_rows(directory, selection, &targets, direction, depth);

        Ok(match self.view {
            View::Summary | View::Tree => produce_base_rows(selection, &targets),
            View::Parents | View::Ancestors => related(Direction::Up),
            View::Children | View::Descendants => related(Direction::Down),
            View::Context => {
                let base = produce_base_rows(selection, &targets);
                augment_with_context(directory, base, depth)
            }
        })
    }
}

/// A store shared by the submodule tests.
#[cfg(test)]
mod fixtures {
    use req_core::{Directory, Outline};
    use tempfile::TempDir;

    pub(super) const ROOT: &str = "SYS-001";
    pub(super) const CHILD: &str = "SYS-002";
    pub(super) const SIBLING: &str = "SYS-003";
    pub(super) const LEAF: &str = "SYSTEM-AUTH-USR-007";

    /// ```text
    /// ROOT
    /// ├─ CHILD
    /// │  └─ LEAF
    /// └─ SIBLING
    /// ```
    ///
    /// They were created in the opposite order to their HRIDs.
    pub(super) fn store() -> (TempDir, Directory) {
        let tmp = tempfile::tempdir().unwrap();
        for (id, hrid, title, tags, parent) in [
            (1, ROOT, "Root", "core", None),
            (2, CHILD, "Child", "", Some((1, ROOT, "Root"))),
            (3, SIBLING, "Sibling", "", Some((1, ROOT, "Root"))),
            (4, LEAF, "Login", "Security, UI", Some((2, CHILD, "Child"))),
        ] {
            let uuid = |id| format!("00000000-0000-0000-0000-00000000000{id}");
            let (parents, body) = parent.map_or_else(Default::default, |(id, hrid, title)| {
                let uuid = uuid(id);
                (
                    format!("{{uuid: {uuid}, fingerprint: '', hrid: {hrid}}}"),
                    format!("Refines {title}"),
                )
            });
            let text = format!(
                "---\n_version: '1'\nuuid: {}\ncreated: 2024-01-0{}T00:00:00Z\ntags: \
                 [{tags}]\nparents: [{parents}]\n---\n# {hrid} {title}\n\n{body}\n",
                uuid(id),
                5 - id
            );
            std::fs::write(tmp.path().join(format!("{hrid}.md")), text).unwrap();
        }
        let directory = Directory::new(tmp.path().to_path_buf()).unwrap();
        (tmp, directory)
    }

    pub(super) fn find<'a>(directory: &'a Directory, hrid: &str) -> &'a Outline {
        directory.find_by_hrid(&hrid.parse().unwrap()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `req list` with the given arguments on a store holding SYS-001 and
    /// its children USR-001 to USR-003.
    fn list(args: &[&str]) -> anyhow::Result<String> {
        let tmp = tempfile::tempdir().unwrap();
        let mut directory = Directory::new(tmp.path().to_path_buf()).unwrap();
        let mut add = |kind, content: &str| {
            let requirement = directory.add_requirement(kind, content.to_string());
            requirement.unwrap().hrid().clone()
        };
        let parent = add("SYS", "# Parent");
        let children = ["# One", "# Two", "# Three"].map(|content| add("USR", content));
        for child in &children {
            directory.link_requirement(child, &parent).unwrap();
        }
        directory.flush().unwrap();

        let mut out = Vec::new();
        List::try_parse_from([&["list"], args].concat())
            .unwrap()
            .write_to(tmp.path().to_path_buf(), &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn views_select_related_requirements() {
        for (args, expected) in [
            (
                &["--view", "summary"][..],
                "SYS-001\nUSR-001\nUSR-002\nUSR-003\n",
            ),
            (&["USR-001", "--view", "parents"], "↑ SYS-001\n"),
            (&["USR-001", "--view", "ancestors"], "↑ SYS-001\n"),
            (
                &["SYS-001", "--view", "children"],
                "↓ USR-001\n↓ USR-002\n↓ USR-003\n",
            ),
            (
                &["SYS-001", "--view", "descendants"],
                "↓ USR-001\n↓ USR-002\n↓ USR-003\n",
            ),
            (&["USR-002", "--view", "context"], "↑ SYS-001\nUSR-002\n"),
            (&["USR-002", "--view", "tree"], "USR-002 Two\n"),
        ] {
            let args = [&["--quiet"], args].concat();
            assert_eq!(list(&args).unwrap(), expected, "{args:?}");
        }
    }

    #[test]
    fn table_header_and_footer_describe_the_listing() {
        let output = list(&[
            "--kind",
            "usr",
            "--limit",
            "1",
            "--offset",
            "1",
            "--columns",
            "hrid",
        ]);
        assert_eq!(
            output.unwrap(),
            [
                "Listing requirements (view: summary, filters: kind: usr, limit: 1)\n",
                "HRID     \n",
                "-------  \n",
                "USR-002  \n",
                "\n… +1 more (use --limit or --offset)\n",
            ]
            .concat()
        );
        let unlimited = list(&["--limit", "0"]).unwrap();
        assert!(unlimited.contains("limit: unlimited"), "{unlimited}");
    }

    #[test]
    fn header_shows_the_depth_of_relationship_views() {
        for (args, expected) in [
            (&["--depth", "2"][..], "(view: summary, filters"),
            (&["--view", "parents"], "(view: parents, depth: 1, filters"),
            (
                &["--view", "children", "--depth", "0"],
                "(view: children, depth: unlimited, filters",
            ),
            (
                &["--view", "ancestors"],
                "(view: ancestors, depth: unlimited, filters",
            ),
            (
                &["--view", "descendants", "--depth", "2"],
                "(view: descendants, depth: 2, filters",
            ),
            (&["--view", "context"], "(view: context, depth: 1, filters"),
            (
                &["--view", "tree"],
                "(view: tree, depth: unlimited, filters",
            ),
        ] {
            let output = list(args).unwrap();
            assert!(output.contains(expected), "{args:?}: {output}");
        }
    }

    #[test]
    fn no_matches_and_unknown_targets_are_reported() {
        assert_eq!(
            list(&["--kind", "TST"]).unwrap(),
            "Listing requirements (view: summary, filters: kind: tst, limit: 200)\nNo \
             requirements matched the filters provided.\n"
        );
        assert_eq!(list(&["--kind", "TST", "--quiet"]).unwrap(), "");
        assert_eq!(
            list(&["--kind", "TST", "--output", "json"]).unwrap(),
            "[]\n"
        );
        let error = list(&["SYS-009"]).unwrap_err();
        assert_eq!(error.to_string(), "requirement SYS-009 not found");
    }
}
