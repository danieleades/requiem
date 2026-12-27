//! Markdown serialization for requirements.
//!
//! A requirement file is a markdown document with a YAML frontmatter block.
//! The frontmatter carries identity and link metadata (`frontmatter`
//! submodule), while the first markdown heading carries the HRID and title
//! (`content` submodule).

use std::{
    io::{self, Write},
    path::Path,
};

use super::write_atomically;
use crate::{
    Requirement,
    domain::{
        Hrid, HridError,
        requirement::{Content, Metadata, Parent as DomainParent},
    },
};

mod content;
mod frontmatter;

pub(crate) use content::{parse_content, trim_empty_lines};
use frontmatter::{FrontMatter, Parent};

/// A requirement serialized in markdown format with YAML frontmatter.
#[derive(Debug, Clone)]
pub struct MarkdownRequirement {
    frontmatter: FrontMatter,
    pub(super) hrid: Hrid,
    title: String,
    body: String,
}

impl MarkdownRequirement {
    fn write<W: Write>(&self, writer: &mut W, digits: usize) -> io::Result<()> {
        let frontmatter = self
            .frontmatter
            .to_yaml(digits)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        // Construct the heading with HRID and title
        let heading = format!("# {} {}", self.hrid.display(digits), self.title);

        // Combine frontmatter, heading, and body
        let result = if self.body.is_empty() {
            format!("---\n{frontmatter}---\n{heading}\n")
        } else {
            format!("---\n{frontmatter}---\n{heading}\n\n{}\n", self.body)
        };

        writer.write_all(result.as_bytes())
    }

    /// Parses a requirement from its markdown representation.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a valid requirement.
    pub fn parse(text: &str) -> Result<Self, LoadError> {
        if text.is_empty() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Empty input").into());
        }
        let text = text.replace("\r\n", "\n");

        let (first_line, rest) = text.split_once('\n').unwrap_or((&text, ""));
        if first_line.trim() != "---" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected frontmatter starting with '---'",
            )
            .into());
        }

        // The frontmatter ends at the next '---' line
        let mut end = 0;
        let mut content = "";
        for line in rest.split_inclusive('\n') {
            if line.trim_end() == "---" {
                content = &rest[end + line.len()..];
                break;
            }
            end += line.len();
        }

        let frontmatter = FrontMatter::from_yaml(&rest[..end])?;
        let (hrid, title, body) = parse_content(content)?;

        Ok(Self {
            frontmatter,
            hrid,
            title,
            body,
        })
    }

    /// Writes the requirement to a specific file path.
    ///
    /// Parent directories are created automatically if they don't exist.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be created or written to.
    pub fn save_to_path(&self, file_path: &Path, digits: usize) -> io::Result<()> {
        if let Some(directory) = file_path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        let mut content = Vec::new();
        self.write(&mut content, digits)?;
        write_atomically(file_path, &content)
    }
}

/// Errors that can occur when loading a requirement from markdown.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The requirement file was not found.
    #[error("requirement file not found")]
    NotFound,

    /// An I/O error occurred.
    #[error("failed to read file: {0}")]
    Io(#[from] io::Error),

    /// The YAML frontmatter could not be parsed.
    #[error("invalid YAML frontmatter: {0}")]
    Yaml(#[from] yaml_serde::Error),

    /// The HRID could not be parsed.
    #[error("invalid HRID in title: {0}")]
    Hrid(#[from] HridError),
}

impl From<Requirement> for MarkdownRequirement {
    fn from(req: Requirement) -> Self {
        let Requirement {
            content: Content { title, body, tags },
            metadata:
                Metadata {
                    uuid,
                    hrid,
                    created,
                    parents,
                    extra_fields,
                },
        } = req;

        let frontmatter = FrontMatter {
            uuid,
            created,
            tags,
            parents: parents
                .into_iter()
                .map(|(uuid, DomainParent { hrid, fingerprint })| Parent {
                    uuid,
                    fingerprint,
                    hrid,
                })
                .collect(),
            extra_fields,
        };

        Self {
            frontmatter,
            hrid,
            title,
            body,
        }
    }
}

impl TryFrom<MarkdownRequirement> for Requirement {
    type Error = HridError;

    fn try_from(req: MarkdownRequirement) -> Result<Self, Self::Error> {
        let MarkdownRequirement {
            hrid,
            frontmatter:
                FrontMatter {
                    uuid,
                    created,
                    tags,
                    parents,
                    extra_fields,
                },
            title,
            body,
        } = req;

        let parent_map = parents
            .into_iter()
            .map(|parent| {
                let Parent {
                    uuid,
                    fingerprint,
                    hrid: parent_hrid,
                } = parent;
                Ok((
                    uuid,
                    DomainParent {
                        hrid: parent_hrid,
                        fingerprint,
                    },
                ))
            })
            .collect::<Result<_, Self::Error>>()?;

        Ok(Self {
            content: Content { title, body, tags },
            metadata: Metadata {
                uuid,
                hrid,
                created,
                parents: parent_map,
                extra_fields,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, num::NonZeroUsize};

    use tempfile::TempDir;
    use uuid::Uuid;

    use super::{Parent, *};
    use crate::domain::hrid::KindString;

    fn req_hrid() -> Hrid {
        Hrid::new(
            KindString::new("REQ".to_string()).unwrap(),
            NonZeroUsize::new(1).unwrap(),
        )
    }

    fn create_test_frontmatter() -> FrontMatter {
        let uuid = Uuid::parse_str("12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53").unwrap();
        let created = "2025-07-14T07:15:00Z".parse().unwrap();
        let tags = BTreeSet::from(["tag1".to_string(), "tag2".to_string()]);
        let parents = vec![Parent {
            uuid: Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap(),
            fingerprint: "fingerprint1".to_string(),
            hrid: "REQ-PARENT-001".parse().unwrap(),
        }];
        FrontMatter {
            uuid,
            created,
            tags,
            parents,
            extra_fields: String::new(),
        }
    }

    #[test]
    fn markdown_round_trip() {
        let input = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
tags:
- tag1
- tag2
parents:
- uuid: 550e8400-e29b-41d4-a716-446655440000
  fingerprint: fingerprint1
  hrid: REQ-PARENT-001
---
# REQ-001 The Title

This is a paragraph.
";

        let requirement = MarkdownRequirement::parse(input).unwrap();

        assert_eq!(requirement.hrid, req_hrid());

        let mut bytes: Vec<u8> = vec![];
        requirement.write(&mut bytes, 3).unwrap();

        let actual = String::from_utf8(bytes).unwrap();
        assert_eq!(input, &actual);
    }

    #[test]
    fn line_endings_do_not_change_the_requirement() {
        let unix = "---\n_version: '1'\nuuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53\ncreated: \
                    2025-07-14T07:15:00Z\nnotes: |\n  a\n  b\n--- \n\n# REQ-001 Title\n\nOne\n\n  \
                    Two \n\n";
        let expected = MarkdownRequirement::parse(unix).unwrap();
        assert_eq!(expected.body, "One\n\n  Two ");
        assert_eq!(expected.frontmatter.extra_fields, "notes: |\n  a\n  b\n");

        for text in [
            unix.replace('\n', "\r\n"),
            unix.trim_end_matches('\n').to_string(),
        ] {
            let requirement = MarkdownRequirement::parse(&text).unwrap();
            assert_eq!(requirement.body, expected.body);
            assert_eq!(requirement.title, expected.title);
            assert_eq!(requirement.frontmatter, expected.frontmatter);
        }
    }

    #[test]
    fn extra_fields_survive_the_tree() {
        let plain = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 The Title
";
        let input = plain.replace("Z\n---", "Z\nowner: '1'\nnotes: |\n  text\n---");
        let read = |text: &str| {
            let markdown = MarkdownRequirement::parse(text).unwrap();
            Requirement::try_from(markdown).unwrap()
        };

        let requirement = read(&input);
        assert_eq!(requirement.fingerprint(), read(plain).fingerprint());

        let uuid = requirement.uuid();
        let mut tree = crate::Tree::default();
        tree.insert(requirement).unwrap();

        for requirement in [
            tree.requirement(uuid).unwrap().into_requirement(),
            tree.iter().next().unwrap().into_requirement(),
        ] {
            let mut bytes = vec![];
            MarkdownRequirement::from(requirement)
                .write(&mut bytes, 3)
                .unwrap();
            assert_eq!(String::from_utf8(bytes).unwrap(), input);
        }
    }

    #[test]
    fn indented_dashes_do_not_end_the_frontmatter() {
        let input = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
notes: |
  a
  ---
  b
---
# REQ-001 The Title
";
        let requirement = MarkdownRequirement::parse(input).unwrap();

        let mut bytes = vec![];
        requirement.write(&mut bytes, 3).unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), input);
    }

    #[test]
    fn markdown_minimal_content() {
        let hrid = req_hrid();
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 Just content
";

        let requirement = MarkdownRequirement::parse(content).unwrap();

        assert_eq!(requirement.hrid, hrid);
        assert_eq!(requirement.title, "Just content");
        assert_eq!(requirement.body, "");
        assert_eq!(requirement.frontmatter.tags, BTreeSet::new());
        assert_eq!(requirement.frontmatter.parents, vec![]);
    }

    #[test]
    fn hrid_only_title() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001
";

        let requirement = MarkdownRequirement::parse(content).unwrap();

        assert_eq!(requirement.hrid, req_hrid());
        assert_eq!(requirement.title, "");
        assert_eq!(requirement.body, "");
    }

    #[test]
    fn multiline_content() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 Title

Line 2

Line 4
";

        let requirement = MarkdownRequirement::parse(content).unwrap();

        assert_eq!(requirement.hrid, req_hrid());
        assert_eq!(requirement.title, "Title");
        assert_eq!(requirement.body, "Line 2\n\nLine 4");
    }

    #[test]
    fn invalid_frontmatter_start() {
        let content = "invalid frontmatter";

        let result = MarkdownRequirement::parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn missing_frontmatter_end() {
        let content = r"---
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
This should be content but there's no closing ---";

        let result = MarkdownRequirement::parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn invalid_yaml() {
        let content = r"---
invalid: yaml: structure:
created: not-a-date
---
# REQ-001 Content";

        let result = MarkdownRequirement::parse(content);

        assert!(matches!(result, Err(LoadError::Yaml(_))));
    }

    #[test]
    fn empty_input() {
        let content = "";

        let result = MarkdownRequirement::parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn write_success() {
        let frontmatter = create_test_frontmatter();
        let requirement = MarkdownRequirement {
            frontmatter,
            hrid: req_hrid(),
            title: "Test content".to_string(),
            body: String::new(),
        };

        let mut buffer = Vec::new();
        let result = requirement.write(&mut buffer, 3);

        assert!(result.is_ok());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("---"));
        assert!(output.contains("# REQ-001 Test content"));
        // The frontmatter should not have an hrid field at the top level
        // (though parent entries still contain hrid fields)
        let lines: Vec<&str> = output.lines().collect();
        let frontmatter_end = lines
            .iter()
            .skip(1)
            .position(|l| l.trim() == "---")
            .unwrap()
            + 1;
        let frontmatter_lines = &lines[1..frontmatter_end];
        let has_top_level_hrid = frontmatter_lines
            .iter()
            .any(|line| line.starts_with("hrid:") && !line.contains("  "));
        assert!(
            !has_top_level_hrid,
            "Frontmatter should not have top-level hrid field"
        );
    }

    #[test]
    fn save_to_path_overwrite_leaves_single_file() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");

        let mut requirement = MarkdownRequirement {
            frontmatter: create_test_frontmatter(),
            hrid: req_hrid(),
            title: "First".to_string(),
            body: "first body".to_string(),
        };
        requirement.save_to_path(&path, 3).unwrap();

        requirement.body = "second body".to_string();
        requirement.save_to_path(&path, 3).unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("second body"));

        // The atomic write must not leave temporary files behind.
        let entries: Vec<_> = std::fs::read_dir(temp_dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("REQ-001.md")]);
    }

    #[cfg(unix)]
    #[test]
    fn save_to_path_preserves_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");
        let requirement = MarkdownRequirement {
            frontmatter: create_test_frontmatter(),
            hrid: req_hrid(),
            title: "Title".to_string(),
            body: String::new(),
        };

        // New files get the conventional world-readable mode, not the
        // temp file's owner-only mode.
        requirement.save_to_path(&path, 3).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o644);

        // Overwriting keeps the destination's existing mode.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o664)).unwrap();
        requirement.save_to_path(&path, 3).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o664);
    }

    #[cfg(unix)]
    #[test]
    fn failed_save_preserves_existing_file() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");

        let mut requirement = MarkdownRequirement {
            frontmatter: create_test_frontmatter(),
            hrid: req_hrid(),
            title: "First".to_string(),
            body: "original body".to_string(),
        };
        requirement.save_to_path(&path, 3).unwrap();

        // Make the directory read-only so the temp file cannot be created.
        let original_perms = std::fs::metadata(temp_dir.path()).unwrap().permissions();
        std::fs::set_permissions(temp_dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();

        requirement.body = "replacement body".to_string();
        let result = requirement.save_to_path(&path, 3);

        std::fs::set_permissions(temp_dir.path(), original_perms).unwrap();

        assert!(result.is_err());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("original body"));
    }

    #[test]
    fn content_with_triple_dashes() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 Content

This content has --- in it
And more --- here
";

        let requirement = MarkdownRequirement::parse(content).unwrap();

        assert_eq!(requirement.hrid, req_hrid());
        assert_eq!(requirement.title, "Content");
        assert_eq!(
            requirement.body,
            "This content has --- in it\nAnd more --- here"
        );
    }

    #[test]
    fn frontmatter_with_special_characters() {
        let content = r#"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
tags:
- "tag with spaces"
- "tag-with-dashes"
- "tag_with_underscores"
---
# REQ-001 Content here
"#;

        let requirement = MarkdownRequirement::parse(content).unwrap();

        assert_eq!(requirement.hrid, req_hrid());
        assert!(requirement.frontmatter.tags.contains("tag with spaces"));
        assert!(requirement.frontmatter.tags.contains("tag-with-dashes"));
        assert!(
            requirement
                .frontmatter
                .tags
                .contains("tag_with_underscores")
        );
    }

    #[test]
    fn missing_hrid_in_title() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# Just a title without HRID
";

        let result = MarkdownRequirement::parse(content);

        assert!(matches!(result, Err(LoadError::Hrid(_))));
    }

    #[test]
    fn no_heading_in_content() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
Just plain text without a heading
";

        let result = MarkdownRequirement::parse(content);

        assert!(matches!(result, Err(LoadError::Io(_))));
    }

    #[test]
    fn round_trip_preserves_indentation() {
        let frontmatter = create_test_frontmatter();
        let title = "Code Example".to_string();
        let body = "Here's a code block:\n\n    fn main() {\n        println!(\"hello\");\n    \
                    }\n\nAnd a list:\n\n- Item 1\n  - Sub item\n- Item 2"
            .to_string();

        let requirement = MarkdownRequirement {
            frontmatter,
            hrid: req_hrid(),
            title,
            body: body.clone(),
        };

        let mut bytes = Vec::new();
        requirement.write(&mut bytes, 3).unwrap();
        let loaded = MarkdownRequirement::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();

        // Verify indentation is preserved
        assert_eq!(loaded.body, body);
    }
}
