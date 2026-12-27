//! YAML frontmatter (de)serialization for requirement files.

use std::collections::BTreeSet;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yaml_serde::Mapping;

use crate::domain::Hrid;

/// The YAML frontmatter block of a serialized requirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FrontMatter {
    pub(super) uuid: Uuid,
    pub(super) created: Timestamp,
    pub(super) tags: BTreeSet<String>,
    pub(super) parents: Vec<Parent>,
    /// YAML text of the unrecognised top-level fields.
    pub(super) extra_fields: String,
}

/// A parent requirement reference in the serialized format.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(super) struct Parent {
    pub(super) uuid: Uuid,
    pub(super) fingerprint: String,
    #[serde(deserialize_with = "hrid_from_string")]
    pub(super) hrid: Hrid,
}

fn hrid_from_string<'de, D>(deserializer: D) -> Result<Hrid, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Hrid::try_from(s.as_str()).map_err(serde::de::Error::custom)
}

/// The YAML that can be read.
#[derive(Debug, Deserialize)]
#[serde(tag = "_version")]
enum ReadFrontMatter {
    #[serde(rename = "1")]
    V1 {
        uuid: Uuid,
        created: Timestamp,
        #[serde(default)]
        tags: BTreeSet<String>,
        #[serde(default)]
        parents: Vec<Parent>,
        #[serde(flatten)]
        unknown: Mapping,
    },
}

/// The YAML that is written, except for the unrecognised fields.
#[derive(Debug, Serialize)]
#[serde(tag = "_version")]
enum WriteFrontMatter<'a> {
    #[serde(rename = "1")]
    V1 {
        uuid: Uuid,
        created: Timestamp,
        #[serde(skip_serializing_if = "BTreeSet::is_empty")]
        tags: &'a BTreeSet<String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        parents: Vec<WriteParent<'a>>,
    },
}

#[derive(Debug, Serialize)]
struct WriteParent<'a> {
    uuid: Uuid,
    fingerprint: &'a str,
    hrid: String,
}

impl FrontMatter {
    /// Parse the YAML between the frontmatter delimiters.
    pub(super) fn from_yaml(yaml: &str) -> Result<Self, yaml_serde::Error> {
        let ReadFrontMatter::V1 {
            uuid,
            created,
            tags,
            parents,
            unknown,
        } = yaml_serde::from_str(yaml)?;

        let extra_fields = if unknown.is_empty() {
            String::new()
        } else {
            extra_fields_text(yaml, &unknown)?
        };

        Ok(Self {
            uuid,
            created,
            tags,
            parents,
            extra_fields,
        })
    }

    /// Serialize to YAML, with the unrecognised fields last.
    pub(super) fn to_yaml(&self, digits: usize) -> Result<String, yaml_serde::Error> {
        let parents = self
            .parents
            .iter()
            .map(|parent| WriteParent {
                uuid: parent.uuid,
                fingerprint: &parent.fingerprint,
                hrid: parent.hrid.display(digits).to_string(),
            })
            .collect();
        let mut yaml = yaml_serde::to_string(&WriteFrontMatter::V1 {
            uuid: self.uuid,
            created: self.created,
            tags: &self.tags,
            parents,
        })?;
        yaml.push_str(&self.extra_fields);
        Ok(yaml)
    }
}

/// Returns the YAML text of the `unknown` fields.
///
/// The source text is kept where possible, because reserializing can change how
/// other YAML parsers read a value (e.g. `'yes'` becomes `yes`).
fn extra_fields_text(yaml: &str, unknown: &Mapping) -> Result<String, yaml_serde::Error> {
    let mut text = String::new();
    let mut keep = false;
    for line in yaml.lines().filter(|line| !line.starts_with('#')) {
        // Other lines continue the field above.
        if !line.is_empty() && !line.starts_with([' ', '-', ']', '}']) {
            let key = line.split(':').next().unwrap_or_default().trim_end();
            keep = !matches!(key, "_version" | "uuid" | "created" | "tags" | "parents");
        }
        if keep {
            text.push_str(line);
            text.push('\n');
        }
    }

    // Splitting by line is wrong for unusual layouts, such as a flow mapping.
    if yaml_serde::from_str::<Mapping>(&text).is_ok_and(|parsed| parsed == *unknown) {
        Ok(text)
    } else {
        yaml_serde::to_string(unknown)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;
    use crate::domain::hrid::KindString;

    fn req_hrid() -> Hrid {
        Hrid::new(
            KindString::new("REQ".to_string()).unwrap(),
            NonZeroUsize::new(1).unwrap(),
        )
    }

    #[test]
    fn yaml_round_trip() {
        let uuid = Uuid::parse_str("12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53").unwrap();
        let created = "2025-07-14T07:15:00Z".parse().unwrap();
        let tags = BTreeSet::from(["tag1".to_owned()]);
        let parents = vec![Parent {
            uuid: Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap(),
            fingerprint: "fp1".to_string(),
            hrid: req_hrid(),
        }];

        let frontmatter = FrontMatter {
            uuid,
            created,
            tags,
            parents,
            extra_fields: "owner: alice\n".to_string(),
        };
        let yaml = frontmatter.to_yaml(3).unwrap();

        assert_eq!(FrontMatter::from_yaml(&yaml).unwrap(), frontmatter);
    }

    const KNOWN: &str = "_version: '1'\nuuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53\ncreated: \
                         2025-07-14T07:15:00Z\n";

    fn rewrite(yaml: &str) -> String {
        FrontMatter::from_yaml(yaml).unwrap().to_yaml(3).unwrap()
    }

    #[test]
    fn no_extra_fields() {
        assert_eq!(FrontMatter::from_yaml(KNOWN).unwrap().extra_fields, "");
        assert_eq!(rewrite(KNOWN), KNOWN);
    }

    #[test]
    fn extra_fields_keep_their_text() {
        let yaml = format!(
            "{KNOWN}{}",
            r#"zebra: '1'
number: 1
version: 1.10
confirmed: 'yes'
due: '2025-01-01'
empty:
myst:
  html_meta:
    keywords: [a, 'b']  # comment
reviewers:
- alice
- name: bob
flow: [
  1,
]
quoted: "a\n---\nb"
folded: >-
  one
  two
literal: |+
  # text

  uuid: text

"#
        );
        assert_eq!(rewrite(&yaml), yaml);
    }

    #[test]
    fn extra_fields_move_after_known_fields() {
        let yaml = format!("b: 1\n# comment\n{KNOWN}a: 2\ntags:\n- t\n");
        assert_eq!(rewrite(&yaml), format!("{KNOWN}tags:\n- t\nb: 1\na: 2\n"));
    }

    #[test]
    fn extra_fields_survive_unusual_layouts() {
        let flow = "{_version: '1', uuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53, created: \
                    2025-07-14T07:15:00Z, owner: 'alice', count: '1'}\n";
        assert_eq!(rewrite(flow), format!("{KNOWN}owner: alice\ncount: '1'\n"));

        let quoted_key = format!("{KNOWN}\"tags\": [t]\nowner: alice\n");
        assert_eq!(
            rewrite(&quoted_key),
            format!("{KNOWN}tags:\n- t\nowner: alice\n")
        );

        let alias = format!("{KNOWN}tags: &t [a]\nlabels: *t\n");
        assert_eq!(
            rewrite(&alias),
            format!("{KNOWN}tags:\n- a\nlabels:\n- a\n")
        );

        let unindented = format!("{KNOWN}note: \"one\ntags: two\"\n");
        assert_eq!(
            rewrite(&unindented),
            format!("{KNOWN}note: 'one tags: two'\n")
        );
    }

    #[test]
    fn parent_creation() {
        let uuid = Uuid::parse_str("12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53").unwrap();
        let fingerprint = "test-fingerprint".to_string();
        let hrid = req_hrid();

        let parent = Parent {
            uuid,
            fingerprint: fingerprint.clone(),
            hrid: hrid.clone(),
        };

        assert_eq!(parent.uuid, uuid);
        assert_eq!(parent.fingerprint, fingerprint);
        assert_eq!(parent.hrid, hrid);
    }
}
