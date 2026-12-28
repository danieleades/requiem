//! Filtering of list entries.

use anyhow::Context;
use regex::Regex;

use super::{List, entry::Entry};

/// Compiled filters derived from the command-line arguments.
#[derive(Debug, Clone)]
pub(super) struct Filters {
    pub(super) kinds: Vec<String>,
    pub(super) namespaces: Vec<String>,
    pub(super) tags: Vec<String>,
    pub(super) orphans: bool,
    pub(super) leaves: bool,
    pub(super) contains: Option<String>,
    pub(super) regex: Option<Regex>,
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

    pub(super) const fn need_content(&self) -> bool {
        self.contains.is_some() || self.regex.is_some()
    }

    pub(super) fn matches(&self, entry: &Entry) -> bool {
        if !self.kinds.is_empty() {
            let kind = entry.hrid.kind().to_ascii_lowercase();
            if !self.kinds.iter().any(|k| k == &kind) {
                return false;
            }
        }

        if !self.namespaces.is_empty() {
            let namespace: Vec<String> = entry
                .hrid
                .namespace()
                .into_iter()
                .map(str::to_ascii_lowercase)
                .collect();
            if !self
                .namespaces
                .iter()
                .any(|ns| namespace.iter().any(|segment| segment == ns))
            {
                return false;
            }
        }

        if !self.tags.is_empty() {
            let tag_set: Vec<String> = entry
                .tags
                .iter()
                .map(String::as_str)
                .map(str::to_ascii_lowercase)
                .collect();
            if !self
                .tags
                .iter()
                .any(|tag| tag_set.iter().any(|entry_tag| entry_tag == tag))
            {
                return false;
            }
        }

        if self.orphans && !entry.parents.is_empty() {
            return false;
        }

        if self.leaves && !entry.children.is_empty() {
            return false;
        }

        if let Some(search) = &self.contains {
            let title = entry.title.to_ascii_lowercase();
            if title.contains(search) {
                // already matched
            } else if !entry.content.to_ascii_lowercase().contains(search) {
                return false;
            }
        }

        if let Some(regex) = &self.regex {
            let haystack = format!("{}\n{}", entry.title, entry.content);
            if !regex.is_match(&haystack) {
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use regex::Regex;

    use super::{
        super::fixtures::{CHILD, LEAF, ROOT, SIBLING, entries, no_filters},
        Filters,
    };

    #[test]
    fn each_filter_selects_the_expected_entries() {
        let entries = entries();
        let list = |value: &str| vec![value.to_string()];
        let cases = [
            ("none", no_filters(), vec![ROOT, CHILD, SIBLING, LEAF]),
            (
                "kind",
                Filters {
                    kinds: list("usr"),
                    ..no_filters()
                },
                vec![LEAF],
            ),
            (
                "namespace",
                Filters {
                    namespaces: list("auth"),
                    ..no_filters()
                },
                vec![LEAF],
            ),
            (
                "tag",
                Filters {
                    tags: list("core"),
                    ..no_filters()
                },
                vec![ROOT],
            ),
            (
                "orphans",
                Filters {
                    orphans: true,
                    ..no_filters()
                },
                vec![ROOT],
            ),
            (
                "leaves",
                Filters {
                    leaves: true,
                    ..no_filters()
                },
                vec![SIBLING, LEAF],
            ),
            (
                "contains",
                Filters {
                    contains: Some("refines".to_string()),
                    ..no_filters()
                },
                vec![CHILD, SIBLING, LEAF],
            ),
            (
                "regex",
                Filters {
                    regex: Some(Regex::new("SYS-00[12] ").unwrap()),
                    ..no_filters()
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
                    ..no_filters()
                },
                vec![SIBLING],
            ),
            (
                "alternatives",
                Filters {
                    tags: vec!["core".to_string(), "ui".to_string()],
                    ..no_filters()
                },
                vec![ROOT, LEAF],
            ),
        ];

        for (name, filters, expected) in cases {
            let matched: Vec<_> = (0..entries.len())
                .filter(|&index| filters.matches(&entries[index]))
                .collect();
            assert_eq!(matched, expected, "{name}");
        }
    }
}
