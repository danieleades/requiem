//! Repository configuration: HRID formatting, allowed kinds, and per-kind
//! metadata.

use std::collections::HashMap;

/// Configuration for requirements management.
///
/// This struct holds settings that control how requirements are managed,
/// including HRID formatting, directory structure modes, and validation rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The kinds of requirements that are allowed.
    ///
    /// This is the first component of the HRID.
    /// For example, 'USR' or 'SYS'.
    ///
    /// If this is empty, all kinds are allowed.
    allowed_kinds: Vec<String>,

    /// Optional metadata describing requirement kinds.
    ///
    /// Keyed by the KIND identifier (e.g., "USR").
    kind_metadata: HashMap<String, KindMetadata>,

    /// The number of digits in the HRID.
    ///
    /// Digits are padded to this width with leading zeros.
    ///
    /// This is the second component of the HRID.
    /// For example, '001' (3 digits) or '0001' (4 digits).
    digits: usize,

    /// Whether subfolder paths contribute to the namespace of requirements.
    ///
    /// When `false` (default): The full HRID is encoded in the filename.
    ///   Example: `system/auth/REQ-001.md` -> HRID is parsed as `REQ-001`
    ///   Example: `custom/system-auth-REQ-001.md` -> HRID is
    /// `system-auth-REQ-001`
    ///
    /// When `true`: Subfolders encode the namespace, filename contains KIND-ID.
    ///   Example: `system/auth/REQ-001.md` -> HRID is `system-auth-REQ-001`
    ///   Example: `system/auth/USR/001.md` -> HRID is `system-auth-USR-001`
    ///   (The format is inferred: numeric filename means KIND in parent folder)
    subfolders_are_namespaces: bool,

    /// Whether to cache requirement outlines.
    cache: bool,
}

/// The number of digits is out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("digits must be from 1 to 9, not {0}")]
pub struct InvalidDigits(pub usize);

impl Default for Config {
    fn default() -> Self {
        Self {
            allowed_kinds: Vec::new(),
            kind_metadata: HashMap::new(),
            digits: 3,
            subfolders_are_namespaces: false,
            cache: false,
        }
    }
}

impl Config {
    /// Returns the number of digits for padding HRID IDs.
    #[must_use]
    pub const fn digits(&self) -> usize {
        self.digits
    }

    /// Returns the allowed kinds, if configured.
    #[must_use]
    pub fn allowed_kinds(&self) -> &[String] {
        &self.allowed_kinds
    }

    /// Returns the metadata for all configured kinds.
    #[must_use]
    #[allow(clippy::missing_const_for_fn)]
    pub fn kind_metadata(&self) -> &HashMap<String, KindMetadata> {
        &self.kind_metadata
    }

    /// Returns metadata for a specific kind, if present.
    #[must_use]
    #[allow(clippy::missing_const_for_fn)]
    pub fn metadata_for_kind(&self, kind: &str) -> Option<&KindMetadata> {
        self.kind_metadata.get(kind)
    }

    /// Checks if a kind is allowed by the configuration.
    ///
    /// If `allowed_kinds` is empty, all kinds are allowed.
    /// Otherwise, the kind must be in the allowed list.
    #[must_use]
    pub fn is_kind_allowed(&self, kind: &str) -> bool {
        self.allowed_kinds.is_empty() || self.allowed_kinds.iter().any(|k| k == kind)
    }

    /// Whether subfolder paths contribute to the namespace of requirements.
    #[must_use]
    pub const fn subfolders_are_namespaces(&self) -> bool {
        self.subfolders_are_namespaces
    }

    /// Whether to cache requirement outlines.
    #[must_use]
    pub const fn cache(&self) -> bool {
        self.cache
    }

    /// Sets the number of digits for padding HRID IDs.
    ///
    /// # Errors
    ///
    /// Returns an error if the number is not from 1 to 9.
    pub fn set_digits(&mut self, digits: usize) -> Result<(), InvalidDigits> {
        if !(1..=9).contains(&digits) {
            return Err(InvalidDigits(digits));
        }
        self.digits = digits;
        Ok(())
    }

    /// Sets the `subfolders_are_namespaces` configuration option.
    pub const fn set_subfolders_are_namespaces(&mut self, value: bool) {
        self.subfolders_are_namespaces = value;
    }

    /// Sets whether to cache requirement outlines.
    pub const fn set_cache(&mut self, value: bool) {
        self.cache = value;
    }

    /// Adds a kind to the allowed kinds list.
    ///
    /// If the kind already exists, it is not added again.
    /// Kinds are normalized to uppercase before adding.
    ///
    /// Returns `true` if the kind was added, `false` if it already existed.
    pub fn add_kind(&mut self, kind: &str) -> bool {
        let kind = kind.to_uppercase();
        if self.allowed_kinds.contains(&kind) {
            false
        } else {
            self.allowed_kinds.push(kind);
            true
        }
    }

    /// Removes a kind from the allowed kinds list.
    ///
    /// Kinds are normalized to uppercase before removal.
    ///
    /// Returns `true` if the kind was removed, `false` if it didn't exist.
    pub fn remove_kind(&mut self, kind: &str) -> bool {
        let kind = kind.to_uppercase();
        if let Some(pos) = self.allowed_kinds.iter().position(|k| k == &kind) {
            self.allowed_kinds.remove(pos);
            self.kind_metadata.remove(&kind);
            true
        } else {
            false
        }
    }

    /// Sets or clears a description for a kind (stored uppercase).
    ///
    /// An empty or `None` description removes existing metadata.
    pub fn set_kind_description(&mut self, kind: &str, description: Option<String>) {
        let key = kind.to_uppercase();
        let description = description
            .and_then(|d| {
                let trimmed = d.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            })
            .map(Some);

        match description {
            Some(description) => {
                // Ensure the kind is explicitly allowed when attaching
                // metadata.
                self.add_kind(&key);
                self.kind_metadata.insert(key, KindMetadata { description });
            }
            None => {
                self.kind_metadata.remove(&key);
            }
        }
    }
}

/// Metadata describing a requirement kind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KindMetadata {
    /// Human-readable description of the kind's purpose.
    pub description: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_must_be_from_1_to_9() {
        let mut config = Config::default();
        for digits in [0, 10] {
            assert_eq!(config.set_digits(digits), Err(InvalidDigits(digits)));
        }
        assert_eq!(config, Config::default());
        for digits in [1, 9] {
            config.set_digits(digits).unwrap();
            assert_eq!(config.digits(), digits);
        }
    }

    #[test]
    fn set_kind_description_adds_and_removes_metadata() {
        let mut config = Config::default();
        config.add_kind("usr");

        config.set_kind_description("usr", Some("User stories".into()));
        assert_eq!(
            config
                .metadata_for_kind("USR")
                .and_then(|m| m.description.as_deref()),
            Some("User stories")
        );

        config.set_kind_description("USR", Some("Refined".into()));
        assert_eq!(
            config
                .metadata_for_kind("USR")
                .and_then(|m| m.description.as_deref()),
            Some("Refined")
        );

        config.set_kind_description("usr", Some("   ".into()));
        assert!(config.metadata_for_kind("USR").is_none());
    }
}
