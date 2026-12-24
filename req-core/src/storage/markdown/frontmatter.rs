//! YAML frontmatter (de)serialization for requirement files.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_yaml::Mapping;
use uuid::Uuid;

use crate::domain::Hrid;

/// The YAML frontmatter block of a serialized requirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FrontMatter {
    pub(super) uuid: Uuid,
    pub(super) created: DateTime<Utc>,
    pub(super) tags: BTreeSet<String>,
    pub(super) parents: Vec<Parent>,
    /// YAML text of the unrecognised top-level fields.
    pub(super) extra_fields: String,
}

/// A parent requirement reference in the serialized format.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Parent {
    pub(super) uuid: Uuid,
    pub(super) fingerprint: String,
    #[serde(
        serialize_with = "hrid_as_string",
        deserialize_with = "hrid_from_string"
    )]
    pub(super) hrid: Hrid,
}

/// Serialize an HRID as a string.
///
/// # Errors
///
/// Returns an error if serialization fails.
pub fn hrid_as_string<S>(hrid: &Hrid, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    // Use default 3-digit formatting for frontmatter serialization
    serializer.serialize_str(&hrid.display(3).to_string())
}

/// Deserialize an HRID from a string.
///
/// # Errors
///
/// Returns an error if the string cannot be parsed as a valid HRID.
pub fn hrid_from_string<'de, D>(deserializer: D) -> Result<Hrid, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Hrid::try_from(s.as_str()).map_err(serde::de::Error::custom)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "_version")]
enum FrontMatterVersion {
    #[serde(rename = "1")]
    V1 {
        uuid: Uuid,
        created: DateTime<Utc>,
        #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
        tags: BTreeSet<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        parents: Vec<Parent>,
        #[serde(flatten, skip_serializing)]
        unknown: Mapping,
    },
}

impl FrontMatter {
    /// Parse the YAML between the frontmatter delimiters.
    pub(super) fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        let FrontMatterVersion::V1 {
            uuid,
            created,
            tags,
            parents,
            unknown,
        } = serde_yaml::from_str(yaml)?;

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
    pub(super) fn to_yaml(&self) -> Result<String, serde_yaml::Error> {
        let mut yaml = serde_yaml::to_string(&FrontMatterVersion::V1 {
            uuid: self.uuid,
            created: self.created,
            tags: self.tags.clone(),
            parents: self.parents.clone(),
            unknown: Mapping::new(),
        })?;
        yaml.push_str(&self.extra_fields);
        Ok(yaml)
    }
}

/// Returns the YAML text of the `unknown` fields.
///
/// The source text is kept where possible, because reserializing can change how
/// other YAML parsers read a value (e.g. `'yes'` becomes `yes`).
fn extra_fields_text(yaml: &str, unknown: &Mapping) -> Result<String, serde_yaml::Error> {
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
    if serde_yaml::from_str::<Mapping>(&text).is_ok_and(|parsed| parsed == *unknown) {
        Ok(text)
    } else {
        serde_yaml::to_string(unknown)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use chrono::TimeZone;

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
        let created = Utc.with_ymd_and_hms(2025, 7, 14, 7, 15, 0).unwrap();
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
        let yaml = frontmatter.to_yaml().unwrap();

        assert_eq!(FrontMatter::from_yaml(&yaml).unwrap(), frontmatter);
    }

    const KNOWN: &str = "_version: '1'\nuuid: 12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53\ncreated: \
                         2025-07-14T07:15:00Z\n";

    fn rewrite(yaml: &str) -> String {
        FrontMatter::from_yaml(yaml).unwrap().to_yaml().unwrap()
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
