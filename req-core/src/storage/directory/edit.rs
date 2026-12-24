//! Adding, updating, linking, renaming, moving, and deleting requirements.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::{Directory, load::lexical_absolute};
use crate::{
    Requirement,
    domain::{
        Hrid, LinkRequirementError, RemoveRequirementError, RenameError, RequirementView,
        UnlinkRequirementError,
        hrid::{KindString, NamespaceSegment},
    },
    storage::markdown::trim_empty_lines,
};

/// Error type for adding requirements.
#[derive(Debug, thiserror::Error)]
pub enum AddRequirementError {
    /// The requirement kind or ID was invalid.
    #[error("failed to add requirement: {0}")]
    Hrid(#[from] crate::domain::HridError),

    /// A requirement with this UUID or HRID already exists.
    #[error("failed to add requirement: {0}")]
    Duplicate(#[from] crate::domain::TreeInsertError),

    /// The requirement kind is not in the allowed kinds list.
    #[error("kind '{kind}' is not allowed (allowed kinds: {allowed_kinds})")]
    DisallowedKind {
        /// The kind that was rejected.
        kind: String,
        /// The list of allowed kinds.
        allowed_kinds: String,
    },

    /// The requirement would be stored at a path that is skipped on load.
    #[error("{} is excluded by the `exclude` setting", .path.display())]
    ExcludedPath {
        /// The path that is excluded.
        path: PathBuf,
    },
}

/// Error type for updating the content of a requirement.
#[derive(Debug, thiserror::Error)]
pub enum UpdateRequirementError {
    /// The requirement was not found.
    #[error("Requirement {} not found", .hrid.display(*.digits))]
    NotFound {
        /// The HRID that was looked up.
        hrid: Hrid,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The new title spans multiple lines, which the heading cannot store.
    #[error("Title must be a single line")]
    MultilineTitle,
}

/// Error type for deleting requirements.
#[derive(Debug, thiserror::Error)]
pub enum DeleteRequirementError {
    /// The requirement was not found.
    #[error("Requirement {} not found", .hrid.display(*.digits))]
    NotFound {
        /// The HRID that was looked up.
        hrid: Hrid,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The requirement still has children, so it cannot be deleted without
    /// orphaning them.
    #[error(
        "Cannot delete {}: requirement has {child_count} children",
        .hrid.display(*.digits)
    )]
    HasChildren {
        /// The HRID of the requirement that was not deleted.
        hrid: Hrid,
        /// The number of children the requirement has.
        child_count: usize,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The requirement could not be removed from the tree.
    #[error(transparent)]
    Remove(#[from] RemoveRequirementError),
}

/// Error type for renaming requirements.
#[derive(Debug, thiserror::Error)]
pub enum RenameRequirementError {
    /// The kind of the new HRID is not in the allowed kinds list.
    #[error("Kind '{kind}' is not allowed by configuration")]
    DisallowedKind {
        /// The kind that was rejected.
        kind: String,
    },

    /// The HRID could not be changed in the tree.
    #[error(transparent)]
    Rename(#[from] RenameError),

    /// A file that isn't part of this change is already at the destination.
    #[error("{} already exists and would be overwritten", .path.display())]
    DestinationOccupied {
        /// The path that is already in use.
        path: PathBuf,
    },

    /// The new path is skipped on load.
    #[error("{} is excluded by the `exclude` setting", .path.display())]
    ExcludedPath {
        /// The path that is excluded.
        path: PathBuf,
    },
}

/// Error type for moving requirements to a new path.
#[derive(Debug, thiserror::Error)]
pub enum MoveRequirementError {
    /// The requirement was not found.
    #[error("Requirement {} not found", .hrid.display(*.digits))]
    NotFound {
        /// The HRID that was looked up.
        hrid: Hrid,
        /// The configured number of digits, used to display the HRID.
        digits: usize,
    },

    /// The new path does not correspond to a valid HRID.
    #[error("Failed to parse HRID from path: {reason}")]
    InvalidPath {
        /// The path that was rejected.
        path: PathBuf,
        /// Why no HRID could be derived, as reported by
        /// [`hrid_from_path`](crate::hrid_from_path).
        reason: String,
    },

    /// The new path is outside the requirements root.
    #[error("Cannot move to {}: not under root {}", .path.display(), .root.display())]
    OutsideRoot {
        /// The path that was rejected.
        path: PathBuf,
        /// The requirements root.
        root: PathBuf,
    },

    /// The new path does not have the `.md` extension.
    #[error("Cannot move to {}: not a .md file", .path.display())]
    NotMarkdown {
        /// The path that was rejected.
        path: PathBuf,
    },

    /// The new path is in a directory that requirements are not loaded from.
    #[error(
        "Cannot move to {}: requirements cannot be stored in {}",
        .path.display(),
        .directory.display()
    )]
    UnloadedDirectory {
        /// The path that was rejected.
        path: PathBuf,
        /// The directory that requirements are not loaded from.
        directory: PathBuf,
    },

    /// The kind of the HRID derived from the new path is not in the allowed
    /// kinds list.
    #[error("Kind '{kind}' is not allowed by configuration")]
    DisallowedKind {
        /// The kind that was rejected.
        kind: String,
    },

    /// The HRID derived from the new path could not be applied in the tree.
    #[error(transparent)]
    Rename(#[from] RenameError),

    /// A file that isn't part of this change is already at the destination.
    #[error("{} already exists and would be overwritten", .path.display())]
    DestinationOccupied {
        /// The path that is already in use.
        path: PathBuf,
    },

    /// The new path is skipped on load.
    #[error("{} is excluded by the `exclude` setting", .path.display())]
    ExcludedPath {
        /// The path that is excluded.
        path: PathBuf,
    },
}

impl Directory {
    /// Add a new requirement to the directory.
    ///
    /// # Errors
    ///
    /// This method can fail if:
    ///
    /// - the provided `kind` is an empty string or invalid
    /// - the requirement's path is excluded by the configuration
    /// - the requirement file cannot be written to
    ///
    /// # Panics
    ///
    /// Panics if the tree returns an invalid ID (should never happen).
    pub fn add_requirement(
        &mut self,
        kind: &str,
        content: String,
    ) -> Result<Requirement, AddRequirementError> {
        self.add_requirement_with_namespace(Vec::new(), kind, content)
    }

    /// Add a new requirement to the directory with an optional namespace.
    ///
    /// # Errors
    ///
    /// This method can fail if:
    ///
    /// - the provided `kind` or `namespace` segments are empty strings or
    ///   invalid
    /// - the requirement's path is excluded by the configuration
    /// - the requirement file cannot be written to
    ///
    /// # Panics
    ///
    /// Panics if the tree returns an invalid ID (should never happen).
    pub fn add_requirement_with_namespace(
        &mut self,
        namespace: Vec<String>,
        kind: &str,
        content: String,
    ) -> Result<Requirement, AddRequirementError> {
        // Validate kind (CLI already normalized to uppercase)
        let kind_string =
            KindString::new(kind.to_string()).map_err(crate::domain::hrid::Error::from)?;

        // Check if kind is allowed by configuration
        if !self.config.is_kind_allowed(kind) {
            let allowed_kinds = if self.config.allowed_kinds().is_empty() {
                "none configured (all allowed)".to_string()
            } else {
                self.config.allowed_kinds().join(", ")
            };
            return Err(AddRequirementError::DisallowedKind {
                kind: kind.to_string(),
                allowed_kinds,
            });
        }

        // Validate namespace segments (allow lowercase/mixed-case)
        let namespace_strings: Result<Vec<_>, _> = namespace
            .into_iter()
            .map(|seg| {
                NamespaceSegment::new(seg)
                    .map_err(|e| crate::domain::hrid::Error::Namespace(String::new(), e))
            })
            .collect();
        let namespace_strings = namespace_strings?;

        let id = self.tree.next_index(&namespace_strings, &kind_string);
        let mut hrid = Hrid::new_with_namespace(namespace_strings.clone(), kind_string.clone(), id);

        // A file that was skipped on load still owns its ID.
        while self.would_overwrite(&self.canonical_path_for(&hrid), None) {
            tracing::warn!(
                "Skipping {}: a file that isn't a loaded requirement already uses this ID",
                hrid.display(self.config.digits())
            );
            let next = hrid.id().checked_add(1).expect("requirement ID overflow");
            hrid = Hrid::new_with_namespace(namespace_strings.clone(), kind_string.clone(), next);
        }

        let canonical = self.canonical_path_for(&hrid);
        if self.is_excluded(&canonical) {
            return Err(AddRequirementError::ExcludedPath { path: canonical });
        }

        // Parse content to extract title and body
        // If no content is provided via CLI, check for a template
        let (title, body) = if content.is_empty() {
            // Template content - treat as raw body, don't parse
            let template_content = load_template(&self.root, &hrid);
            (String::new(), template_content)
        } else {
            split_title_and_body(content)
        };

        let requirement = Requirement::new(hrid, title, body);

        self.tree.insert(requirement.clone())?;
        self.paths.insert(requirement.uuid(), canonical);
        self.mark_dirty(requirement.uuid());

        tracing::info!(
            "Added requirement: {}",
            requirement.hrid().display(self.config.digits())
        );

        Ok(requirement)
    }

    /// Update the title, body, and/or tags of an existing requirement.
    ///
    /// Fields passed as `None` are left unchanged. Changing the body or tags
    /// changes the requirement's fingerprint, so links from its children
    /// become suspect and need review.
    ///
    /// Values are normalized to what the markdown format round-trips: the
    /// title is trimmed (it lives on the single heading line) and blank lines
    /// surrounding the body are removed, matching what a reload would produce.
    ///
    /// Returns `true` if any field actually changed.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement does not exist or if the title
    /// spans multiple lines (the heading cannot store it).
    pub fn update_requirement(
        &mut self,
        hrid: &Hrid,
        title: Option<String>,
        body: Option<String>,
        tags: Option<BTreeSet<String>>,
    ) -> Result<bool, UpdateRequirementError> {
        let title = title.map(|title| title.trim().to_string());
        if let Some(title) = &title
            && title.contains(['\n', '\r'])
        {
            return Err(UpdateRequirementError::MultilineTitle);
        }
        let body = body.map(|body| trim_empty_lines(&body));

        let Some(view) = self.tree.find_by_hrid(hrid) else {
            return Err(UpdateRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        };
        let uuid = *view.uuid;

        let Some(changed) = self
            .tree
            .update_requirement_content(uuid, title, body, tags)
        else {
            return Err(UpdateRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        };

        if changed {
            self.mark_dirty(uuid);
        }

        Ok(changed)
    }

    /// Link two requirements together with a parent-child relationship.
    ///
    /// # Errors
    ///
    /// This method can fail if:
    ///
    /// - either the child or parent requirement file cannot be found
    /// - either the child or parent requirement file cannot be parsed
    /// - the child requirement file cannot be written to
    /// - the parent/child UUIDs cannot be linked
    pub fn link_requirement(
        &mut self,
        child: &Hrid,
        parent: &Hrid,
    ) -> Result<RequirementView<'_>, LinkRequirementError> {
        let outcome = self.tree.link_requirement(child, parent)?;
        self.mark_dirty(outcome.child_uuid);

        if !outcome.already_linked {
            let digits = self.config.digits();
            tracing::info!(
                "Linked {} ← {}",
                outcome.child_hrid.display(digits),
                outcome.parent_hrid.display(digits)
            );
        }

        self.tree
            .requirement(outcome.child_uuid)
            .ok_or(LinkRequirementError::ChildNotFound(outcome.child_hrid))
    }

    /// Unlink two requirements, removing the parent-child relationship.
    ///
    /// # Errors
    ///
    /// This method can fail if:
    ///
    /// - either the child or parent requirement does not exist
    /// - the link between child and parent does not exist
    pub fn unlink_requirement(
        &mut self,
        child: &Hrid,
        parent: &Hrid,
    ) -> Result<(), UnlinkRequirementError> {
        let child_uuid = self.tree.unlink_requirement(child, parent)?;
        self.mark_dirty(child_uuid);

        let digits = self.config.digits();
        tracing::info!(
            "Unlinked {} from parent {}",
            child.display(digits),
            parent.display(digits)
        );

        Ok(())
    }

    /// Delete a requirement from the directory.
    ///
    /// This removes the requirement from the tree and marks it for deletion
    /// from disk. The requirement must not have any children, or this will
    /// fail.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement does not exist or has children.
    pub fn delete_requirement(&mut self, hrid: &Hrid) -> Result<(), DeleteRequirementError> {
        // Find the requirement
        let Some(view) = self.tree.find_by_hrid(hrid) else {
            return Err(DeleteRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        };

        // Check if it has children
        if !view.children.is_empty() {
            return Err(DeleteRequirementError::HasChildren {
                hrid: hrid.clone(),
                child_count: view.children.len(),
                digits: self.config.digits(),
            });
        }

        let uuid = *view.uuid;

        // Remove from tree
        self.tree.remove_requirement(uuid)?;

        // Mark file for deletion
        if let Some(path) = self.paths.remove(&uuid) {
            self.deletions.insert(path);
        }

        Ok(())
    }

    /// Delete a requirement and unlink it from all children.
    ///
    /// This removes the requirement from the tree and marks it for deletion
    /// from disk. All children will have this requirement removed from
    /// their parent list.
    ///
    /// # Errors
    ///
    /// Returns an error if the requirement doesn't exist.
    pub fn delete_and_orphan(&mut self, hrid: &Hrid) -> Result<(), DeleteRequirementError> {
        // Find the requirement
        let Some(view) = self.tree.find_by_hrid(hrid) else {
            return Err(DeleteRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        };

        let uuid = *view.uuid;

        // Collect children UUIDs before removing
        let children = view.children;

        // Remove from tree (this also removes edges)
        self.tree.remove_requirement(uuid)?;

        // Mark children as dirty since their parent lists changed
        for child_uuid in children {
            self.mark_dirty(child_uuid);
        }

        // Mark file for deletion
        if let Some(path) = self.paths.remove(&uuid) {
            self.deletions.insert(path);
        }

        Ok(())
    }

    /// Find all descendants that would become orphans if this requirement were
    /// deleted.
    ///
    /// Returns a list of HRIDs for requirements that would have no parents if
    /// the given requirement (and its orphaned descendants) were deleted.
    /// This implements smart cascade deletion logic.
    #[must_use]
    pub fn find_orphaned_descendants(&self, hrid: &Hrid) -> Vec<Hrid> {
        use std::collections::{HashSet, VecDeque};

        let Some(view) = self.tree.find_by_hrid(hrid) else {
            return vec![];
        };

        let mut to_delete = HashSet::new();
        to_delete.insert(*view.uuid);

        let mut queue = VecDeque::new();
        queue.push_back(*view.uuid);

        // BFS to find all descendants that would be orphaned
        while let Some(current_uuid) = queue.pop_front() {
            let Some(current_view) = self.tree.requirement(current_uuid) else {
                continue;
            };

            for &child_uuid in &current_view.children {
                // Skip if we're already planning to delete this child
                if to_delete.contains(&child_uuid) {
                    continue;
                }

                // Count how many parents this child has that we're NOT deleting
                let Some(child_view) = self.tree.requirement(child_uuid) else {
                    continue;
                };

                let remaining_parents = child_view
                    .parents
                    .iter()
                    .filter(|p| !to_delete.contains(&p.0))
                    .count();

                // If this child would have no parents left, it's orphaned
                if remaining_parents == 0 {
                    to_delete.insert(child_uuid);
                    queue.push_back(child_uuid);
                }
            }
        }

        // Convert to HRIDs and return in deterministic order
        let mut result: Vec<_> = to_delete
            .into_iter()
            .filter_map(|uuid| self.tree.hrid(uuid).cloned())
            .collect();
        result.sort();
        result
    }

    /// Renames a requirement by changing its HRID.
    ///
    /// This method:
    /// - Updates the HRID in the tree
    /// - Updates the file path mapping
    /// - Marks the renamed requirement and all its children as dirty
    ///
    /// The actual file renaming and content updates happen during `flush()`.
    ///
    /// # Errors
    ///
    /// Returns an error when:
    /// - The old HRID doesn't exist
    /// - The new HRID already exists
    /// - The new HRID kind is not allowed by configuration
    /// - Another file is already at the new location
    pub fn rename_requirement(
        &mut self,
        old_hrid: &Hrid,
        new_hrid: &Hrid,
    ) -> Result<Vec<Hrid>, RenameRequirementError> {
        // Check kind is allowed
        if !self.config.is_kind_allowed(new_hrid.kind()) {
            return Err(RenameRequirementError::DisallowedKind {
                kind: new_hrid.kind().to_string(),
            });
        }

        // Conflicts between loaded requirements are left for the tree to
        // report, since it can name the requirement.
        let new_path = self.canonical_path_for(new_hrid);
        if self.tree.find_by_hrid(old_hrid).is_some()
            && self.tree.find_by_hrid(new_hrid).is_none()
            && self.would_overwrite(&new_path, self.path_for(old_hrid))
        {
            return Err(RenameRequirementError::DestinationOccupied { path: new_path });
        }
        if self.is_excluded(&new_path) {
            return Err(RenameRequirementError::ExcludedPath { path: new_path });
        }

        // Perform rename in tree (this updates all parent references)
        let (uuid, children_uuids) = self.tree.rename_requirement(old_hrid, new_hrid)?;

        // Update file path mapping. The new path is registered even when no
        // old path was recorded (e.g. a requirement added and renamed before
        // ever being flushed) so the old file is always reconciled on flush.
        if let Some(old_path) = self.paths.remove(&uuid) {
            self.deletions.insert(old_path);
        }
        self.paths.insert(uuid, new_path);

        // Mark the renamed requirement as dirty
        self.dirty.insert(uuid);

        // Mark all children as dirty (their parent HRID changed in frontmatter)
        for child_uuid in &children_uuids {
            self.dirty.insert(*child_uuid);
        }

        // Collect children HRIDs for reporting
        let children_hrids: Vec<Hrid> = children_uuids
            .iter()
            .filter_map(|uuid| self.tree.hrid(*uuid).cloned())
            .collect();

        Ok(children_hrids)
    }

    /// Checks that a requirement can be moved to a new file path, without
    /// changing anything.
    ///
    /// Returns the normalised path and the HRID the requirement would have.
    ///
    /// # Errors
    ///
    /// Returns an error in the same cases as [`Self::move_requirement`].
    pub fn check_move_requirement(
        &self,
        hrid: &Hrid,
        new_path: PathBuf,
    ) -> Result<(PathBuf, Hrid), MoveRequirementError> {
        use crate::storage::path_parser::hrid_from_path;

        if self.tree.find_by_hrid(hrid).is_none() {
            return Err(MoveRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        }

        let path = self.loadable_path(new_path)?;

        let new_hrid = hrid_from_path(&path, &self.root, &self.config).map_err(|reason| {
            MoveRequirementError::InvalidPath {
                path: path.clone(),
                reason,
            }
        })?;
        if !self.config.is_kind_allowed(new_hrid.kind()) {
            return Err(MoveRequirementError::DisallowedKind {
                kind: new_hrid.kind().to_string(),
            });
        }

        // Checked before the file, since this error can name the requirement.
        if &new_hrid != hrid && self.tree.find_by_hrid(&new_hrid).is_some() {
            return Err(RenameError::HridExists(new_hrid).into());
        }
        if self.would_overwrite(&path, self.path_for(hrid)) {
            return Err(MoveRequirementError::DestinationOccupied { path });
        }
        if self.is_excluded(&path) {
            return Err(MoveRequirementError::ExcludedPath { path });
        }

        Ok((path, new_hrid))
    }

    /// Normalise a path to one below the root, checking that a requirement
    /// stored there would be loaded.
    fn loadable_path(&self, path: PathBuf) -> Result<PathBuf, MoveRequirementError> {
        let absolute = lexical_absolute(&path);
        let Ok(relative) = absolute.strip_prefix(lexical_absolute(&self.root)) else {
            return Err(MoveRequirementError::OutsideRoot {
                path,
                root: self.root.clone(),
            });
        };

        if relative
            .extension()
            .is_none_or(|extension| extension != "md")
        {
            return Err(MoveRequirementError::NotMarkdown { path });
        }

        let mut directory = self.root.clone();
        for component in relative.parent().into_iter().flat_map(Path::components) {
            directory.push(component);
            // The loader skips `.req` and doesn't follow symlinks.
            if component.as_os_str() == ".req" || directory.is_symlink() {
                return Err(MoveRequirementError::UnloadedDirectory { path, directory });
            }
        }

        Ok(self.root.join(relative))
    }

    /// Moves a requirement to a new file path.
    ///
    /// This method:
    /// - Moves the file to the new location
    /// - Extracts the HRID from the new path
    /// - If the HRID changed, updates it (like rename)
    /// - Marks the requirement and optionally its children as dirty
    ///
    /// # Errors
    ///
    /// Returns an error when:
    /// - The HRID doesn't exist
    /// - The new path is somewhere requirements are not loaded from: outside
    ///   the root, not a `.md` file, or in a directory the loader skips
    /// - The new path does not correspond to a valid HRID
    /// - The kind of the new HRID is not allowed by configuration
    /// - The new path would create an HRID conflict
    /// - Another file is already at the new path
    pub fn move_requirement(
        &mut self,
        hrid: &Hrid,
        new_path: PathBuf,
    ) -> Result<Option<Vec<Hrid>>, MoveRequirementError> {
        // Find the requirement
        let Some(view) = self.tree.find_by_hrid(hrid) else {
            return Err(MoveRequirementError::NotFound {
                hrid: hrid.clone(),
                digits: self.config.digits(),
            });
        };
        let uuid = *view.uuid;

        let (new_path, new_hrid) = self.check_move_requirement(hrid, new_path)?;

        // Check if HRID changed
        let children_updated = if &new_hrid == hrid {
            None
        } else {
            // HRID changed - perform rename
            let (_, children_uuids) = self.tree.rename_requirement(hrid, &new_hrid)?;

            // Collect children HRIDs
            let children_hrids: Vec<Hrid> = children_uuids
                .iter()
                .filter_map(|uuid| self.tree.hrid(*uuid).cloned())
                .collect();

            // Mark children as dirty
            for child_uuid in &children_uuids {
                self.dirty.insert(*child_uuid);
            }

            Some(children_hrids)
        };

        // Update file path mapping
        if let Some(old_path) = self.paths.remove(&uuid) {
            // Mark old file for deletion
            self.deletions.insert(old_path);
        }

        // Set new path
        self.paths.insert(uuid, new_path);

        // Mark the requirement as dirty
        self.dirty.insert(uuid);

        Ok(children_updated)
    }
}

/// Split user-provided content into a title (from a leading `#` heading, if
/// any) and a body.
fn split_title_and_body(content: String) -> (String, String) {
    if let Some(first_line_end) = content.find('\n') {
        let first_line = &content[..first_line_end];
        if first_line.trim_start().starts_with('#') {
            // Has a heading - extract title and body
            let after_hashes = first_line.trim_start_matches('#').trim();
            let title = after_hashes.to_string();
            // Skip newline after heading but preserve indentation in body
            let body = content[first_line_end + 1..].to_string();
            // Trim only empty lines from start/end, preserve indentation
            let body = trim_empty_lines(&body);
            (title, body)
        } else {
            // No heading
            (String::new(), content)
        }
    } else {
        // Single line - check if it's a heading
        let trimmed = content.trim();
        if trimmed.starts_with('#') {
            let after_hashes = trimmed.trim_start_matches('#').trim();
            (after_hashes.to_string(), String::new())
        } else {
            (String::new(), content)
        }
    }
}

/// Load a template for the given HRID from the `.req/templates/` directory.
///
/// This checks for templates in order of specificity:
/// 1. Full HRID prefix with namespace (e.g., `.req/templates/AUTH-USR.md`)
/// 2. KIND only (e.g., `.req/templates/USR.md`)
///
/// Returns an empty string if no template is found.
fn load_template(root: &Path, hrid: &Hrid) -> String {
    let templates_dir = root.join(".req").join("templates");

    // Try full prefix first (e.g., "AUTH-USR.md")
    let full_prefix = hrid.prefix();
    let full_path = templates_dir.join(format!("{full_prefix}.md"));

    if full_path.exists()
        && let Ok(content) = std::fs::read_to_string(&full_path)
    {
        tracing::debug!("Loaded template from {}", full_path.display());
        return content;
    }

    // Fall back to KIND only (e.g., "USR.md")
    let kind = hrid.kind();
    let kind_path = templates_dir.join(format!("{kind}.md"));

    if kind_path.exists()
        && let Ok(content) = std::fs::read_to_string(&kind_path)
    {
        tracing::debug!("Loaded template from {}", kind_path.display());
        return content;
    }

    tracing::debug!(
        "No template found for HRID {}, checked {} and {}",
        hrid.display(3),
        full_path.display(),
        kind_path.display()
    );
    String::new()
}

#[cfg(test)]
mod tests {
    use super::{super::setup_temp_directory, *};

    #[test]
    fn can_add_requirement() {
        let (_tmp, mut dir) = setup_temp_directory();
        let r1 = dir.add_requirement("REQ", String::new()).unwrap();

        dir.flush().expect("flush should succeed");

        assert_eq!(r1.hrid().display(3).to_string(), "REQ-001");

        let loaded = Directory::new(dir.root.clone()).unwrap();
        assert_eq!(*loaded.find_by_hrid(r1.hrid()).unwrap().uuid, r1.uuid());
    }

    #[test]
    fn can_add_multiple_requirements_with_incrementing_id() {
        let (_tmp, mut dir) = setup_temp_directory();
        let r1 = dir.add_requirement("REQ", String::new()).unwrap();
        let r2 = dir.add_requirement("REQ", String::new()).unwrap();

        dir.flush().expect("flush should succeed");

        assert_eq!(r1.hrid().display(3).to_string(), "REQ-001");
        assert_eq!(r2.hrid().display(3).to_string(), "REQ-002");
    }

    #[test]
    fn can_link_two_requirements() {
        let (_tmp, mut dir) = setup_temp_directory();
        let parent = dir.add_requirement("SYS", String::new()).unwrap();
        let child = dir.add_requirement("USR", String::new()).unwrap();
        dir.flush().expect("flush should succeed");

        let mut reloaded = Directory::new(dir.root.clone()).unwrap();
        reloaded
            .link_requirement(child.hrid(), parent.hrid())
            .unwrap();
        reloaded.flush().unwrap();

        let updated = Directory::new(dir.root.clone()).unwrap();
        let parents = updated.find_by_hrid(child.hrid()).unwrap().parents;
        assert_eq!(parents.len(), 1);
        assert_eq!(parents[0].0, parent.uuid());
        assert_eq!(&parents[0].1.hrid, parent.hrid());
    }

    #[test]
    fn add_requirement_rejects_disallowed_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Create config with allowed_kinds
        std::fs::create_dir_all(root.join(".req")).unwrap();
        std::fs::write(
            root.join(".req/config.toml"),
            "_version = \"1\"\nallowed_kinds = [\"USR\", \"SYS\"]\n",
        )
        .unwrap();

        let mut dir = Directory::new(root.to_path_buf()).unwrap();

        // Try to add a requirement with a disallowed kind
        let result = dir.add_requirement("REQ", "# Test".to_string());

        // Should fail with DisallowedKind error
        assert!(result.is_err());
        let error = result.unwrap_err();
        match error {
            AddRequirementError::DisallowedKind { kind, .. } => {
                assert_eq!(kind, "REQ");
            }
            _ => panic!("Expected DisallowedKind error, got: {error:?}"),
        }
    }

    #[test]
    fn add_requirement_allows_configured_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Create config with allowed_kinds
        std::fs::create_dir_all(root.join(".req")).unwrap();
        std::fs::write(
            root.join(".req/config.toml"),
            "_version = \"1\"\nallowed_kinds = [\"USR\", \"SYS\"]\n",
        )
        .unwrap();

        let mut dir = Directory::new(root.to_path_buf()).unwrap();

        // Try to add a requirement with an allowed kind
        let result = dir.add_requirement("USR", "# Test".to_string());

        // Should succeed
        assert!(result.is_ok());
    }

    #[test]
    fn add_namespaced_requirements_increments_ids_correctly() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let mut dir = Directory::new(root.to_path_buf()).unwrap();

        // Add first namespaced requirement
        let req1 = dir
            .add_requirement_with_namespace(
                vec!["SYSTEM".to_string(), "AUTH".to_string()],
                "USR",
                "# First requirement".to_string(),
            )
            .unwrap();

        // Add second namespaced requirement with same namespace and kind
        let req2 = dir
            .add_requirement_with_namespace(
                vec!["SYSTEM".to_string(), "AUTH".to_string()],
                "USR",
                "# Second requirement".to_string(),
            )
            .unwrap();

        // Verify IDs are different and incrementing
        assert_eq!(req1.hrid().display(3).to_string(), "SYSTEM-AUTH-USR-001");
        assert_eq!(req2.hrid().display(3).to_string(), "SYSTEM-AUTH-USR-002");

        // Verify both can be flushed without error
        assert!(dir.flush().is_ok());
    }

    #[test]
    fn update_requirement_changes_content_and_persists() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir
            .add_requirement("REQ", "# Old title\n\nOld body".to_string())
            .unwrap();
        dir.flush().unwrap();

        let changed = dir
            .update_requirement(
                req.hrid(),
                Some("New title".to_string()),
                Some("New body".to_string()),
                Some(["tag1".to_string()].into()),
            )
            .unwrap();
        assert!(changed);
        dir.flush().unwrap();

        let reloaded = Directory::new(dir.root.clone()).unwrap();
        let updated = reloaded.requirement_by_hrid(req.hrid()).unwrap();
        assert_eq!(updated.title(), "New title");
        assert_eq!(updated.body(), "New body");
        assert_eq!(updated.tags(), &BTreeSet::from(["tag1".to_string()]));
        // Identity is preserved across content updates.
        assert_eq!(updated.uuid(), req.uuid());
    }

    #[test]
    fn update_requirement_leaves_omitted_fields_unchanged() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir
            .add_requirement("REQ", "# Title\n\nBody".to_string())
            .unwrap();
        dir.flush().unwrap();

        let changed = dir
            .update_requirement(req.hrid(), Some("Renamed".to_string()), None, None)
            .unwrap();
        assert!(changed);
        dir.flush().unwrap();

        let reloaded = Directory::new(dir.root.clone()).unwrap();
        let updated = reloaded.requirement_by_hrid(req.hrid()).unwrap();
        assert_eq!(updated.title(), "Renamed");
        assert_eq!(updated.body(), "Body");
    }

    #[test]
    fn update_requirement_reports_no_change() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir
            .add_requirement("REQ", "# Title\n\nBody".to_string())
            .unwrap();
        dir.flush().unwrap();

        let changed = dir
            .update_requirement(req.hrid(), Some("Title".to_string()), None, None)
            .unwrap();
        assert!(!changed);
    }

    #[test]
    fn update_requirement_body_marks_child_links_suspect() {
        let (_tmp, mut dir) = setup_temp_directory();
        let parent = dir
            .add_requirement("SYS", "# Parent\n\nOriginal".to_string())
            .unwrap();
        let child = dir.add_requirement("USR", "# Child".to_string()).unwrap();
        dir.link_requirement(child.hrid(), parent.hrid()).unwrap();
        dir.flush().unwrap();

        let mut dir = Directory::new(dir.root.clone()).unwrap();
        assert_eq!(dir.suspect_links(), vec![]);

        dir.update_requirement(parent.hrid(), None, Some("Changed".to_string()), None)
            .unwrap();

        let suspects = dir.suspect_links();
        assert_eq!(suspects.len(), 1);
        assert_eq!(&suspects[0].child_hrid, child.hrid());
        assert_eq!(&suspects[0].parent_hrid, parent.hrid());
    }

    #[test]
    fn update_requirement_rejects_multiline_title() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir
            .add_requirement("REQ", "# Title\n\nBody".to_string())
            .unwrap();

        let error = dir
            .update_requirement(
                req.hrid(),
                Some("Line one\nLine two".to_string()),
                None,
                None,
            )
            .unwrap_err();
        assert!(matches!(error, UpdateRequirementError::MultilineTitle));
    }

    #[test]
    fn update_requirement_normalizes_to_round_trippable_content() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir
            .add_requirement("REQ", "# Title\n\nBody".to_string())
            .unwrap();
        dir.flush().unwrap();

        dir.update_requirement(
            req.hrid(),
            Some("  Padded title  ".to_string()),
            Some("\n\nPadded body\n\n".to_string()),
            None,
        )
        .unwrap();
        dir.flush().unwrap();

        // The stored values match what a reload from disk produces.
        let view = dir.find_by_hrid(req.hrid()).unwrap();
        let (in_memory_title, in_memory_body) = (view.title.to_string(), view.body.to_string());
        let reloaded = Directory::new(dir.root.clone()).unwrap();
        let reloaded_view = reloaded.find_by_hrid(req.hrid()).unwrap();
        assert_eq!(reloaded_view.title, in_memory_title);
        assert_eq!(reloaded_view.body, in_memory_body);
        assert_eq!(in_memory_title, "Padded title");
        assert_eq!(in_memory_body, "Padded body");
    }

    #[test]
    fn update_requirement_unknown_hrid_errors() {
        let (_tmp, mut dir) = setup_temp_directory();
        let missing: Hrid = "REQ-999".parse().unwrap();
        let error = dir
            .update_requirement(&missing, Some("Title".to_string()), None, None)
            .unwrap_err();
        assert!(matches!(error, UpdateRequirementError::NotFound { hrid, .. } if hrid == missing));
    }

    fn setup_directory_with_config(setting: &str) -> (tempfile::TempDir, Directory) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".req")).unwrap();
        std::fs::write(
            tmp.path().join(".req/config.toml"),
            format!("_version = \"1\"\n{setting}\n"),
        )
        .unwrap();
        let dir = Directory::new(tmp.path().to_path_buf()).unwrap();
        (tmp, dir)
    }

    #[test]
    fn delete_requirement_errors() {
        let (_tmp, mut dir) = setup_directory_with_config("digits = 4");
        let parent = dir.add_requirement("SYS", "# Parent".to_string()).unwrap();
        let child = dir.add_requirement("USR", "# Child".to_string()).unwrap();
        dir.link_requirement(child.hrid(), parent.hrid()).unwrap();

        // Messages use the configured digits, not a hardcoded width.
        let error = dir.delete_requirement(parent.hrid()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Cannot delete SYS-0001: requirement has 1 children"
        );
        assert!(matches!(
            error,
            DeleteRequirementError::HasChildren { child_count: 1, .. }
        ));

        let missing: Hrid = "REQ-999".parse().unwrap();
        for result in [
            dir.delete_requirement(&missing),
            dir.delete_and_orphan(&missing),
        ] {
            let error = result.unwrap_err();
            assert_eq!(error.to_string(), "Requirement REQ-0999 not found");
            assert!(matches!(error, DeleteRequirementError::NotFound { .. }));
        }
    }

    #[test]
    fn rename_requirement_errors() {
        let (_tmp, mut dir) = setup_directory_with_config("allowed_kinds = [\"USR\"]");
        let first = dir.add_requirement("USR", "# A".to_string()).unwrap();
        let second = dir.add_requirement("USR", "# B".to_string()).unwrap();

        let error = dir
            .rename_requirement(first.hrid(), &"SYS-001".parse().unwrap())
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "Kind 'SYS' is not allowed by configuration"
        );
        assert!(matches!(error, RenameRequirementError::DisallowedKind { kind } if kind == "SYS"));

        let error = dir
            .rename_requirement(first.hrid(), second.hrid())
            .unwrap_err();
        assert!(matches!(
            error,
            RenameRequirementError::Rename(RenameError::HridExists(hrid)) if &hrid == second.hrid()
        ));
    }

    #[test]
    fn move_requirement_errors() {
        let (_tmp, mut dir) = setup_temp_directory();
        let first = dir.add_requirement("USR", "# A".to_string()).unwrap();
        let second = dir.add_requirement("USR", "# B".to_string()).unwrap();

        let missing: Hrid = "REQ-999".parse().unwrap();
        let error = dir
            .move_requirement(&missing, dir.root.join("REQ-001.md"))
            .unwrap_err();
        assert!(matches!(error, MoveRequirementError::NotFound { hrid, .. } if hrid == missing));

        let bad_path = dir.root.join("nonsense.md");
        let error = dir
            .move_requirement(first.hrid(), bad_path.clone())
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "Failed to parse HRID from path: Invalid HRID format: nonsense"
        );
        assert!(
            matches!(error, MoveRequirementError::InvalidPath { path, .. } if path == bad_path)
        );

        let error = dir
            .move_requirement(first.hrid(), dir.canonical_path_for(second.hrid()))
            .unwrap_err();
        assert!(matches!(
            error,
            MoveRequirementError::Rename(RenameError::HridExists(hrid)) if &hrid == second.hrid()
        ));
    }

    /// USR-001 and its child SYS-001, saved to disk.
    fn setup_for_move(setting: &str) -> (tempfile::TempDir, Directory) {
        let (tmp, mut dir) = setup_directory_with_config(setting);
        let parent = dir.add_requirement("USR", "# A".to_string()).unwrap();
        let child = dir.add_requirement("SYS", "# B".to_string()).unwrap();
        dir.link_requirement(child.hrid(), parent.hrid()).unwrap();
        dir.flush().unwrap();
        (tmp, dir)
    }

    /// Check that moving USR-001 is refused and changes nothing.
    #[track_caller]
    fn assert_move_refused(dir: &mut Directory, path: &Path) -> MoveRequirementError {
        let hrid: Hrid = "USR-001".parse().unwrap();
        let old_path = dir.path_for(&hrid).unwrap().to_path_buf();

        let error = dir.move_requirement(&hrid, path.to_path_buf()).unwrap_err();

        assert_eq!(dir.path_for(&hrid), Some(old_path.as_path()));
        assert_eq!(dir.flush().unwrap(), []);
        assert!(old_path.exists());
        let reloaded = Directory::new(dir.root.clone()).unwrap();
        assert_eq!(reloaded.children_of(&hrid).len(), 1);
        error
    }

    #[test]
    fn move_refuses_paths_that_would_not_be_loaded() {
        for (setting, valid) in [
            ("allowed_kinds = [\"USR\", \"SYS\"]", "USR-002"),
            (
                "allowed_kinds = [\"USR\", \"SYS\"]\nsubfolders_are_namespaces = true",
                "USR/002",
            ),
        ] {
            let (_tmp, mut dir) = setup_for_move(setting);
            let root = dir.root.clone();

            let error =
                assert_move_refused(&mut dir, &root.join(valid.replace("USR", "FOO") + ".md"));
            assert!(
                matches!(error, MoveRequirementError::DisallowedKind { kind } if kind == "FOO")
            );

            for extension in ["", ".txt", ".MD"] {
                let path = root.join(format!("{valid}{extension}"));
                let error = assert_move_refused(&mut dir, &path);
                assert!(matches!(error, MoveRequirementError::NotMarkdown { .. }));
            }

            let error = assert_move_refused(&mut dir, &root.join(format!("../{valid}.md")));
            assert!(matches!(error, MoveRequirementError::OutsideRoot { .. }));

            for folder in [".req", "a/../.req/templates"] {
                let path = root.join(format!("{folder}/{valid}.md"));
                let error = assert_move_refused(&mut dir, &path);
                assert!(matches!(
                    error,
                    MoveRequirementError::UnloadedDirectory { .. }
                ));
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn move_refuses_symlinked_directories() {
        let (_tmp, mut dir) = setup_for_move("");
        let target = tempfile::tempdir().unwrap();
        let link = dir.root.join("link");
        std::os::unix::fs::symlink(target.path(), &link).unwrap();

        let error = assert_move_refused(&mut dir, &link.join("USR-002.md"));
        assert!(matches!(
            error,
            MoveRequirementError::UnloadedDirectory { directory, .. } if directory == link
        ));
    }

    #[test]
    fn move_normalises_the_path() {
        for (setting, path, normalised) in [
            ("", "a/../b/USR-002.md", "b/USR-002.md"),
            ("", "a.md/USR-002.md", "a.md/USR-002.md"),
            // The current path, spelled differently.
            ("", "a/../USR-001.md", "USR-001.md"),
            (
                "subfolders_are_namespaces = true",
                "a/../b/USR/002.md",
                "b/USR/002.md",
            ),
        ] {
            let (_tmp, mut dir) = setup_for_move(setting);
            let hrid: Hrid = "USR-001".parse().unwrap();
            let uuid = *dir.find_by_hrid(&hrid).unwrap().uuid;

            dir.move_requirement(&hrid, dir.root.join(path)).unwrap();
            dir.flush().unwrap();

            let reloaded = Directory::new(dir.root.clone()).unwrap();
            assert_eq!(reloaded.paths[&uuid], dir.root.join(normalised));
            assert_eq!(reloaded.requirements().count(), 2);
        }
    }

    /// A directory where `USR-001.md` exists but was skipped on load because
    /// it could not be parsed.
    fn setup_with_skipped_file() -> (tempfile::TempDir, Directory, PathBuf) {
        let (tmp, _) = setup_directory_with_config("allow_unrecognised = true");
        let skipped = tmp.path().join("USR-001.md");
        std::fs::write(&skipped, "not a requirement").unwrap();
        let dir = Directory::new(tmp.path().to_path_buf()).unwrap();
        (tmp, dir, skipped)
    }

    #[test]
    fn excluded_paths_are_refused() {
        let (_tmp, mut dir) = setup_directory_with_config("exclude = [\"SYS-*.md\"]");

        assert!(matches!(
            dir.add_requirement("SYS", "# New".to_string()),
            Err(AddRequirementError::ExcludedPath { path }) if path == dir.root.join("SYS-001.md")
        ));
        assert_eq!(dir.flush().unwrap(), []);

        let usr = dir.add_requirement("USR", "# New".to_string()).unwrap();
        assert!(matches!(
            dir.rename_requirement(usr.hrid(), &"SYS-001".parse().unwrap()),
            Err(RenameRequirementError::ExcludedPath { .. })
        ));
        assert!(matches!(
            dir.move_requirement(usr.hrid(), dir.root.join("SYS-001.md")),
            Err(MoveRequirementError::ExcludedPath { .. })
        ));
        assert!(dir.find_by_hrid(usr.hrid()).is_some());
    }

    #[test]
    fn excluded_files_are_not_overwritten() {
        let (tmp, _) = setup_directory_with_config("exclude = [\"USR-001.md\"]");
        let excluded = tmp.path().join("USR-001.md");
        std::fs::write(&excluded, "keep").unwrap();
        let mut dir = Directory::new(tmp.path().to_path_buf()).unwrap();

        let added = dir.add_requirement("USR", "# New".to_string()).unwrap();
        dir.flush().unwrap();
        assert_eq!(added.hrid(), &"USR-002".parse().unwrap());
        assert!(matches!(
            dir.rename_requirement(added.hrid(), &"USR-001".parse().unwrap()),
            Err(RenameRequirementError::DestinationOccupied { .. })
        ));
        assert!(matches!(
            dir.move_requirement(added.hrid(), excluded.clone()),
            Err(MoveRequirementError::DestinationOccupied { .. })
        ));

        // A misplaced requirement that belongs at the excluded path.
        let misplaced = tmp.path().join("misplaced.md");
        let content = std::fs::read_to_string(tmp.path().join("USR-002.md")).unwrap();
        std::fs::remove_file(tmp.path().join("USR-002.md")).unwrap();
        std::fs::write(&misplaced, content.replace("USR-002", "USR-001")).unwrap();
        let mut dir = Directory::new(tmp.path().to_path_buf()).unwrap();
        assert!(matches!(
            dir.sync_paths(),
            Err(crate::storage::directory::SyncPathsError::WouldOverwrite { .. })
        ));

        assert_eq!(std::fs::read_to_string(excluded).unwrap(), "keep");
        assert!(misplaced.exists());
    }

    #[test]
    fn add_requirement_skips_ids_used_by_unloaded_files() {
        let (_tmp, mut dir, skipped) = setup_with_skipped_file();

        let added = dir.add_requirement("USR", "# New".to_string()).unwrap();
        dir.flush().unwrap();

        assert_eq!(added.hrid(), &"USR-002".parse().unwrap());
        assert_eq!(
            std::fs::read_to_string(skipped).unwrap(),
            "not a requirement"
        );
    }

    #[test]
    fn rename_and_move_refuse_to_overwrite_unloaded_files() {
        let (_tmp, mut dir, skipped) = setup_with_skipped_file();
        let hrid = dir
            .add_requirement("SYS", "# New".to_string())
            .unwrap()
            .hrid()
            .clone();
        dir.flush().unwrap();

        assert!(matches!(
            dir.rename_requirement(&hrid, &"USR-001".parse().unwrap()),
            Err(RenameRequirementError::DestinationOccupied { path }) if path == skipped
        ));
        assert!(matches!(
            dir.move_requirement(&hrid, skipped.clone()),
            Err(MoveRequirementError::DestinationOccupied { path }) if path == skipped
        ));

        // The refused changes leave nothing behind to flush.
        assert_eq!(dir.flush().unwrap(), []);
        assert!(dir.find_by_hrid(&hrid).is_some());
        assert_eq!(
            std::fs::read_to_string(skipped).unwrap(),
            "not a requirement"
        );
    }

    #[test]
    fn rename_can_reuse_a_path_queued_for_deletion() {
        let (_tmp, mut dir) = setup_temp_directory();
        let first = dir.add_requirement("USR", "# A".to_string()).unwrap();
        let second = dir.add_requirement("USR", "# B".to_string()).unwrap();
        dir.flush().unwrap();

        dir.rename_requirement(first.hrid(), &"USR-003".parse().unwrap())
            .unwrap();
        dir.rename_requirement(second.hrid(), first.hrid()).unwrap();
        dir.flush().unwrap();

        let reloaded = Directory::new(dir.root.clone()).unwrap();
        assert_eq!(reloaded.requirements().count(), 2);
    }

    #[test]
    fn add_requirement_records_path() {
        let (_tmp, mut dir) = setup_temp_directory();
        let req = dir.add_requirement("REQ", String::new()).unwrap();

        let expected = dir.canonical_path_for(req.hrid());
        assert_eq!(dir.path_for(req.hrid()), Some(expected.as_path()));
    }
}
