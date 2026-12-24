//! Opening a damaged directory and collecting its problems as data.
//!
//! [`Directory::new`] refuses to open a store with structural problems. The
//! lenient load here opens it anyway, so that health checks can report every
//! problem at once.

use std::{collections::HashSet, path::PathBuf};

use uuid::Uuid;

use super::{load, Directory, DirectoryLoadError};
use crate::{
    domain::{requirement::LoadError, Hrid, TreeInsertError},
    storage::{hrid_from_path, markdown::parse_content},
};

/// A directory opened despite structural problems.
pub struct LenientLoad {
    /// The requirements that could be loaded.
    ///
    /// Files listed in [`LoadProblems::unparseable`] and
    /// [`LoadProblems::duplicates`] are absent, so writing through this
    /// directory while either is non-empty may overwrite them.
    pub directory: Directory,
    /// The problems that were found.
    pub problems: LoadProblems,
}

/// Structural problems found by [`Directory::load_lenient`].
#[derive(Debug, Default)]
pub struct LoadProblems {
    /// Requirement files that could not be parsed.
    pub unparseable: Vec<UnparseableFile>,
    /// Requirements whose UUID or HRID is already used by another file.
    pub duplicates: Vec<DuplicateRequirement>,
    /// Requirements whose kind is not in the configured list.
    pub disallowed_kinds: Vec<DisallowedKind>,
    /// Cycles in the parent links, each as a closed path of HRIDs following
    /// child to parent links (e.g. `[USR-001, SYS-002, USR-001]`).
    ///
    /// Where cycles overlap, not every one is necessarily listed, but the list
    /// is only empty when there are none.
    pub cycles: Vec<Vec<Hrid>>,
}

impl LoadProblems {
    /// Returns `true` if individual files are at fault, as opposed to the links
    /// between them.
    #[must_use]
    pub const fn has_file_problems(&self) -> bool {
        !(self.unparseable.is_empty()
            && self.duplicates.is_empty()
            && self.disallowed_kinds.is_empty())
    }

    /// UUIDs of requirements that exist on disk but could not be loaded, as far
    /// as they can be determined.
    ///
    /// Links to these are not dangling: they resolve once the file is repaired.
    #[must_use]
    pub fn excluded_uuids(&self) -> HashSet<Uuid> {
        let unparseable = self.unparseable.iter().filter_map(|file| file.uuid);
        let duplicates = self.duplicates.iter().filter_map(|dup| match dup.error {
            TreeInsertError::DuplicateHrid { new_uuid, .. } => Some(new_uuid),
            // The other requirement with this UUID was loaded.
            TreeInsertError::DuplicateUuid { .. } => None,
        });
        unparseable.chain(duplicates).collect()
    }
}

/// A requirement file that could not be parsed.
#[derive(Debug)]
pub struct UnparseableFile {
    /// The path of the file.
    pub path: PathBuf,
    /// Why it could not be parsed.
    pub error: LoadError,
    /// The requirement's UUID, if it could still be made out.
    pub uuid: Option<Uuid>,
}

/// A requirement that clashes with one loaded from another file.
#[derive(Debug)]
pub struct DuplicateRequirement {
    /// The path of the file that was not loaded.
    pub path: PathBuf,
    /// The path of the file it clashes with.
    pub existing_path: PathBuf,
    /// The UUID or HRID they have in common.
    pub error: TreeInsertError,
}

/// A requirement whose kind is not in the configured list.
#[derive(Debug)]
pub struct DisallowedKind {
    /// The path of the file.
    pub path: PathBuf,
    /// The requirement's HRID.
    pub hrid: Hrid,
}

impl Directory {
    /// Opens a directory at the given path, collecting structural problems
    /// instead of failing on them.
    ///
    /// When `allow_unrecognised` is true in the configuration, a file that
    /// cannot be parsed is only a problem if it is evidently meant to be a
    /// requirement; other markdown files are skipped.
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration is invalid or the directory cannot
    /// be traversed.
    pub fn load_lenient(root: PathBuf) -> Result<LenientLoad, DirectoryLoadError> {
        let load::Loaded {
            directory,
            failures,
            disallowed_kinds,
            duplicates,
        } = load::load(root, &[])?;

        let unparseable = failures
            .into_iter()
            .filter_map(|(path, error)| {
                let (is_requirement, uuid) = std::fs::read(&path).map_or_else(
                    // Without the content, the path is the only evidence.
                    |_| {
                        let hrid = hrid_from_path(&path, &directory.root, &directory.config);
                        (hrid.is_ok(), None)
                    },
                    |bytes| inspect(&String::from_utf8_lossy(&bytes)),
                );
                (is_requirement || !directory.config.allow_unrecognised)
                    .then_some(UnparseableFile { path, error, uuid })
            })
            .collect();

        let problems = LoadProblems {
            unparseable,
            duplicates,
            disallowed_kinds,
            cycles: normalized_cycles(&directory),
        };

        Ok(LenientLoad {
            directory,
            problems,
        })
    }
}

/// Decide whether unparseable markdown is evidently meant to be a requirement,
/// and recover its UUID if possible.
///
/// This works on raw lines because the YAML itself may be broken. `created`,
/// `tags` and `parents` are also common in the frontmatter of other tools, so
/// they only count together with an HRID in the first heading.
fn inspect(content: &str) -> (bool, Option<Uuid>) {
    fn value_of<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.strip_prefix(key)?.trim_start().strip_prefix(':')
    }
    let identifies = |line: &str| {
        ["_version", "uuid"]
            .iter()
            .any(|k| value_of(line, k).is_some())
    };

    let mut lines = content
        .trim_start_matches('\u{feff}')
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .peekable();

    match lines.peek() {
        Some(line) if line.trim() == "---" => {
            lines.next();
        }
        // The opening delimiter is missing.
        Some(line) if identifies(line) => {}
        _ => return (false, None),
    }

    let frontmatter: Vec<&str> = lines
        .by_ref()
        .take_while(|line| line.trim() != "---")
        .collect();

    let uuid = frontmatter
        .iter()
        .find_map(|line| value_of(line, "uuid"))
        .and_then(|value| value.trim().trim_matches(['\'', '"']).parse().ok());

    let is_requirement = frontmatter.iter().any(|line| identifies(line))
        || (frontmatter.iter().any(|line| {
            ["created", "parents"]
                .iter()
                .any(|k| value_of(line, k).is_some())
        }) && parse_content(&lines.collect::<Vec<_>>().join("\n")).is_ok());

    (is_requirement, uuid)
}

/// Detect cycles in the parent links, in a stable order: each starts at its
/// lowest HRID, and the list is sorted.
pub(super) fn normalized_cycles(directory: &Directory) -> Vec<Vec<Hrid>> {
    let mut cycles = directory.detect_cycles();
    for cycle in &mut cycles {
        // Paths are closed: drop the repeated start, rotate, and close again.
        cycle.pop();
        let start = (0..cycle.len()).min_by_key(|&i| &cycle[i]).unwrap_or(0);
        cycle.rotate_left(start);
        cycle.extend(cycle.first().cloned());
    }
    cycles.sort();
    cycles
}

/// Format a cycle as `USR-001 → SYS-002 → USR-001`.
pub(super) fn format_cycle(cycle: &[Hrid], digits: usize) -> String {
    cycle
        .iter()
        .map(|hrid| hrid.display(digits).to_string())
        .collect::<Vec<_>>()
        .join(" → ")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const A: &str = "00000000-0000-4000-8000-00000000000a";
    const B: &str = "00000000-0000-4000-8000-00000000000b";
    const C: &str = "00000000-0000-4000-8000-00000000000c";

    fn store(config: &str) -> TempDir {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir(tmp.path().join(".req")).unwrap();
        write(
            &tmp,
            ".req/config.toml",
            &format!("_version = \"1\"\n{config}"),
        );
        tmp
    }

    fn write(tmp: &TempDir, name: &str, content: &str) {
        std::fs::write(tmp.path().join(name), content).unwrap();
    }

    fn requirement(uuid: &str, hrid: &str, parents: &[(&str, &str)]) -> String {
        use std::fmt::Write;

        let mut links = String::new();
        for (uuid, hrid) in parents {
            write!(links, "- uuid: {uuid}\n  fingerprint: x\n  hrid: {hrid}\n").unwrap();
        }
        if !links.is_empty() {
            links.insert_str(0, "parents:\n");
        }
        format!(
            "---\n_version: '1'\nuuid: {uuid}\ncreated: 2025-01-01T00:00:00Z\n{links}---\n# \
             {hrid} Title\n"
        )
    }

    fn load(tmp: &TempDir) -> LenientLoad {
        Directory::load_lenient(tmp.path().to_path_buf()).unwrap()
    }

    #[test]
    fn cycles_are_rejected_with_their_full_path_unless_allowed() {
        let tmp = store("");
        write(
            &tmp,
            "USR-001.md",
            &requirement(A, "USR-001", &[(C, "SYS-003")]),
        );
        write(
            &tmp,
            "SYS-002.md",
            &requirement(B, "SYS-002", &[(A, "USR-001")]),
        );
        write(
            &tmp,
            "SYS-003.md",
            &requirement(C, "SYS-003", &[(B, "SYS-002")]),
        );
        let root = tmp.path().to_path_buf();

        let Err(error) = Directory::new(root.clone()) else {
            panic!("a cyclic store must not load");
        };
        assert!(matches!(error, DirectoryLoadError::ParentCycles { .. }));
        assert!(
            error
                .to_string()
                .contains("SYS-002 → USR-001 → SYS-003 → SYS-002"),
            "{error}"
        );

        let cycles = load(&tmp).problems.cycles;
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].len(), 4);

        // The cycle can be broken, after which the store loads normally.
        let mut directory = Directory::new_allowing_cycles(root.clone()).unwrap();
        directory
            .unlink_requirement(&"USR-001".parse().unwrap(), &"SYS-003".parse().unwrap())
            .unwrap();
        directory.flush().unwrap();
        assert_eq!(Directory::new(root).unwrap().requirements().count(), 3);
    }

    #[test]
    fn self_reference_is_a_cycle() {
        let tmp = store("");
        write(
            &tmp,
            "USR-001.md",
            &requirement(A, "USR-001", &[(A, "USR-001")]),
        );

        let hrid: Hrid = "USR-001".parse().unwrap();
        assert_eq!(load(&tmp).problems.cycles, vec![vec![hrid.clone(), hrid]]);
        assert!(Directory::new(tmp.path().to_path_buf()).is_err());
    }

    #[test]
    fn diamonds_and_missing_parents_are_not_cycles() {
        let tmp = store("");
        write(&tmp, "USR-001.md", &requirement(A, "USR-001", &[]));
        write(
            &tmp,
            "SYS-001.md",
            &requirement(B, "SYS-001", &[(A, "USR-001")]),
        );
        let missing = "00000000-0000-4000-8000-0000000000ff";
        write(
            &tmp,
            "SYS-002.md",
            &requirement(
                C,
                "SYS-002",
                &[(A, "USR-001"), (B, "SYS-001"), (missing, "X-009")],
            ),
        );

        assert!(Directory::new(tmp.path().to_path_buf()).is_ok());
        assert_eq!(load(&tmp).problems.cycles, Vec::<Vec<Hrid>>::new());
    }

    #[test]
    fn all_file_problems_are_collected() {
        let tmp = store("allowed_kinds = [\"USR\"]\n");
        write(&tmp, "USR-001.md", &requirement(A, "USR-001", &[]));
        write(&tmp, "USR-002.md", &requirement(A, "USR-002", &[]));
        write(&tmp, "USR-003.md", &requirement(B, "USR-001", &[]));
        write(&tmp, "SYS-001.md", &requirement(C, "SYS-001", &[]));
        write(
            &tmp,
            "USR-004.md",
            &format!("---\n_version: '1'\nuuid: {C}\n---\n# USR-004\n"),
        );

        let LenientLoad {
            directory,
            problems,
        } = load(&tmp);

        assert_eq!(directory.requirements().count(), 2);
        assert!(problems.has_file_problems());

        assert_eq!(problems.unparseable.len(), 1);
        assert_eq!(problems.unparseable[0].path, tmp.path().join("USR-004.md"));
        assert_eq!(problems.unparseable[0].uuid, Some(C.parse().unwrap()));

        let [uuid_clash, hrid_clash] = problems.duplicates.as_slice() else {
            panic!("expected two duplicates: {:?}", problems.duplicates);
        };
        for (duplicate, name) in [(uuid_clash, "USR-002.md"), (hrid_clash, "USR-003.md")] {
            assert_eq!(duplicate.path, tmp.path().join(name));
            assert_eq!(duplicate.existing_path, tmp.path().join("USR-001.md"));
        }
        assert!(matches!(
            uuid_clash.error,
            TreeInsertError::DuplicateUuid { .. }
        ));
        assert!(matches!(
            hrid_clash.error,
            TreeInsertError::DuplicateHrid { .. }
        ));

        assert_eq!(problems.disallowed_kinds.len(), 1);
        assert_eq!(
            problems.excluded_uuids(),
            HashSet::from([B.parse().unwrap(), C.parse().unwrap()])
        );
    }

    #[test]
    fn unrecognised_markdown_is_a_problem_only_when_disallowed() {
        for (config, expected) in [("allow_unrecognised = true\n", 0), ("", 1)] {
            let tmp = store(config);
            write(&tmp, "README.md", "# Read me\n");
            assert_eq!(load(&tmp).problems.unparseable.len(), expected, "{config}");
        }
    }

    #[test]
    fn invalid_config_is_still_fatal() {
        let tmp = store("not toml [[[");
        assert!(matches!(
            Directory::load_lenient(tmp.path().to_path_buf()),
            Err(DirectoryLoadError::InvalidConfig { .. })
        ));
    }

    #[test]
    fn inspect_distinguishes_requirements_from_other_markdown() {
        for content in [
            "---\nuuid: nonsense\n---\n# USR-001\n",
            "---\n_version: '1'\n  bad: [indent\n# USR-001 never closed\n",
            "\n\u{20}\n---\n_version: '1'\n---\n",
            "\u{feff}---\n_version: '1'\n---\n",
            "_version: '1'\nuuid: x\n---\n# USR-001 no opening delimiter\n",
            "---\ncreated: 2025-01-01T00:00:00Z\n---\n\n# USR-001 no uuid or version\n",
        ] {
            assert!(inspect(content).0, "{content}");
        }

        for content in [
            "",
            "# README\n",
            "# USR-001 mentioned in passing\n",
            "---\ntitle: Post\ncreated: 2025-01-01\n---\n# Hello\n",
            "---\ntitle: Post\n---\n# ISO-9001 certification\n",
            "# File format\n\n```\n---\nuuid: x\n---\n```\n",
            "---\ntitle: Post\n---\nuuid: in the body\n",
        ] {
            assert!(!inspect(content).0, "{content}");
        }
    }
}
