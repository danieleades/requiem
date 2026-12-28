//! Markdown serialization for requirements.
//!
//! A requirement file is a markdown document with a YAML frontmatter block.
//! The frontmatter carries identity and link metadata (`frontmatter`
//! submodule), while the first markdown heading carries the HRID and title
//! (`content` submodule).

use std::{io, path::Path};

use super::write_atomically;
use crate::{
    Requirement,
    domain::{HridError, Outline},
};

mod content;
mod frontmatter;

use content::parse_content;
pub(crate) use content::trim_empty_lines;
use frontmatter::FrontMatter;

/// Parses a requirement from its markdown representation.
///
/// # Errors
///
/// Returns an error if the text is not a valid requirement.
pub fn parse(text: &str) -> Result<Requirement, LoadError> {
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

    let FrontMatter {
        uuid,
        created,
        tags,
        parents,
        extra_fields,
    } = FrontMatter::from_yaml(&rest[..end])?;
    let (hrid, title, body) = parse_content(content)?;

    let outline = Outline {
        uuid,
        hrid,
        title,
        tags,
        created,
        fingerprint: String::new(),
        parents,
    };
    Ok(Requirement::from_parts(outline, body, extra_fields))
}

/// Writes a requirement to a file, creating its directory if needed.
///
/// # Errors
///
/// Returns an error if the file cannot be created or written to.
pub fn save(requirement: &Requirement, path: &Path, digits: usize) -> io::Result<()> {
    let text = to_markdown(requirement, digits)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    write_atomically(path, text.as_bytes())
}

fn to_markdown(requirement: &Requirement, digits: usize) -> Result<String, yaml_serde::Error> {
    let frontmatter =
        frontmatter::to_yaml(requirement.outline(), requirement.extra_fields(), digits)?;
    let hrid = requirement.hrid().display(digits);
    let title = requirement.title();
    let body = match requirement.body() {
        "" => String::new(),
        body => format!("\n{body}\n"),
    };
    Ok(format!("---\n{frontmatter}---\n# {hrid} {title}\n{body}"))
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

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn requirement(title: &str, body: &str) -> Requirement {
        Requirement::new("REQ-001".parse().unwrap(), title.into(), body.into())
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

        let requirement = parse(input).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        assert_eq!(to_markdown(&requirement, 3).unwrap(), input);
    }

    #[test]
    fn line_endings_do_not_change_the_requirement() {
        let unix = "---\n_version: '1'\nuuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53\ncreated: \
                    2025-07-14T07:15:00Z\nnotes: |\n  a\n  b\n--- \n\n# REQ-001 Title\n\nOne\n\n  \
                    Two \n\n";
        let expected = parse(unix).unwrap();
        assert_eq!(expected.body(), "One\n\n  Two ");
        assert_eq!(expected.extra_fields(), "notes: |\n  a\n  b\n");

        for text in [
            unix.replace('\n', "\r\n"),
            unix.trim_end_matches('\n').to_string(),
        ] {
            assert_eq!(parse(&text).unwrap(), expected);
        }
    }

    #[test]
    fn extra_fields_are_kept() {
        let plain = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 The Title
";
        let input = plain.replace("Z\n---", "Z\nowner: '1'\nnotes: |\n  text\n---");

        let requirement = parse(&input).unwrap();
        assert_eq!(
            requirement.fingerprint(),
            parse(plain).unwrap().fingerprint()
        );
        assert_eq!(to_markdown(&requirement, 3).unwrap(), input);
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
        let requirement = parse(input).unwrap();
        assert_eq!(to_markdown(&requirement, 3).unwrap(), input);
    }

    #[test]
    fn markdown_minimal_content() {
        let content = r"---
_version: '1'
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
---
# REQ-001 Just content
";

        let requirement = parse(content).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        assert_eq!(requirement.title(), "Just content");
        assert_eq!(requirement.body(), "");
        assert_eq!(requirement.tags().len(), 0);
        assert_eq!(requirement.outline().parents.len(), 0);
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

        let requirement = parse(content).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        assert_eq!(requirement.title(), "");
        assert_eq!(requirement.body(), "");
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

        let requirement = parse(content).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        assert_eq!(requirement.title(), "Title");
        assert_eq!(requirement.body(), "Line 2\n\nLine 4");
    }

    #[test]
    fn invalid_frontmatter_start() {
        let content = "invalid frontmatter";

        let result = parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn missing_frontmatter_end() {
        let content = r"---
uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53
created: 2025-07-14T07:15:00Z
This should be content but there's no closing ---";

        let result = parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn invalid_yaml() {
        let content = r"---
invalid: yaml: structure:
created: not-a-date
---
# REQ-001 Content";

        let result = parse(content);

        assert!(matches!(result, Err(LoadError::Yaml(_))));
    }

    #[test]
    fn empty_input() {
        let content = "";

        let result = parse(content);

        assert!(result.is_err());
    }

    #[test]
    fn save_overwrite_leaves_single_file() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");

        save(&requirement("First", "first body"), &path, 3).unwrap();

        save(&requirement("Second", "second body"), &path, 3).unwrap();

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
    fn save_preserves_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");
        let requirement = requirement("Title", "");

        // New files get the conventional world-readable mode, not the
        // temp file's owner-only mode.
        save(&requirement, &path, 3).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o644);

        // Overwriting keeps the destination's existing mode.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o664)).unwrap();
        save(&requirement, &path, 3).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o664);
    }

    #[cfg(unix)]
    #[test]
    fn failed_save_preserves_existing_file() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("REQ-001.md");

        save(&requirement("First", "original body"), &path, 3).unwrap();

        // Make the directory read-only so the temp file cannot be created.
        let original_perms = std::fs::metadata(temp_dir.path()).unwrap().permissions();
        std::fs::set_permissions(temp_dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();

        let result = save(&requirement("First", "replacement body"), &path, 3);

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

        let requirement = parse(content).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        assert_eq!(requirement.title(), "Content");
        assert_eq!(
            requirement.body(),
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

        let requirement = parse(content).unwrap();

        assert_eq!(requirement.hrid(), &"REQ-001".parse().unwrap());
        for tag in ["tag with spaces", "tag-with-dashes", "tag_with_underscores"] {
            assert!(requirement.tags().contains(tag), "{tag}");
        }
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

        let result = parse(content);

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

        let result = parse(content);

        assert!(matches!(result, Err(LoadError::Io(_))));
    }

    #[test]
    fn round_trip_preserves_indentation() {
        let body = "Here's a code block:\n\n    fn main() {\n        println!(\"hello\");\n    \
                    }\n\nAnd a list:\n\n- Item 1\n  - Sub item\n- Item 2";
        let requirement = requirement("Code Example", body);

        let text = to_markdown(&requirement, 3).unwrap();
        assert_eq!(parse(&text).unwrap(), requirement);
    }
}
