//! Opening a directory and loading requirements from disk.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fmt, io,
    path::{Path, PathBuf},
};

use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use walkdir::WalkDir;
use yaml_serde::Mapping;

use super::{Directory, DisallowedKind, DuplicateRequirement, UnparseableFile, integrity};
use crate::{
    Requirement,
    domain::{Config, Hrid, Tree, TreeInsertError},
    storage::{ConfigError, LoadError, MarkdownRequirement, construct_path_from_hrid, load_config},
};

/// Error type for directory loading operations.
#[derive(Debug, thiserror::Error)]
pub enum DirectoryLoadError {
    /// One or more requirement files could not be parsed.
    UnparseableFiles(Vec<UnparseableFile>),

    /// A requirement has a duplicate UUID or HRID.
    Duplicate {
        /// The underlying tree insertion error
        error: crate::domain::TreeInsertError,
        /// The path of the file being inserted when the error occurred
        path: PathBuf,
    },

    /// One or more requirements have kinds that are not in the allowed list.
    DisallowedKinds {
        /// The files with disallowed kinds
        files: Vec<(PathBuf, String)>,
        /// The list of allowed kinds
        allowed_kinds: Vec<String>,
    },

    /// The parent links form one or more cycles.
    ParentCycles {
        /// Each cycle as a closed path of HRIDs, following child to parent
        /// links (e.g. `[USR-001, SYS-002, USR-001]`).
        cycles: Vec<Vec<Hrid>>,
        /// The number of digits to use when displaying HRIDs.
        digits: usize,
    },

    /// The `.req/config.toml` file exists but could not be read or parsed.
    InvalidConfig(ConfigError),

    /// The requirements directory could not be traversed.
    Walk(#[from] walkdir::Error),
}

impl fmt::Display for DirectoryLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnparseableFiles(files) => {
                write!(f, "Failed to load requirements:")?;
                for (i, UnparseableFile { path, error, .. }) in files.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "\n  {} ({})", path.display(), error)?;
                }
                Ok(())
            }
            Self::Duplicate { error, path } => {
                write!(f, "Failed to load {}: {}", path.display(), error)
            }
            Self::DisallowedKinds {
                files,
                allowed_kinds,
            } => {
                write!(f, "Requirements with disallowed kinds found: ")?;
                for (i, (path, kind)) in files.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{} (kind: {})", path.display(), kind)?;
                }
                write!(f, ". Allowed kinds: ")?;
                if allowed_kinds.is_empty() {
                    write!(f, "none configured")?;
                } else {
                    write!(f, "{}", allowed_kinds.join(", "))?;
                }
                Ok(())
            }
            Self::ParentCycles { cycles, digits } => {
                write!(f, "Requirement parent links form a cycle:")?;
                for cycle in cycles {
                    write!(f, "\n  {}", integrity::format_cycle(cycle, *digits))?;
                }
                write!(
                    f,
                    "\nBreak each cycle by removing one of its links with 'req unlink <CHILD> \
                     <PARENT>'"
                )
            }
            Self::InvalidConfig(error) => write!(f, "{error}"),
            Self::Walk(error) => {
                write!(f, "Failed to traverse requirements directory: {error}")
            }
        }
    }
}

impl Directory {
    /// Opens a directory at the given path.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - the configuration is invalid or the directory cannot be traversed
    /// - a requirement file cannot be read or parsed
    /// - requirements have duplicate UUIDs or HRIDs, or disallowed kinds
    /// - the parent links form a cycle
    pub fn new(root: PathBuf) -> Result<Self, DirectoryLoadError> {
        let directory = load(root)?.into_strict()?;

        let cycles = integrity::normalized_cycles(&directory);
        if cycles.is_empty() {
            Ok(directory)
        } else {
            Err(DirectoryLoadError::ParentCycles {
                cycles,
                digits: directory.config.digits(),
            })
        }
    }

    /// Opens a directory at the given path, accepting cyclic parent links.
    ///
    /// Use this only for operations that let users repair a cycle, such as
    /// removing a link.
    ///
    /// # Errors
    ///
    /// Returns an error in the same cases as [`Self::new`], except for cycles.
    pub fn new_allowing_cycles(root: PathBuf) -> Result<Self, DirectoryLoadError> {
        load(root)?.into_strict()
    }
}

/// A requirement read without the rest of its store.
pub struct Preview {
    /// The requirement. Its parents may have outdated HRIDs.
    pub requirement: Requirement,
    /// The path it was read from.
    pub path: PathBuf,
    /// The store's configuration.
    pub config: Config,
}

impl Directory {
    /// Reads one requirement from its canonical path, without loading the
    /// others.
    ///
    /// Returns `None` if it isn't there. Problems elsewhere in the store, such
    /// as another file with the same HRID, are not detected.
    #[must_use]
    pub fn preview(root: &Path, hrid: &Hrid) -> Option<Preview> {
        let config = load_config(root).ok()?;
        let path = construct_path_from_hrid(
            root,
            hrid,
            config.subfolders_are_namespaces(),
            config.digits(),
        );
        let (requirement, path) = load_requirement(&path).ok()??;
        (requirement.hrid() == hrid).then_some(Preview {
            requirement,
            path,
            config,
        })
    }
}

/// Everything found while reading a requirements root, before deciding which
/// problems are fatal.
pub(super) struct Loaded {
    /// The requirements that could be stored. Includes disallowed kinds, but
    /// not unparseable files or duplicates.
    pub(super) directory: Directory,
    pub(super) unparseable: Vec<UnparseableFile>,
    pub(super) disallowed_kinds: Vec<DisallowedKind>,
    pub(super) duplicates: Vec<DuplicateRequirement>,
}

impl Loaded {
    /// Turn the first kind of problem encountered into an error.
    fn into_strict(self) -> Result<Directory, DirectoryLoadError> {
        let Self {
            directory,
            unparseable,
            disallowed_kinds,
            duplicates,
        } = self;

        if !unparseable.is_empty() {
            return Err(DirectoryLoadError::UnparseableFiles(unparseable));
        }

        if !disallowed_kinds.is_empty() {
            return Err(DirectoryLoadError::DisallowedKinds {
                files: disallowed_kinds
                    .into_iter()
                    .map(|DisallowedKind { path, hrid }| (path, hrid.kind().to_string()))
                    .collect(),
                allowed_kinds: directory.config.allowed_kinds().to_vec(),
            });
        }

        if let Some(DuplicateRequirement { path, error, .. }) = duplicates.into_iter().next() {
            return Err(DirectoryLoadError::Duplicate { error, path });
        }

        Ok(directory)
    }
}

/// Read every requirement below the root, collecting problems with individual
/// files rather than failing on them.
pub(super) fn load(root: PathBuf) -> Result<Loaded, DirectoryLoadError> {
    let config = load_config(&root).map_err(DirectoryLoadError::InvalidConfig)?;
    let results: Vec<_> = collect_markdown_paths(&root)?
        .par_iter()
        .map(|path| load_requirement(path))
        .collect();

    let mut requirements = Vec::with_capacity(results.len());
    let mut unparseable = Vec::new();
    for result in results {
        match result {
            Ok(requirement) => requirements.extend(requirement),
            Err(file) => unparseable.push(file),
        }
    }

    // Any kind is allowed unless allowed_kinds is configured
    let disallowed_kinds = if config.allowed_kinds().is_empty() {
        Vec::new()
    } else {
        requirements
            .iter()
            .filter(|(req, _path)| !config.is_kind_allowed(req.hrid().kind()))
            .map(|(req, path)| DisallowedKind {
                path: path.clone(),
                hrid: req.hrid().clone(),
            })
            .collect()
    };

    let mut tree = Tree::with_capacity(requirements.len());
    let mut paths: HashMap<_, PathBuf> = HashMap::with_capacity(requirements.len());
    let mut duplicates = Vec::new();
    for (req, path) in requirements {
        let uuid = req.uuid();
        match tree.insert(req) {
            Ok(()) => {
                paths.insert(uuid, path);
            }
            Err(error) => {
                let existing_uuid = match &error {
                    TreeInsertError::DuplicateUuid { uuid } => uuid,
                    TreeInsertError::DuplicateHrid { existing_uuid, .. } => existing_uuid,
                };
                duplicates.push(DuplicateRequirement {
                    // Everything in the tree has a recorded path.
                    existing_path: paths[existing_uuid].clone(),
                    path,
                    error,
                });
            }
        }
    }

    // Note: No need to rebuild edges - DiGraphMap::add_edge() automatically
    // creates nodes if they don't exist, so edges are created correctly
    // even when children are inserted before their parents.

    Ok(Loaded {
        directory: Directory {
            root,
            tree,
            config,
            dirty: HashSet::new(),
            paths,
            deletions: HashSet::new(),
        },
        unparseable,
        disallowed_kinds,
        duplicates,
    })
}

/// Make a path absolute and lexically resolve `.`/`..` components, so paths
/// arrived at via different routes (e.g. `root/../SUMMARY.md` vs
/// `SUMMARY.md`) compare equal. Purely lexical: symlinks are not resolved and
/// the path need not exist.
pub(super) fn lexical_absolute(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            other => resolved.push(other),
        }
    }
    resolved
}

fn collect_markdown_paths(root: &PathBuf) -> Result<Vec<PathBuf>, DirectoryLoadError> {
    // A root that doesn't exist yet is an empty store, not an error.
    if !root.exists() {
        return Ok(Vec::new());
    }

    let mut paths = Vec::new();
    // Sorted so that which file counts as the duplicate, and the order problems
    // are reported in, do not depend on the filesystem.
    for entry in WalkDir::new(root).sort_by_file_name() {
        // Traversal errors (unreadable directories, dangling links) must
        // surface: silently skipping them would make requirements vanish.
        let entry = entry?;

        // Skip the .req directory (used for templates and other metadata)
        if entry.path().components().any(|c| c.as_os_str() == ".req") {
            continue;
        }
        if !entry.file_type().is_dir() && entry.path().extension() == Some(OsStr::new("md")) {
            paths.push(entry.into_path());
        }
    }
    Ok(paths)
}

/// Load the requirement in a file, or `None` if it is another kind of markdown.
fn load_requirement(path: &Path) -> Result<Option<(Requirement, PathBuf)>, UnparseableFile> {
    let unparseable = |error, uuid| UnparseableFile {
        path: path.to_path_buf(),
        error,
        uuid,
    };

    let bytes = std::fs::read(path).map_err(|error| unparseable(error.into(), None))?;
    let parse = || -> Result<Requirement, LoadError> {
        let text = std::str::from_utf8(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(MarkdownRequirement::parse(text)?.try_into()?)
    };
    let error = match parse() {
        Ok(requirement) => return Ok(Some((requirement, path.to_path_buf()))),
        Err(error) => error,
    };

    let content = String::from_utf8_lossy(&bytes);
    let frontmatter = raw_frontmatter(&content);
    let field = |key| {
        frontmatter
            .iter()
            .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix(':'))
    };
    // Lines are only reliable for frontmatter that isn't valid YAML.
    let has_version = yaml_serde::from_str::<Mapping>(&frontmatter.join("\n")).map_or_else(
        |_| field("_version").is_some(),
        |fields| fields.contains_key("_version"),
    );
    if !has_version {
        tracing::debug!("Skipping {}: not a requirement", path.display());
        return Ok(None);
    }
    let uuid = field("uuid").and_then(|uuid| uuid.trim().trim_matches(['\'', '"']).parse().ok());
    Err(unparseable(error, uuid))
}

/// Returns the lines of the frontmatter, which may not be valid YAML.
///
/// The opening delimiter may be missing if the first field is `_version`.
fn raw_frontmatter(content: &str) -> Vec<&str> {
    let mut lines = content
        .trim_start_matches('\u{feff}')
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .peekable();
    if lines.next_if(|line| line.trim() == "---").is_none()
        && !lines
            .peek()
            .is_some_and(|line| line.starts_with("_version"))
    {
        return Vec::new();
    }
    lines.take_while(|line| line.trim() != "---").collect()
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::{super::setup_temp_directory, *};
    use crate::domain::Config;

    #[test]
    fn load_all_reads_all_saved_requirements() {
        let (_tmp, mut dir) = setup_temp_directory();
        let r1 = dir.add_requirement("X", String::new()).unwrap();
        let r2 = dir.add_requirement("X", String::new()).unwrap();

        dir.flush().expect("flush should succeed");

        let loaded = Directory::new(dir.root.clone()).unwrap();

        for requirement in [r1, r2] {
            let view = loaded.find_by_hrid(requirement.hrid()).unwrap();
            assert_eq!(*view.uuid, requirement.uuid());
        }
    }

    #[test]
    fn path_based_mode_uses_subdirectories() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join(".req")).unwrap();
        std::fs::write(
            root.join(".req/config.toml"),
            "_version = \"1\"\nsubfolders_are_namespaces = true\n",
        )
        .unwrap();
        let hrid = add_namespaced(root);

        let path = root.join("SYSTEM/AUTH/REQ/001.md");
        let reloaded = Directory::new(root.to_path_buf()).unwrap();
        assert_eq!(reloaded.path_for(&hrid), Some(path.as_path()));
    }

    #[test]
    fn filename_based_mode_ignores_folder_structure() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let hrid = add_namespaced(root);

        // Saved in the root, but loaded from anywhere
        let nested = root.join("some/random/path/system-auth-REQ-001.md");
        std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
        std::fs::rename(root.join("SYSTEM-AUTH-REQ-001.md"), &nested).unwrap();
        let reloaded = Directory::new(root.to_path_buf()).unwrap();
        assert_eq!(reloaded.path_for(&hrid), Some(nested.as_path()));
    }

    /// Save `SYSTEM-AUTH-REQ-001` in the root.
    fn add_namespaced(root: &Path) -> Hrid {
        let mut dir = Directory::new(root.to_path_buf()).unwrap();
        let namespace = vec!["SYSTEM".to_string(), "AUTH".to_string()];
        let requirement = dir
            .add_requirement_with_namespace(namespace, "REQ", String::new())
            .unwrap();
        dir.flush().unwrap();
        requirement.hrid().clone()
    }

    #[test]
    fn directory_new_rejects_disallowed_kinds() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // First create an empty directory and add a REQ requirement
        let mut dir = Directory::new(root.to_path_buf()).unwrap();
        dir.add_requirement("REQ", "# Test\n\nContent".to_string())
            .unwrap();
        dir.flush().unwrap();

        // Now update config to disallow REQ
        std::fs::create_dir_all(root.join(".req")).unwrap();
        std::fs::write(
            root.join(".req/config.toml"),
            "_version = \"1\"\nallowed_kinds = [\"USR\", \"SYS\"]\n",
        )
        .unwrap();

        // Try to load directory
        let result = Directory::new(root.to_path_buf());

        // Should fail with DisallowedKinds error
        match result {
            Err(DirectoryLoadError::DisallowedKinds { files, .. }) => {
                assert_eq!(files.len(), 1);
                assert_eq!(files[0].1, "REQ");
            }
            Ok(_) => panic!("Expected DisallowedKinds error, but directory loaded successfully"),
            Err(e) => panic!("Expected DisallowedKinds error, got: {e}"),
        }
    }

    #[test]
    fn directory_new_allows_when_no_kinds_configured() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Create a requirement file using add_requirement
        let mut dir = Directory::new(root.to_path_buf()).unwrap();
        dir.add_requirement("REQ", "# Test\n\nContent".to_string())
            .unwrap();
        dir.flush().unwrap();

        // Reload directory - should succeed with empty allowed_kinds (all
        // allowed)
        let result = Directory::new(root.to_path_buf());

        // Should succeed
        assert!(result.is_ok());
    }

    #[test]
    fn new_fails_on_malformed_config() {
        let tmp = TempDir::new().unwrap();
        let req_dir = tmp.path().join(".req");
        std::fs::create_dir_all(&req_dir).unwrap();
        std::fs::write(req_dir.join("config.toml"), "not valid toml [[[").unwrap();

        let result = Directory::new(tmp.path().to_path_buf());
        assert!(matches!(result, Err(DirectoryLoadError::InvalidConfig(_))));
    }

    #[test]
    fn new_defaults_when_config_missing() {
        let (_tmp, dir) = setup_temp_directory();
        assert_eq!(dir.config, Config::default());
    }

    #[test]
    fn new_on_nonexistent_root_is_empty_store() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("does-not-exist");
        let dir = Directory::new(root).unwrap();
        assert_eq!(dir.requirements().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn new_reports_unreadable_subdirectory() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::new().unwrap();
        let sub = tmp.path().join("locked");
        std::fs::create_dir(&sub).unwrap();
        let original_perms = std::fs::metadata(&sub).unwrap().permissions();
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = Directory::new(tmp.path().to_path_buf());

        std::fs::set_permissions(&sub, original_perms).unwrap();
        assert!(matches!(result, Err(DirectoryLoadError::Walk(_))));
    }

    fn load_file(content: &[u8]) -> Result<Option<(Requirement, PathBuf)>, UnparseableFile> {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("file.md");
        std::fs::write(&path, content).unwrap();
        load_requirement(&path)
    }

    #[test]
    fn files_with_a_version_must_be_valid() {
        for content in [
            "---\n_version: '1'\n---\n# USR-001 no uuid\n",
            "---\n_version: '2'\n---\n# USR-001 unknown version\n",
            "---\n_version: '1'\n  bad: [indent\n# USR-001 never closed\n",
            "---\n_version: '1'\n<<<<<<< HEAD\nuuid: x\n=======\n---\n# USR-001 conflict\n",
            "\n\u{20}\n---\n_version: '1'\n---\n",
            "\u{feff}---\n_version: '1'\n---\n",
            "_version: '1'\nuuid: x\n---\n# USR-001 no opening delimiter\n",
            "---\n\"_version\": '1'\nuuid: x\n---\n# USR-001 quoted\n",
            "---\n{uuid: x, \"_version\": 1}\n---\n# USR-001 flow mapping\n",
        ] {
            assert!(load_file(content.as_bytes()).is_err(), "{content}");
        }
        assert!(load_file(b"---\n_version: '1'\n---\n# USR-001 not UTF-8 \xff\n").is_err());
    }

    #[test]
    fn files_without_a_version_are_skipped() {
        for content in [
            "",
            "# README\n",
            "# USR-001 mentioned in passing\n",
            "---\nuuid: 81e63bac-4035-47b5-b273-ac13e47a2ff6\n---\n# Note\n",
            "---\ncreated: 2025-01-01\n---\n# ADR-001 Use Postgres\n",
            "---\napi_version: 1\n---\n# API\n",
            "# File format\n\n```\n---\n_version: '1'\n---\n```\n",
            "---\ntitle: Post\n---\n_version: in the body\n",
        ] {
            assert!(
                load_file(content.as_bytes()).unwrap().is_none(),
                "{content}"
            );
        }
        assert!(load_file(b"# Caf\xe9\n").unwrap().is_none());
    }

    #[test]
    fn versions_are_recognised_in_any_valid_yaml() {
        let fields = "uuid: 81e63bac-4035-47b5-b273-ac13e47a2ff6, created: 2025-01-01T00:00:00Z";
        let content = format!("---\n{{\"_version\": '1', {fields}}}\n---\n# USR-001 Flow\n");
        assert!(load_file(content.as_bytes()).unwrap().is_some());
    }
}
