//! Requirement snapshots used by the list command.

use std::{collections::HashMap, ops::Index, path::PathBuf};

use jiff::Timestamp;
use req_core::{Directory, Hrid, Outline};
use uuid::Uuid;

use super::row::Direction;

/// Parsed requirement snapshot used for listing.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub(super) uuid: Uuid,
    pub(super) hrid: Hrid,
    pub(super) title: String,
    pub(super) tags: Vec<String>,
    pub(super) created: Timestamp,
    /// Empty unless it was asked for.
    pub(super) content: String,
    pub(super) parents: Vec<LinkRef>,
    pub(super) children: Vec<LinkRef>,
    pub(super) path: PathBuf,
}

/// A reference to a related requirement (parent or child).
#[derive(Debug, Clone)]
pub(super) struct LinkRef {
    pub(super) uuid: Uuid,
    pub(super) hrid: Hrid,
}

impl LinkRef {
    pub(super) const fn new(uuid: Uuid, hrid: Hrid) -> Self {
        Self { uuid, hrid }
    }
}

/// All requirements, with the lookups needed to walk the graph.
pub(super) struct Entries {
    list: Vec<Entry>,
    index_by_uuid: HashMap<Uuid, usize>,
}

impl Entries {
    /// Reading the content of every requirement is slow, so it is optional.
    pub(super) fn collect(directory: &Directory, with_content: bool) -> anyhow::Result<Self> {
        let digits = directory.config().digits();
        let mut list: Vec<_> = directory
            .requirements()
            .map(|requirement| entry_from_requirement(directory, requirement))
            .collect();
        if with_content {
            for (entry, requirement) in list.iter_mut().zip(directory.read_all()?) {
                entry.content = format!(
                    "# {} {}\n\n{}",
                    entry.hrid.display(digits),
                    entry.title,
                    requirement.body()
                );
            }
        }
        Ok(Self::new(list))
    }

    /// Index a list of entries and fill in their children from the parent
    /// links.
    pub(super) fn new(mut list: Vec<Entry>) -> Self {
        list.sort_by(|a, b| a.hrid.cmp(&b.hrid));
        for entry in &mut list {
            entry.parents.sort_by(|a, b| a.hrid.cmp(&b.hrid));
        }

        let index_by_uuid: HashMap<Uuid, usize> = list
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.uuid, index))
            .collect();

        for index in 0..list.len() {
            let child = LinkRef::new(list[index].uuid, list[index].hrid.clone());
            for parent in list[index].parents.clone() {
                if let Some(&parent) = index_by_uuid.get(&parent.uuid) {
                    list[parent].children.push(child.clone());
                }
            }
        }

        Self {
            list,
            index_by_uuid,
        }
    }

    pub(super) const fn len(&self) -> usize {
        self.list.len()
    }

    /// The index of the requirement with the given HRID.
    pub(super) fn find(&self, hrid: &Hrid) -> Option<usize> {
        self.list.iter().position(|entry| entry.hrid == *hrid)
    }

    /// The indices of an entry's parents or children, skipping any that don't
    /// exist.
    pub(super) fn related(
        &self,
        index: usize,
        direction: Direction,
    ) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let links: &[LinkRef] = match direction {
            Direction::Up => &self.list[index].parents,
            Direction::Down => &self.list[index].children,
            Direction::None => &[],
        };
        links
            .iter()
            .filter_map(|link| self.index_by_uuid.get(&link.uuid).copied())
    }
}

impl Index<usize> for Entries {
    type Output = Entry;

    fn index(&self, index: usize) -> &Entry {
        &self.list[index]
    }
}

fn entry_from_requirement(directory: &Directory, requirement: &Outline) -> Entry {
    let parents = directory
        .parents(requirement.uuid)
        .into_iter()
        .map(|link| LinkRef::new(link.uuid, link.hrid.clone()))
        .collect::<Vec<_>>();

    let tags = requirement.tags.iter().cloned().collect::<Vec<_>>();
    let path = directory.path_for(&requirement.hrid).map_or_else(
        || directory.canonical_path_for(&requirement.hrid),
        std::path::Path::to_path_buf,
    );

    Entry {
        uuid: requirement.uuid,
        hrid: requirement.hrid.clone(),
        title: requirement.title.clone(),
        tags,
        created: requirement.created,
        content: String::new(),
        parents,
        children: Vec::new(),
        path,
    }
}
