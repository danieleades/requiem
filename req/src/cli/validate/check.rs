//! The individual repository health checks.

use req_core::{
    Directory,
    domain::TreeInsertError,
    storage::{LoadError, LoadProblems, directory::UnparseableFile},
};

use super::{LinkIssue, PathIssue, StructureIssue, StructureIssueKind, SuspectIssue};

/// Describe files that could not be loaded, duplicates, and disallowed kinds.
pub(super) fn structure(directory: &Directory, problems: &LoadProblems) -> Vec<StructureIssue> {
    let config = directory.config();
    let digits = config.digits();

    let unparseable = problems.unparseable.iter().map(invalid_file);

    let duplicates = problems.duplicates.iter().map(|duplicate| {
        let existing_path = duplicate.existing_path.clone();
        let existing = existing_path.display();
        let (reason, guidance, kind) = match &duplicate.error {
            TreeInsertError::DuplicateUuid { uuid } => (
                format!("UUID {uuid} is already used by {existing}"),
                "Delete the unwanted file, or give one of them a new UUID",
                StructureIssueKind::DuplicateUuid {
                    uuid: uuid.to_string(),
                    existing_path,
                },
            ),
            TreeInsertError::DuplicateHrid { hrid, .. } => {
                let hrid = hrid.display(digits).to_string();
                (
                    format!("HRID {hrid} is already used by {existing}"),
                    "Change the HRID in the first heading of one of the files to an unused one",
                    StructureIssueKind::DuplicateHrid {
                        hrid,
                        existing_path,
                    },
                )
            }
        };
        StructureIssue {
            kind,
            path: duplicate.path.clone(),
            reason,
            guidance: guidance.to_string(),
        }
    });

    let disallowed = problems.disallowed_kinds.iter().map(|file| {
        let kind = file.hrid.kind();
        StructureIssue {
            kind: StructureIssueKind::DisallowedKind {
                hrid: file.hrid.display(digits).to_string(),
            },
            path: file.path.clone(),
            reason: format!(
                "Kind {kind} is not allowed (allowed kinds: {})",
                config.allowed_kinds().join(", ")
            ),
            guidance: format!("Run 'req kind add {kind}', or change the HRID in the first heading"),
        }
    });

    unparseable.chain(duplicates).chain(disallowed).collect()
}

/// Describe a file that could not be loaded.
pub(super) fn invalid_file(file: &UnparseableFile) -> StructureIssue {
    StructureIssue {
        kind: StructureIssueKind::InvalidFile,
        path: file.path.clone(),
        reason: file.error.to_string(),
        guidance: parse_guidance(&file.error).to_string(),
    }
}

const fn parse_guidance(error: &LoadError) -> &'static str {
    match error {
        LoadError::Yaml(_) => {
            "Correct the YAML frontmatter; '_version', 'uuid' and 'created' are required"
        }
        LoadError::Hrid(_) => "Start the first heading with a valid HRID, e.g. '# USR-001 Title'",
        LoadError::NotFound | LoadError::Io(_) => {
            "Make the file readable UTF-8 with YAML frontmatter between '---' lines and an HRID \
             heading, or move it elsewhere if it is not a requirement"
        }
    }
}

/// Explain why automatic repair would be unsafe, if it would.
pub(super) fn fix_blocker(directory: &Directory, problems: &LoadProblems) -> Option<String> {
    if problems.has_file_problems() {
        return Some(
            "repairs could overwrite files or follow the wrong duplicate; resolve the structural \
             issues first (see 'req validate --check structure')"
                .to_string(),
        );
    }

    directory
        .check_sync_paths()
        .err()
        .map(|error| error.to_string())
}

/// Find files that are not at their canonical locations.
pub(super) fn paths(directory: &Directory) -> Vec<PathIssue> {
    let digits = directory.config().digits();
    directory
        .check_path_drift()
        .into_iter()
        .map(|(hrid, current_path, expected_path)| PathIssue {
            hrid: hrid.display(digits).to_string(),
            current_path,
            expected_path,
        })
        .collect()
}

/// Find stale parent HRIDs, circular dependencies, and broken references.
pub(super) fn links(directory: &Directory, problems: &LoadProblems) -> Vec<LinkIssue> {
    let digits = directory.config().digits();
    let mut issues = Vec::new();

    // Check for stale parent HRIDs
    let mut stale_hrids = directory.check_hrid_drift();
    stale_hrids.sort();
    for hrid in stale_hrids {
        issues.push(LinkIssue::StaleHrid {
            child: hrid.display(digits).to_string(),
        });
    }

    // Check for circular dependencies
    for cycle in &problems.cycles {
        issues.push(LinkIssue::CircularDependency {
            cycle: cycle
                .iter()
                .map(|hrid| hrid.display(digits).to_string())
                .collect(),
        });
    }

    // Check for broken references (parent UUIDs that don't exist). Parents
    // whose file exists but has a structural problem are reported as such.
    let excluded = problems.excluded_uuids();
    let mut broken = Vec::new();
    for req in directory.requirements() {
        for (parent_uuid, parent) in &req.parents {
            if directory.find_by_uuid(*parent_uuid).is_none() && !excluded.contains(parent_uuid) {
                broken.push((req.hrid, parent.hrid.clone(), *parent_uuid));
            }
        }
    }
    broken.sort();
    issues.extend(broken.into_iter().map(|(child, parent, parent_uuid)| {
        LinkIssue::BrokenReference {
            child: child.display(digits).to_string(),
            parent: parent.display(digits).to_string(),
            parent_uuid: parent_uuid.to_string(),
        }
    }));

    issues
}

/// Find links whose stored parent fingerprint no longer matches.
pub(super) fn suspect(directory: &Directory, problems: &LoadProblems) -> Vec<SuspectIssue> {
    let digits = directory.config().digits();
    let excluded = problems.excluded_uuids();
    let mut links = directory.suspect_links();
    links.retain(|link| !excluded.contains(&link.parent_uuid));

    links
        .into_iter()
        .map(|link| SuspectIssue {
            child: link.child_hrid.display(digits).to_string(),
            parent: link.parent_hrid.display(digits).to_string(),
            stored_fingerprint: link.stored_fingerprint,
            current_fingerprint: Some(link.current_fingerprint).filter(|f| !f.is_empty()),
        })
        .collect()
}
