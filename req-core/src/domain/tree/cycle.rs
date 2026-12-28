//! Cycle detection and prevention for the requirement graph.

use std::{collections::VecDeque, iter};

use rustc_hash::{FxBuildHasher, FxHashMap};
use uuid::Uuid;

use super::{CycleError, Tree};
use crate::domain::Hrid;

/// Vertex coloring state for cycle detection using the three-color DFS
/// algorithm.
///
/// This implements a standard graph algorithm for detecting cycles in directed
/// graphs. The three states track DFS traversal:
///
/// - **Gray**: The node is currently being visited (appears in the current
///   recursion stack). A back edge to a Gray node indicates a cycle.
/// - **Black**: The node has been completely processed (finished recursing on
///   all descendants). A back edge to a Black node is a cross edge, not a
///   cycle.
/// - **Unvisited**: Nodes not in the map have never been visited.
///
/// # Algorithm
///
/// This is the standard three-color depth-first search algorithm:
/// 1. Mark node Gray when entering (push to recursion stack)
/// 2. Recursively visit unvisited neighbors
/// 3. If we encounter a Gray ancestor, we've found a cycle (back edge)
/// 4. Mark node Black when leaving (pop from recursion stack)
///
/// This allows us to detect cycles in a single O(V+E) pass while simultaneously
/// extracting the complete cycle paths (e.g., `[A, B, C, A]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DfsColorForDetection {
    /// Node is currently being visited (on the recursion stack).
    /// A back edge to a Gray node indicates a cycle.
    Gray,
    /// Node has been completely finished. Edges to Black nodes are cross edges,
    /// not cycles.
    Black,
    // Unvisited nodes are represented by the absence of an entry in the HashMap.
}

impl Tree {
    /// Detect all cycles in the requirement graph using three-color depth-first
    /// search.
    ///
    /// Returns a list of cycles, where each cycle is represented as a path of
    /// HRIDs that forms a loop (e.g., `vec![USR-001, SYS-002, USR-001]`).
    ///
    /// # Algorithm
    ///
    /// Uses the standard three-color DFS algorithm to detect back edges in
    /// O(V+E) time. When a back edge to a Gray ancestor is found, the full
    /// cycle path is extracted and deduplicated before being added to the
    /// result.
    ///
    /// # Example
    ///
    /// If the graph has edges: `A→B→C→A`, this returns `vec![vec![A, B, C, A]]`
    #[must_use]
    pub fn detect_cycles(&self) -> Vec<Vec<Hrid>> {
        let mut colors = FxHashMap::with_capacity_and_hasher(self.outlines.len(), FxBuildHasher);
        let mut cycles = Vec::new();

        // Start DFS from each unvisited node to ensure we find all cycles
        for start_node in self.uuids.values() {
            if !colors.contains_key(start_node) {
                self.dfs_detect_cycles(*start_node, &mut colors, &mut cycles);
            }
        }

        cycles
    }

    /// Iterative helper for three-color DFS cycle detection.
    ///
    /// Each stack frame holds a node and its unvisited parents, so deep parent
    /// chains cannot overflow the call stack. The current DFS path is
    /// maintained to extract full cycle information when back edges (edges to
    /// Gray nodes) are found.
    fn dfs_detect_cycles(
        &self,
        start: Uuid,
        colors: &mut FxHashMap<Uuid, DfsColorForDetection>,
        cycles: &mut Vec<Vec<Hrid>>,
    ) {
        use self::DfsColorForDetection::{Black, Gray};

        let mut path: Vec<Uuid> = vec![start];
        let mut stack = vec![(start, self.parent_uuids(start))];
        colors.insert(start, Gray);

        while let Some((node, parents)) = stack.last_mut() {
            let node = *node;
            let Some(parent_uuid) = parents.next() else {
                // All outgoing edges visited: mark Black and leave the node.
                colors.insert(node, Black);
                path.pop();
                stack.pop();
                continue;
            };

            match colors.get(&parent_uuid) {
                Some(Gray) => {
                    // Back edge found! This node is an ancestor in the current
                    // path. Extract and record the cycle.
                    if let Some(pos) = path.iter().position(|&u| u == parent_uuid) {
                        let cycle_path: Vec<Hrid> = path[pos..]
                            .iter()
                            .chain(std::iter::once(&parent_uuid))
                            .filter_map(|&uuid| self.hrid(uuid).cloned())
                            .collect();
                        if !cycle_path.is_empty()
                            && !cycles.iter().any(|c| Self::cycles_equal(c, &cycle_path))
                        {
                            cycles.push(cycle_path);
                        }
                    }
                }
                Some(Black) => {
                    // Already processed this subtree, skip (cross edge)
                }
                None => {
                    // Unvisited node, descend
                    colors.insert(parent_uuid, Gray);
                    path.push(parent_uuid);
                    stack.push((parent_uuid, self.parent_uuids(parent_uuid)));
                }
            }
        }
    }

    /// Check if two cycles are equivalent (same HRIDs, possibly rotated).
    ///
    /// Cycle paths are closed walks (`[A, B, C, A]`): the comparison drops the
    /// closing element that repeats the start, then tests whether one sequence
    /// is a rotation of the other.
    fn cycles_equal(a: &[Hrid], b: &[Hrid]) -> bool {
        fn open(cycle: &[Hrid]) -> &[Hrid] {
            match cycle {
                [rest @ .., last] if rest.first() == Some(last) => rest,
                _ => cycle,
            }
        }

        let a = open(a);
        let b = open(b);
        if a.len() != b.len() {
            return false;
        }
        a.is_empty()
            || (0..b.len()).any(|offset| (0..a.len()).all(|i| a[i] == b[(offset + i) % b.len()]))
    }

    /// Check that a link from `child` to `parent` would not close a cycle.
    pub(super) fn check_would_create_cycle(
        &self,
        child: Uuid,
        parent: Uuid,
    ) -> Result<(), CycleError> {
        self.find_path(parent, child).map_or(Ok(()), |path| {
            let path = iter::once(child)
                .chain(path)
                .filter_map(|uuid| self.hrid(uuid).cloned())
                .collect();
            Err(CycleError { path })
        })
    }

    /// Find the shortest chain of parent links between two requirements,
    /// including both.
    fn find_path(&self, from: Uuid, to: Uuid) -> Option<Vec<Uuid>> {
        // The requirement that each one was reached from.
        let mut previous = FxHashMap::default();
        let mut pending = VecDeque::from([from]);
        while let Some(uuid) = pending.pop_front() {
            if uuid == to {
                let mut path: Vec<_> =
                    iter::successors(Some(to), |uuid| (*uuid != from).then(|| previous[uuid]))
                        .collect();
                path.reverse();
                return Some(path);
            }
            for parent in self.parent_uuids(uuid) {
                previous.entry(parent).or_insert_with(|| {
                    pending.push_back(parent);
                    uuid
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Parent, Requirement};

    fn hrid(id: usize) -> Hrid {
        format!("USR-{id:03}").parse().unwrap()
    }

    /// Insert `USR-<id>`, without checking its links for cycles.
    fn insert(tree: &mut Tree, id: usize, parents: &[usize]) {
        let uuid = |id: usize| Uuid::from_u128(id as u128);
        let mut outline = Requirement::new(hrid(id), String::new(), String::new())
            .outline()
            .clone();
        outline.uuid = uuid(id);
        outline.parents = parents
            .iter()
            .map(|&id| {
                let parent = Parent {
                    hrid: hrid(id),
                    fingerprint: String::new(),
                };
                (uuid(id), parent)
            })
            .collect();
        tree.insert(outline).unwrap();
    }

    #[test]
    fn detect_cycles_finds_direct_cycle() {
        let mut tree = Tree::default();
        insert(&mut tree, 1, &[2]);
        insert(&mut tree, 2, &[1]);

        assert_eq!(tree.detect_cycles(), [[1, 2, 1].map(hrid)]);
    }

    #[test]
    fn links_that_would_close_a_cycle_are_rejected() {
        // 1 → 2 → 3 → 4, with a shortcut 1 → 3
        let mut tree = Tree::default();
        insert(&mut tree, 1, &[2, 3]);
        insert(&mut tree, 2, &[3]);
        insert(&mut tree, 3, &[4]);
        insert(&mut tree, 4, &[]);
        insert(&mut tree, 5, &[]);

        for (child, parent, expected) in [
            (2, 1, Some(vec![2, 1, 2])),
            (4, 1, Some(vec![4, 1, 3, 4])),
            (4, 4, Some(vec![4, 4])),
            (5, 1, None),
            (1, 5, None),
            (1, 4, None),
        ] {
            let result = tree
                .check_would_create_cycle(Uuid::from_u128(child), Uuid::from_u128(parent))
                .map_err(|error| error.path);
            let expected = expected.map(|ids| ids.into_iter().map(hrid).collect::<Vec<_>>());
            assert_eq!(result.err(), expected, "{child} → {parent}");
        }
    }

    #[test]
    fn cycles_equal_detects_wrapped_rotations() {
        fn cycle(ids: &[&str]) -> Vec<Hrid> {
            ids.iter().map(|s| s.parse().unwrap()).collect()
        }

        // The same cycle recorded from different entry points: rotations that
        // wrap around the start must compare equal.
        let from_a = cycle(&["USR-001", "USR-002", "USR-003", "USR-001"]);
        let from_b = cycle(&["USR-002", "USR-003", "USR-001", "USR-002"]);
        let from_c = cycle(&["USR-003", "USR-001", "USR-002", "USR-003"]);
        assert!(Tree::cycles_equal(&from_a, &from_b));
        assert!(Tree::cycles_equal(&from_a, &from_c));

        // Same length and membership but opposite direction: not equal.
        let reversed = cycle(&["USR-001", "USR-003", "USR-002", "USR-001"]);
        assert!(!Tree::cycles_equal(&from_a, &reversed));

        // Self-loops.
        assert!(Tree::cycles_equal(
            &cycle(&["USR-001", "USR-001"]),
            &cycle(&["USR-001", "USR-001"])
        ));
        assert!(!Tree::cycles_equal(
            &cycle(&["USR-001", "USR-001"]),
            &cycle(&["USR-002", "USR-002"])
        ));
    }

    #[test]
    fn detect_cycles_survives_deep_chains() {
        // A linear parent chain deep enough to overflow the call stack if
        // cycle detection were recursive.
        const DEPTH: usize = 20_000;

        let mut tree = Tree::default();
        for i in 1..=DEPTH {
            insert(&mut tree, i, &[i + 1]);
        }

        assert_eq!(tree.detect_cycles(), Vec::<Vec<Hrid>>::new());
    }
}
