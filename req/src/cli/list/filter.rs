//! Selecting the requirements that match the filters.

use std::collections::HashSet;

use anyhow::Context;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use regex::Regex;
use req_core::{Directory, Outline};
use uuid::Uuid;

use super::List;

/// Compiled filters derived from the command-line arguments.
#[derive(Debug, Default)]
pub(super) struct Filters {
    pub(super) kinds: Vec<String>,
    pub(super) namespaces: Vec<String>,
    pub(super) tags: Vec<String>,
    pub(super) orphans: bool,
    pub(super) leaves: bool,
    pub(super) contains: Option<String>,
    pub(super) regex: Option<Regex>,
}

/// The requirements that match the filters.
pub(super) enum Selection {
    All,
    Only(HashSet<Uuid>),
}

impl Selection {
    pub(super) fn contains(&self, outline: &Outline) -> bool {
        match self {
            Self::All => true,
            Self::Only(uuids) => uuids.contains(&outline.uuid),
        }
    }
}

impl Filters {
    pub(super) fn new(cmd: &List) -> anyhow::Result<Self> {
        let regex = if let Some(pattern) = &cmd.regex {
            Some(Regex::new(pattern).with_context(|| format!("invalid regex: {pattern}"))?)
        } else {
            None
        };

        Ok(Self {
            kinds: cmd
                .kind
                .iter()
                .map(String::as_str)
                .map(str::to_ascii_lowercase)
                .collect(),
            namespaces: cmd
                .namespace
                .iter()
                .map(String::as_str)
                .map(str::to_ascii_lowercase)
                .collect(),
            tags: cmd
                .tag
                .iter()
                .map(String::as_str)
                .map(str::to_ascii_lowercase)
                .collect(),
            orphans: cmd.orphans,
            leaves: cmd.leaves,
            contains: cmd.contains.as_deref().map(str::to_ascii_lowercase),
            regex,
        })
    }

    pub(super) const fn any(&self) -> bool {
        !self.kinds.is_empty()
            || !self.namespaces.is_empty()
            || !self.tags.is_empty()
            || self.orphans
            || self.leaves
            || self.contains.is_some()
            || self.regex.is_some()
    }

    /// Human-readable summary of the active filters for the listing header.
    pub(super) fn describe(&self) -> String {
        if !self.any() {
            return "none".to_string();
        }

        let mut parts = Vec::new();
        if !self.kinds.is_empty() {
            parts.push(format!("kind: {}", self.kinds.join(", ")));
        }
        if !self.namespaces.is_empty() {
            parts.push(format!("namespace: {}", self.namespaces.join(", ")));
        }
        if !self.tags.is_empty() {
            parts.push(format!("tag: {}", self.tags.join(", ")));
        }
        if self.orphans {
            parts.push("orphans".to_string());
        }
        if self.leaves {
            parts.push("leaves".to_string());
        }
        if self.contains.is_some() {
            parts.push("text-match".to_string());
        }
        if self.regex.is_some() {
            parts.push("regex-match".to_string());
        }
        parts.join(", ")
    }

    /// Find the requirements that match every filter.
    pub(super) fn select(&self, directory: &Directory) -> anyhow::Result<Selection> {
        if !self.any() {
            return Ok(Selection::All);
        }
        let outlines: Vec<_> = directory.requirements().collect();
        let uuids = outlines
            .into_par_iter()
            .filter(|outline| self.matches_outline(directory, outline))
            .filter_map(|outline| match self.matches_text(directory, outline) {
                Ok(matches) => matches.then_some(Ok(outline.uuid)),
                Err(error) => Some(Err(error)),
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Selection::Only(uuids))
    }

    /// Whether a requirement matches the filters that don't need its body.
    fn matches_outline(&self, directory: &Directory, outline: &Outline) -> bool {
        // The filter values are lowercase.
        let any = |filter: &[String], values: &[&str]| {
            filter.is_empty()
                || values
                    .iter()
                    .any(|value| filter.contains(&value.to_ascii_lowercase()))
        };
        let tags: Vec<_> = outline.tags.iter().map(String::as_str).collect();

        any(&self.kinds, &[outline.hrid.kind()])
            && any(&self.namespaces, &outline.hrid.namespace())
            && any(&self.tags, &tags)
            && (!self.orphans || outline.parents.is_empty())
            && (!self.leaves || directory.children(outline.uuid).is_empty())
    }

    /// Whether the heading and body of a requirement match the text filters.
    fn matches_text(&self, directory: &Directory, outline: &Outline) -> anyhow::Result<bool> {
        let hrid = outline.hrid.display(directory.config().digits());
        let heading = format!("# {hrid} {}", outline.title);

        if let Some(search) = &self.contains {
            let matches = |text: &str| text.to_ascii_lowercase().contains(search);
            // Reading the body is slow, so try the heading first.
            return Ok(matches(&heading)
                || matches(&format!("{heading}\n\n{}", directory.read(outline)?.body())));
        }
        if let Some(regex) = &self.regex {
            let title = &outline.title;
            let requirement = directory.read(outline)?;
            return Ok(regex.is_match(&format!("{title}\n{heading}\n\n{}", requirement.body())));
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use regex::Regex;

    use super::{
        super::fixtures::{CHILD, LEAF, ROOT, SIBLING, store},
        Filters,
    };

    #[test]
    fn each_filter_selects_the_expected_requirements() {
        let (_tmp, directory) = store();
        let list = |value: &str| vec![value.to_string()];
        let cases = [
            ("none", Filters::default(), vec![ROOT, CHILD, SIBLING, LEAF]),
            (
                "kind",
                Filters {
                    kinds: list("usr"),
                    ..Filters::default()
                },
                vec![LEAF],
            ),
            (
                "namespace",
                Filters {
                    namespaces: list("auth"),
                    ..Filters::default()
                },
                vec![LEAF],
            ),
            (
                "tag",
                Filters {
                    tags: list("core"),
                    ..Filters::default()
                },
                vec![ROOT],
            ),
            (
                "orphans",
                Filters {
                    orphans: true,
                    ..Filters::default()
                },
                vec![ROOT],
            ),
            (
                "leaves",
                Filters {
                    leaves: true,
                    ..Filters::default()
                },
                vec![SIBLING, LEAF],
            ),
            (
                "contains",
                Filters {
                    contains: Some("refines".to_string()),
                    ..Filters::default()
                },
                vec![CHILD, SIBLING, LEAF],
            ),
            (
                "regex",
                Filters {
                    regex: Some(Regex::new("SYS-00[12] ").unwrap()),
                    ..Filters::default()
                },
                vec![ROOT, CHILD],
            ),
            // Different filters must all match; values of one filter are
            // alternatives.
            (
                "combined",
                Filters {
                    kinds: list("sys"),
                    leaves: true,
                    ..Filters::default()
                },
                vec![SIBLING],
            ),
            (
                "alternatives",
                Filters {
                    tags: vec!["core".to_string(), "ui".to_string()],
                    ..Filters::default()
                },
                vec![ROOT, LEAF],
            ),
        ];

        for (name, filters, expected) in cases {
            let selection = filters.select(&directory).unwrap();
            let matched: Vec<_> = directory
                .requirements()
                .filter(|outline| selection.contains(outline))
                .map(|outline| outline.hrid.display(3).to_string())
                .collect();
            assert_eq!(matched, expected, "{name}");
        }
    }
}
