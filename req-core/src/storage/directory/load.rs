//! Opening a directory and loading requirements from disk.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fmt,
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use walkdir::WalkDir;

use super::{Directory, DisallowedKind, DuplicateRequirement, integrity};
use crate::{
    Requirement,
    domain::{Config, Hrid, Tree, TreeInsertError, requirement::LoadError},
    storage::MarkdownRequirement,
};

/// Error type for directory loading operations.
#[derive(Debug, thiserror::Error)]
pub enum DirectoryLoadError {
    /// One or more files in the directory could not be recognized as valid
    /// requirements.
    UnrecognisedFiles(Vec<(PathBuf, LoadError)>),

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
    InvalidConfig {
        /// The path of the config file.
        path: PathBuf,
        /// A description of the failure.
        message: String,
    },

    /// The requirements directory could not be traversed.
    Walk(#[from] walkdir::Error),
}

impl fmt::Display for DirectoryLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnrecognisedFiles(files) => {
                write!(f, "Failed to load requirements:")?;
                for (i, (path, error)) in files.iter().enumerate() {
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
            Self::InvalidConfig { path, message } => {
                write!(f, "Failed to load config {}: {}", path.display(), message)
            }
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
    /// - unrecognised files are found when `allow_unrecognised` is false in the
    ///   configuration
    /// - requirements have duplicate UUIDs or HRIDs, or disallowed kinds
    /// - the parent links form a cycle
    pub fn new(root: PathBuf) -> Result<Self, DirectoryLoadError> {
        Self::new_ignoring(root, &[])
    }

    /// Opens a directory at the given path, treating the given files as if
    /// they did not exist.
    ///
    /// This allows known non-requirement files kept inside the requirements
    /// root (such as an mdBook `SUMMARY.md`) to be skipped even when
    /// `allow_unrecognised` is false in the configuration.
    ///
    /// # Errors
    ///
    /// Returns an error in the same cases as [`Self::new`], disregarding the
    /// ignored files.
    pub fn new_ignoring(root: PathBuf, ignored: &[PathBuf]) -> Result<Self, DirectoryLoadError> {
        let directory = load(root, ignored)?.into_strict()?;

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
        load(root, &[])?.into_strict()
    }
}

/// Everything found while reading a requirements root, before deciding which
/// problems are fatal.
pub(super) struct Loaded {
    /// The requirements that could be stored. Includes disallowed kinds, but
    /// not unparseable files or duplicates.
    pub(super) directory: Directory,
    /// Files that could not be parsed as requirements.
    pub(super) failures: Vec<(PathBuf, LoadError)>,
    pub(super) disallowed_kinds: Vec<DisallowedKind>,
    pub(super) duplicates: Vec<DuplicateRequirement>,
}

impl Loaded {
    /// Turn the first kind of problem encountered into an error.
    fn into_strict(self) -> Result<Directory, DirectoryLoadError> {
        let Self {
            directory,
            failures,
            disallowed_kinds,
            duplicates,
        } = self;

        if !directory.config.allow_unrecognised && !failures.is_empty() {
            return Err(DirectoryLoadError::UnrecognisedFiles(failures));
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
pub(super) fn load(root: PathBuf, ignored: &[PathBuf]) -> Result<Loaded, DirectoryLoadError> {
    let config = load_config(&root)?;
    let ignored: HashSet<PathBuf> = ignored.iter().map(|path| lexical_absolute(path)).collect();
    let md_paths: Vec<PathBuf> = collect_markdown_paths(&root, &config)?
        .into_iter()
        .filter(|path| !ignored.contains(&lexical_absolute(path)))
        .collect();

    let results: Vec<_> = md_paths
        .par_iter()
        .map(|path| load_requirement(path))
        .collect();

    let mut requirements = Vec::with_capacity(results.len());
    let mut failures = Vec::new();
    for result in results {
        match result {
            Ok(requirement) => requirements.push(requirement),
            Err(failure) => failures.push(failure),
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
        failures,
        disallowed_kinds,
        duplicates,
    })
}

/// Load `.req/config.toml` from the root, if present.
///
/// A missing config file is the normal un-initialised case and yields the
/// default configuration. A config file that exists but cannot be read or
/// parsed is an error: silently falling back to defaults would flip settings
/// such as `subfolders_are_namespaces` and reinterpret the whole store.
fn load_config(root: &Path) -> Result<Config, DirectoryLoadError> {
    let path = root.join(".req/config.toml");
    if path.exists() {
        Config::load(&path).map_err(|message| DirectoryLoadError::InvalidConfig { path, message })
    } else {
        Ok(Config::default())
    }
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

fn collect_markdown_paths(
    root: &Path,
    config: &Config,
) -> Result<Vec<PathBuf>, DirectoryLoadError> {
    // A root that doesn't exist yet is an empty store, not an error.
    if !root.exists() {
        return Ok(Vec::new());
    }

    let mut paths = Vec::new();
    // Sorted so that which file counts as the duplicate, and the order problems
    // are reported in, do not depend on the filesystem.
    let entries = WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            // Excluded directories are not read at all.
            !entry
                .path()
                .strip_prefix(root)
                .is_ok_and(|path| config.is_excluded(path))
        });
    for entry in entries {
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

fn load_requirement(path: &Path) -> Result<(Requirement, PathBuf), (PathBuf, LoadError)> {
    let read = || -> Result<Requirement, LoadError> {
        let file = File::open(path).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => LoadError::NotFound,
            _ => LoadError::Io(error),
        })?;
        Ok(MarkdownRequirement::read(&mut BufReader::new(file))?.try_into()?)
    };
    match read() {
        Ok(requirement) => Ok((requirement, path.to_path_buf())),
        Err(error) => {
            tracing::debug!(
                "Failed to load requirement from {}: {error:?}",
                path.display()
            );
            Err((path.to_path_buf(), error))
        }
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::{super::setup_temp_directory, *};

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
        assert!(matches!(
            result,
            Err(DirectoryLoadError::InvalidConfig { .. })
        ));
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

    #[test]
    fn excluded_files_are_not_loaded() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let write = |path: &str, content: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        };
        let requirement = |hrid: &str, id: u32| {
            format!(
                "---\n_version: '1'\nuuid: 00000000-0000-4000-8000-{id:012}\ncreated: \
                 2025-01-01T00:00:00Z\n---\n# {hrid} Title\n"
            )
        };
        write(
            ".req/config.toml",
            "_version = \"1\"\nexclude = [\"README.md\", \"drafts/**\", \"a/old\"]\n",
        );
        write("README.md", "# Read me\n");
        write("USR-001.md", &requirement("USR-001", 1));
        write("a/b/USR-002.md", &requirement("USR-002", 2));
        // Loading either of these would be an error.
        write("drafts/x/USR-001.md", &requirement("USR-001", 3));
        write("a/old/USR-002.md", "broken");

        let dir = Directory::new(root.to_path_buf()).unwrap();
        assert_eq!(dir.requirements().count(), 2);
        let lenient = Directory::load_lenient(root.to_path_buf()).unwrap();
        assert!(!lenient.problems.has_file_problems());
        assert_eq!(lenient.directory.requirements().count(), 2);

        // The name is only excluded in the root.
        write("a/README.md", "# Read me\n");
        assert!(matches!(
            Directory::new(root.to_path_buf()),
            Err(DirectoryLoadError::UnrecognisedFiles(files))
                if files.len() == 1 && files[0].0 == root.join("a").join("README.md")
        ));
    }

    #[test]
    fn new_ignoring_skips_listed_files_under_strict_config() {
        let tmp = TempDir::new().expect("failed to create temp dir");
        let root = tmp.path();

        // Strict config: unrecognised files are rejected.
        std::fs::create_dir_all(root.join(".req")).unwrap();
        std::fs::write(
            root.join(".req/config.toml"),
            "_version = \"1\"\nallow_unrecognised = false\n",
        )
        .unwrap();

        std::fs::write(
            root.join("USR-001.md"),
            r"---
_version: '1'
uuid: 12345678-1234-1234-1234-123456789014
created: 2025-01-01T00:00:00Z
---
# USR-001 Test requirement
",
        )
        .unwrap();

        // A non-requirement file, e.g. an mdBook summary.
        std::fs::write(root.join("SUMMARY.md"), "# Summary\n").unwrap();

        assert!(matches!(
            Directory::new(root.to_path_buf()),
            Err(DirectoryLoadError::UnrecognisedFiles(_))
        ));

        // Ignoring the summary makes the load succeed, including via an
        // unnormalized path route.
        let ignored = [root.join("subdir/../SUMMARY.md")];
        let dir = Directory::new_ignoring(root.to_path_buf(), &ignored).unwrap();
        assert_eq!(dir.requirements().count(), 1);
    }
}
