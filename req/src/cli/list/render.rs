//! Rendering of list rows as table, JSON, CSV, or tree output.

use std::io::{self, Write};

use clap::ValueEnum;
use req_core::{Directory, Hrid, Outline};
use serde::{Serialize, Serializer};

use super::{
    OutputFormat,
    row::{Direction, Row},
};

/// Available table columns.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Default, ValueEnum)]
pub(super) enum ListColumn {
    #[default]
    Hrid,
    Title,
    Kind,
    Namespace,
    Parents,
    Children,
    Tags,
    Path,
    Created,
}

impl ListColumn {
    const fn header(self) -> &'static str {
        match self {
            Self::Hrid => "HRID",
            Self::Title => "Title",
            Self::Kind => "Kind",
            Self::Namespace => "Namespace",
            Self::Parents => "Parents",
            Self::Children => "Children",
            Self::Tags => "Tags",
            Self::Path => "Path",
            Self::Created => "Created",
        }
    }

    fn value(self, directory: &Directory, outline: &Outline) -> String {
        let digits = directory.config().digits();
        let join = |hrids: Vec<&Hrid>| {
            hrids
                .into_iter()
                .map(|hrid| hrid.display(digits).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };

        let Outline {
            uuid, hrid, tags, ..
        } = outline;
        match self {
            Self::Hrid => hrid.display(digits).to_string(),
            Self::Title => outline.title.clone(),
            Self::Kind => hrid.kind().to_string(),
            Self::Namespace => hrid.namespace().join("-"),
            Self::Parents => join(
                directory
                    .parents(*uuid)
                    .iter()
                    .map(|link| link.hrid)
                    .collect(),
            ),
            Self::Children => join(
                directory
                    .children(*uuid)
                    .iter()
                    .map(|child| &child.hrid)
                    .collect(),
            ),
            Self::Tags => tags.iter().cloned().collect::<Vec<_>>().join(", "),
            Self::Path => directory
                .path_for(hrid)
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            Self::Created => outline.created.to_string(),
        }
    }
}

const TABLE_COLUMNS: &[ListColumn] = &[
    ListColumn::Hrid,
    ListColumn::Title,
    ListColumn::Kind,
    ListColumn::Parents,
    ListColumn::Children,
    ListColumn::Tags,
];

const CSV_COLUMNS: &[ListColumn] = &[
    ListColumn::Hrid,
    ListColumn::Title,
    ListColumn::Kind,
    ListColumn::Parents,
    ListColumn::Children,
    ListColumn::Tags,
    ListColumn::Path,
];

/// How to print rows.
pub(super) struct Renderer<'a> {
    pub(super) directory: &'a Directory,
    /// The columns to print, or empty for the format's defaults.
    pub(super) columns: &'a [ListColumn],
    pub(super) output: OutputFormat,
    /// Draw a tree, whatever the output format.
    pub(super) tree: bool,
    pub(super) quiet: bool,
    pub(super) ascii: bool,
    /// Text to highlight in titles.
    pub(super) highlight: Option<&'a str>,
}

impl Renderer<'_> {
    pub(super) fn render(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        match self.output {
            OutputFormat::Table if self.tree => self.render_tree(rows, out),
            OutputFormat::Table if self.quiet => self.render_quiet(rows, out),
            OutputFormat::Table => self.render_table(rows, out),
            OutputFormat::Json => self.render_json(rows, out),
            OutputFormat::Csv => self.render_csv(rows, out),
        }
    }

    const fn columns_or<'c>(&'c self, default: &'c [ListColumn]) -> &'c [ListColumn] {
        if self.columns.is_empty() {
            default
        } else {
            self.columns
        }
    }

    fn render_tree(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        let (branch, last_branch, line) = if self.ascii {
            ("|- ", "`- ", "|  ")
        } else {
            ("├─ ", "└─ ", "│  ")
        };

        // For each ancestor of the current row, whether more siblings follow
        // it.
        let mut open: Vec<bool> = Vec::new();
        for (row, has_next_sibling) in rows.iter().zip(next_siblings(rows)) {
            open.resize(row.depth, false);

            let mut prefix = String::new();
            if row.depth > 0 {
                // Roots have no lines between them, so start below the root.
                for &open in &open[1..] {
                    prefix.push_str(if open { line } else { "   " });
                }
                prefix.push_str(if has_next_sibling {
                    branch
                } else {
                    last_branch
                });
            }
            open.push(has_next_sibling);

            let marker = match row.direction {
                Direction::Up => "↑ ",
                Direction::Down => "↓ ",
                Direction::None => "",
            };
            let hrid = row.outline.hrid.display(self.directory.config().digits());
            writeln!(out, "{prefix}{marker}{hrid} {}", row.outline.title)?;
        }
        Ok(())
    }

    fn table_cells(&self, row: &Row, columns: &[ListColumn]) -> Vec<String> {
        columns
            .iter()
            .map(|column| {
                let value = column.value(self.directory, row.outline);
                match (column, self.highlight) {
                    (ListColumn::Hrid, _) => add_direction(&value, row),
                    (ListColumn::Title, Some(search)) => highlight_match(&value, search),
                    _ => value,
                }
            })
            .collect()
    }

    fn render_quiet(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        let columns = self.columns_or(&[ListColumn::Hrid]);
        for row in rows {
            writeln!(out, "{}", self.table_cells(row, columns).join("\t"))?;
        }
        Ok(())
    }

    fn render_table(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        let columns = self.columns_or(TABLE_COLUMNS);
        let headers = columns.iter().map(|column| column.header().to_string());
        let mut table = vec![headers.collect::<Vec<_>>()];
        table.extend(rows.iter().map(|row| self.table_cells(row, columns)));

        let widths: Vec<usize> = (0..columns.len())
            .map(|column| {
                let cells = table.iter().map(|cells| display_width(&cells[column]));
                cells.max().unwrap_or(0)
            })
            .collect();
        let rule = widths.iter().map(|width| "-".repeat(*width)).collect();
        table.insert(1, rule);

        for cells in table {
            for (cell, width) in cells.iter().zip(&widths) {
                let padding = width - display_width(cell);
                write!(out, "{cell}{:padding$}  ", "")?;
            }
            writeln!(out)?;
        }
        Ok(())
    }

    fn render_json(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        let rows: Vec<_> = rows
            .iter()
            .map(|row| JsonRow {
                directory: self.directory,
                outline: row.outline,
                columns: self.columns_or(ListColumn::value_variants()),
            })
            .collect();
        serde_json::to_writer_pretty(&mut *out, &rows)?;
        writeln!(out)
    }

    fn render_csv(&self, rows: &[Row], out: &mut impl Write) -> io::Result<()> {
        let columns = self.columns_or(CSV_COLUMNS);
        if !self.quiet {
            let headers: Vec<_> = columns.iter().map(|column| column.header()).collect();
            writeln!(out, "{}", headers.join(","))?;
        }
        for row in rows {
            let values: Vec<_> = columns
                .iter()
                .map(|column| csv_escape(&column.value(self.directory, row.outline)))
                .collect();
            writeln!(out, "{}", values.join(","))?;
        }
        Ok(())
    }
}

/// A requirement as a JSON object. The HRID is always included, and fields
/// without a value are left out.
struct JsonRow<'a> {
    directory: &'a Directory,
    outline: &'a Outline,
    columns: &'a [ListColumn],
}

impl Serialize for JsonRow<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields = ListColumn::value_variants()
            .iter()
            .filter(|column| **column == ListColumn::Hrid || self.columns.contains(column))
            .map(|column| (*column, column.value(self.directory, self.outline)))
            // Titles are a basic part of a requirement, so show empty ones.
            .filter(|(column, value)| *column == ListColumn::Title || !value.is_empty())
            .map(|(column, value)| (column.header().to_ascii_lowercase(), value));
        serializer.collect_map(fields)
    }
}

/// For each row of a tree, whether another row with the same parent follows.
fn next_siblings(rows: &[Row]) -> Vec<bool> {
    // Going backwards: whether a row was seen at each depth since the last row
    // that was shallower than it.
    let mut seen: Vec<bool> = Vec::new();
    let mut result: Vec<bool> = rows
        .iter()
        .rev()
        .map(|row| {
            seen.resize(row.depth + 1, false);
            std::mem::replace(&mut seen[row.depth], true)
        })
        .collect();
    result.reverse();
    result
}

/// Mark an HRID with one arrow per link between it and the target.
fn add_direction(hrid: &str, row: &Row) -> String {
    let arrow = match row.direction {
        Direction::Up => "↑",
        Direction::Down => "↓",
        Direction::None => return hrid.to_string(),
    };
    format!("{} {hrid}", arrow.repeat(row.depth.max(1)))
}

/// Terminal display width of a value, ignoring ANSI escape sequences.
///
/// Byte length would over-count any non-ASCII text (such as the `↑`/`↓`
/// relationship markers, which are three bytes but one column wide) and
/// misalign every subsequent column.
fn display_width(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(strip_ansi(text).as_str())
}

fn highlight_match(text: &str, search: &str) -> String {
    use crate::cli::terminal::supports_color;

    let lower_text = text.to_ascii_lowercase();
    let lower_search = search.to_ascii_lowercase();

    lower_text.find(&lower_search).map_or_else(
        || text.to_string(),
        |pos| {
            let before = &text[..pos];
            let matched = &text[pos..pos + search.len()];
            let after = &text[pos + search.len()..];

            if supports_color() {
                // Use underline for matches
                format!("{before}\x1b[4m{matched}\x1b[24m{after}")
            } else {
                // Use << >> markers when no color support
                format!("{before}<<{matched}>>{after}")
            }
        },
    )
}

fn strip_ansi(text: &str) -> String {
    // Simple ANSI escape sequence stripper for width calculation
    let mut result = String::new();
    let mut in_escape = false;

    for ch in text.chars() {
        if ch == '\x1b' {
            in_escape = true;
        } else if in_escape {
            if ch == 'm' {
                in_escape = false;
            }
        } else if !in_escape {
            result.push(ch);
        }
    }

    result
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            filter::Selection,
            fixtures::{CHILD, LEAF, ROOT, find, store},
            row::{produce_base_rows, produce_direction_rows, produce_tree_rows},
        },
        *,
    };

    fn render(
        directory: &Directory,
        rows: &[Row],
        configure: impl FnOnce(&mut Renderer),
    ) -> String {
        let mut renderer = Renderer {
            directory,
            columns: &[],
            output: OutputFormat::Table,
            tree: false,
            quiet: false,
            ascii: false,
            highlight: None,
        };
        configure(&mut renderer);
        let mut out = Vec::new();
        renderer.render(rows, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn base_rows<'a>(directory: &'a Directory, hrids: &[&str]) -> Vec<Row<'a>> {
        let targets: Vec<_> = hrids.iter().map(|hrid| find(directory, hrid)).collect();
        produce_base_rows(&Selection::All, &targets)
    }

    #[test]
    fn table_aligns_columns_and_marks_direction() {
        let (_tmp, directory) = store();
        let targets = [find(&directory, LEAF)];
        let rows = produce_direction_rows(&directory, &Selection::All, &targets, Direction::Up, 9);
        let output = render(&directory, &rows, |r| {
            r.columns = &[ListColumn::Hrid, ListColumn::Title, ListColumn::Tags];
        });
        assert_eq!(
            output,
            [
                "HRID        Title  Tags  \n",
                "----------  -----  ----  \n",
                "↑ SYS-002   Child        \n",
                "↑↑ SYS-001  Root   core  \n",
            ]
            .concat()
        );
    }

    #[test]
    fn quiet_table_prints_only_hrids_by_default() {
        let (_tmp, directory) = store();
        let output = render(&directory, &base_rows(&directory, &[ROOT, LEAF]), |r| {
            r.quiet = true;
        });
        assert_eq!(output, "SYS-001\nSYSTEM-AUTH-USR-007\n");
    }

    #[test]
    fn json_omits_fields_without_a_value() {
        let (_tmp, directory) = store();
        let output = render(&directory, &base_rows(&directory, &[ROOT, LEAF]), |r| {
            r.output = OutputFormat::Json;
        });
        let path = |hrid| directory.root().join(format!("{hrid}.md"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&output).unwrap(),
            serde_json::json!([
                {
                    "hrid": "SYS-001",
                    "title": "Root",
                    "kind": "SYS",
                    "children": "SYS-002, SYS-003",
                    "tags": "core",
                    "path": path(ROOT),
                    "created": "2024-01-04T00:00:00Z",
                },
                {
                    "hrid": "SYSTEM-AUTH-USR-007",
                    "title": "Login",
                    "kind": "USR",
                    "namespace": "SYSTEM-AUTH",
                    "parents": "SYS-002",
                    "tags": "Security, UI",
                    "path": path(LEAF),
                    "created": "2024-01-01T00:00:00Z",
                },
            ])
        );
    }

    #[test]
    fn json_always_includes_the_hrid() {
        let (_tmp, directory) = store();
        let output = render(&directory, &base_rows(&directory, &[CHILD]), |r| {
            r.output = OutputFormat::Json;
            r.columns = &[ListColumn::Title];
        });
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&output).unwrap(),
            serde_json::json!([{ "hrid": "SYS-002", "title": "Child" }])
        );
    }

    #[test]
    fn csv_quotes_values_and_omits_the_header_when_quiet() {
        let (_tmp, directory) = store();
        let rows = base_rows(&directory, &[LEAF]);
        let render_csv = |quiet| {
            render(&directory, &rows, |r| {
                r.output = OutputFormat::Csv;
                r.columns = &[ListColumn::Title, ListColumn::Tags];
                r.quiet = quiet;
            })
        };
        assert_eq!(render_csv(false), "Title,Tags\nLogin,\"Security, UI\"\n");
        assert_eq!(render_csv(true), "Login,\"Security, UI\"\n");
    }

    #[test]
    fn tree_lines_join_siblings() {
        let (_tmp, directory) = store();
        let rows = produce_tree_rows(&directory, &Selection::All, &[], usize::MAX);
        assert_eq!(
            render(&directory, &rows, |r| r.tree = true),
            "SYS-001 Root\n├─ ↓ SYS-002 Child\n│  └─ ↓ SYSTEM-AUTH-USR-007 Login\n└─ ↓ SYS-003 \
             Sibling\n"
        );
        assert_eq!(
            render(&directory, &rows, |r| {
                r.tree = true;
                r.ascii = true;
            }),
            "SYS-001 Root\n|- ↓ SYS-002 Child\n|  `- ↓ SYSTEM-AUTH-USR-007 Login\n`- ↓ SYS-003 \
             Sibling\n"
        );
    }

    #[test]
    fn display_width_ignores_ansi_and_counts_columns() {
        // ANSI escapes take no columns.
        assert_eq!(display_width("\x1b[4mabc\x1b[24m"), 3);
        // The relationship markers are multi-byte but single-column.
        assert_eq!(display_width("\u{2191} SYS-001"), 9);
    }

    #[test]
    fn csv_escape_quotes_special_characters() {
        assert_eq!(csv_escape("simple"), "simple");
        assert_eq!(csv_escape("needs,comma"), "\"needs,comma\"");
        assert_eq!(csv_escape("quote\"here"), "\"quote\"\"here\"");
        assert_eq!(csv_escape("two\nlines"), "\"two\nlines\"");
    }
}
