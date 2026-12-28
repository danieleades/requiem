//! Reading and writing `.req/config.toml`.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::write_atomically;
use crate::domain::{Config, InvalidDigits};

/// The path of the configuration file in a store.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(".req/config.toml")
}

/// Errors that can occur when reading or writing the configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file exists but could not be read.
    #[error("Failed to read config file {}: {error}", .path.display())]
    Read {
        /// The path of the config file.
        path: PathBuf,
        /// The underlying error.
        error: io::Error,
    },

    /// The file is not a valid configuration.
    #[error("Failed to parse config file {}: {error}", .path.display())]
    Parse {
        /// The path of the config file.
        path: PathBuf,
        /// The underlying error.
        error: Box<toml::de::Error>,
    },

    /// The file could not be written.
    #[error("Failed to write config file {}: {error}", .path.display())]
    Write {
        /// The path of the config file.
        path: PathBuf,
        /// The underlying error.
        error: io::Error,
    },
}

/// Load the configuration of the store at `root`, or the defaults if it has
/// none.
///
/// # Errors
///
/// Returns an error if the file exists but cannot be read or is invalid. Using
/// the defaults then could reinterpret the whole store.
pub fn load_config(root: &Path) -> Result<Config, ConfigError> {
    let path = config_path(root);
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => return Err(ConfigError::Read { path, error }),
    };
    parse(&content).map_err(|error| ConfigError::Parse {
        path,
        error: Box::new(error),
    })
}

fn parse(content: &str) -> Result<Config, toml::de::Error> {
    Config::try_from(toml::from_str::<Versions>(content)?).map_err(serde::de::Error::custom)
}

/// Save the configuration of the store at `root`, creating `.req` if needed.
///
/// # Errors
///
/// Returns an error if the root doesn't exist or the file cannot be written.
pub fn save_config(root: &Path, config: &Config) -> Result<(), ConfigError> {
    let path = config_path(root);
    write(root, &path, config).map_err(|error| ConfigError::Write { path, error })
}

fn write(root: &Path, path: &Path, config: &Config) -> io::Result<()> {
    let content = toml::to_string_pretty(&Versions::from(config)).map_err(io::Error::other)?;
    let directory = root.join(".req");
    if !directory.exists() {
        std::fs::create_dir(directory)?;
    }
    write_atomically(path, content.as_bytes())
}

/// The serialized versions of the configuration.
/// This allows for future changes to the configuration format and to the domain
/// type without breaking compatibility.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "_version")]
enum Versions {
    #[serde(rename = "1")]
    V1 {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        allowed_kinds: Vec<AllowedKindEntry>,

        /// The number of digits in the HRID.
        ///
        /// Digits are padded to this width with leading zeros.
        ///
        /// This is the second component of the HRID.
        /// For example, '001' (3 digits) or '0001' (4 digits).
        #[serde(default = "default_digits")]
        digits: usize,

        /// Deprecated: This field is no longer used but kept for backward
        /// compatibility
        #[serde(default, skip_serializing)]
        allow_invalid: bool,

        #[serde(default)]
        subfolders_are_namespaces: bool,

        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        cache: bool,
    },
}

impl TryFrom<Versions> for Config {
    type Error = InvalidDigits;

    fn try_from(versions: Versions) -> Result<Self, Self::Error> {
        let Versions::V1 {
            allowed_kinds,
            digits,
            allow_invalid: _,
            subfolders_are_namespaces,
            cache,
        } = versions;

        let mut config = Self::default();
        config.set_digits(digits)?;
        config.set_subfolders_are_namespaces(subfolders_are_namespaces);
        config.set_cache(cache);
        for entry in allowed_kinds {
            match entry {
                AllowedKindEntry::Simple(kind) => {
                    config.add_kind(&kind);
                }
                AllowedKindEntry::Detailed { kind, description } => {
                    config.add_kind(&kind);
                    config.set_kind_description(&kind, description);
                }
            }
        }
        Ok(config)
    }
}

impl From<&Config> for Versions {
    fn from(config: &Config) -> Self {
        let serialized_kinds = config
            .allowed_kinds()
            .iter()
            .map(|kind| {
                config.metadata_for_kind(kind).map_or_else(
                    || AllowedKindEntry::Simple(kind.clone()),
                    |meta| AllowedKindEntry::Detailed {
                        kind: kind.clone(),
                        description: meta.description.clone(),
                    },
                )
            })
            .collect();

        Self::V1 {
            allowed_kinds: serialized_kinds,
            digits: config.digits(),
            allow_invalid: false, // No longer used
            subfolders_are_namespaces: config.subfolders_are_namespaces(),
            cache: config.cache(),
        }
    }
}

/// Serialization helper for allowed kinds that supports either bare strings or
/// inline tables with metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum AllowedKindEntry {
    /// A bare kind identifier, e.g. "USR".
    Simple(String),
    /// A kind identifier with optional metadata fields.
    Detailed {
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
}

fn default_digits() -> usize {
    Config::default().digits()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store with the given configuration file.
    fn store(content: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join(".req")).unwrap();
        std::fs::write(config_path(tmp.path()), content).unwrap();
        tmp
    }

    #[test]
    fn load_reads_valid_file() {
        let tmp = store(
            r#"_version = "1"
allowed_kinds = ["USR", "SYS"]
digits = 4
subfolders_are_namespaces = true
"#,
        );

        let config = load_config(tmp.path()).unwrap();

        assert_eq!(
            config.allowed_kinds(),
            &["USR".to_string(), "SYS".to_string()]
        );
        assert_eq!(config.digits(), 4);
        assert!(config.subfolders_are_namespaces());
    }

    #[test]
    fn missing_file_gives_the_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load_config(tmp.path()).unwrap(), Config::default());
    }

    #[test]
    fn unusable_file_is_an_error() {
        let tmp = store("_version = \"1\"\ndigits = \"three\"\n");
        let error = load_config(tmp.path()).unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }));

        let path = config_path(tmp.path());
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let error = load_config(tmp.path()).unwrap_err();
        assert!(matches!(error, ConfigError::Read { .. }));
    }

    #[test]
    fn digits_out_of_range_are_an_error() {
        let tmp = store("_version = \"1\"\ndigits = 20\n");
        let error = load_config(tmp.path()).unwrap_err().to_string();
        assert!(
            error.contains("digits must be from 1 to 9, not 20"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn unreachable_file_is_not_treated_as_missing() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(".req"), "not a directory").unwrap();
        let error = load_config(tmp.path()).unwrap_err();
        assert!(matches!(error, ConfigError::Read { .. }));
    }

    #[test]
    fn load_normalizes_kind_case() {
        let config = parse(
            r#"_version = "1"
allowed_kinds = ["usr", { kind = "sys", description = "System" }]
"#,
        )
        .unwrap();

        assert_eq!(
            config.allowed_kinds(),
            &["USR".to_string(), "SYS".to_string()]
        );
        assert!(config.is_kind_allowed("USR"));
        assert_eq!(
            config
                .kind_metadata()
                .get("SYS")
                .and_then(|meta| meta.description.as_deref()),
            Some("System")
        );
    }

    #[test]
    fn save_load_round_trip() {
        let tmp = tempfile::tempdir().unwrap();

        let mut config = Config::default();
        config.add_kind("USR");
        config.set_subfolders_are_namespaces(true);
        save_config(tmp.path(), &config).unwrap();

        let loaded = load_config(tmp.path()).unwrap();
        assert_eq!(loaded, config);

        // The atomic write must not leave temporary files behind.
        let entries: Vec<_> = std::fs::read_dir(tmp.path().join(".req"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("config.toml")]);
    }

    #[test]
    fn load_kinds_with_metadata() {
        let config = parse(
            r#"_version = "1"
allowed_kinds = [
  { kind = "USR", description = "User-facing change" },
  "SYS"
]
"#,
        )
        .unwrap();

        assert_eq!(
            config.allowed_kinds(),
            &["USR".to_string(), "SYS".to_string()]
        );

        let usr = config.kind_metadata().get("USR").unwrap();
        assert_eq!(usr.description.as_deref(), Some("User-facing change"));

        assert!(config.kind_metadata().get("SYS").is_none());
    }

    #[test]
    fn serialize_round_trip_preserves_kind_metadata() {
        let mut config = Config::default();
        config.add_kind("usr");
        config.set_kind_description("usr", Some("User stories".into()));
        config.set_kind_description("doc", Some("Documentation".into()));

        let toml = toml::to_string(&Versions::from(&config)).unwrap();
        let round_tripped = parse(&toml).unwrap();

        assert_eq!(
            round_tripped.allowed_kinds(),
            &["USR".to_string(), "DOC".to_string()]
        );
        assert_eq!(
            round_tripped
                .metadata_for_kind("USR")
                .and_then(|m| m.description.as_deref()),
            Some("User stories")
        );
        assert_eq!(
            round_tripped
                .metadata_for_kind("DOC")
                .and_then(|m| m.description.as_deref()),
            Some("Documentation")
        );
    }

    #[test]
    fn empty_file_returns_default() {
        // Tests that deserialising an empty file returns the default
        // configuration.
        let expected = Config::default();
        let actual = parse(r#"_version = "1""#).unwrap();
        assert_eq!(actual, expected);
    }
}
