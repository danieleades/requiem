//! Row production: graph traversal, sorting, and pagination.

use std::{
    cmp::Ordering,
    collections::{HashSet, VecDeque},
};

use req_core::{Directory, Outline};

use super::{SortField, filter::Selection};

/// Relationship of a row to the primary targets.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub(super) enum Direction {
    None,
    Up,
    Down,
}

/// A single result row: a requirement and its relationship to the targets.
#[derive(Debug, Clone)]
pub(super) struct Row<'a> {
    pub(super) outline: &'a Outline,
    pub(super) direction: Direction,
    pub(super) depth: usize,
}

/// The parents or children of a requirement, skipping any that don't exist.
fn related<'a>(
    directory: &'a Directory,
    outline: &Outline,
    direction: Direction,
) -> Vec<&'a Outline> {
    match direction {
        Direction::Up => directory
            .parents(outline.uuid)
            .into_iter()
            .filter_map(|link| directory.find_by_uuid(link.uuid))
            .collect(),
        Direction::Down => directory.children(outline.uuid),
        Direction::None => Vec::new(),
    }
}

pub(super) fn produce_base_rows<'a>(
    selection: &Selection,
    targets: &[&'a Outline],
) -> Vec<Row<'a>> {
    targets
        .iter()
        .filter(|outline| selection.contains(outline))
        .map(|&outline| Row {
            outline,
            direction: Direction::None,
            depth: 0,
        })
        .collect()
}

/// Resolve the `--depth` option, where 0 means unlimited.
pub(super) fn resolve_depth(depth: Option<usize>, default: usize) -> usize {
    depth.map_or(default, |value| if value == 0 { usize::MAX } else { value })
}

/// Rows for the requirements related to the targets in one direction.
pub(super) fn produce_direction_rows<'a>(
    directory: &'a Directory,
    selection: &Selection,
    targets: &[&Outline],
    direction: Direction,
    limit: usize,
) -> Vec<Row<'a>> {
    let mut rows = traverse(directory, targets, direction, limit);
    rows.retain(|row| selection.contains(row.outline));
    rows
}

/// Rows for the tree view, parents before their children. Each requirement is
/// shown once. Without targets, the tree starts from requirements whose
/// parents, if any, don't exist.
pub(super) fn produce_tree_rows<'a>(
    directory: &'a Directory,
    selection: &Selection,
    targets: &[&'a Outline],
    limit: usize,
) -> Vec<Row<'a>> {
    let roots = if targets.is_empty() {
        directory
            .requirements()
            .filter(|outline| related(directory, outline, Direction::Up).is_empty())
            .collect()
    } else {
        targets.to_vec()
    };

    let mut rows = Vec::new();
    let mut seen = HashSet::new();

    // Depth-first. Rows are pushed in reverse so that they are popped in order.
    let mut stack: Vec<_> = roots.into_iter().rev().map(|root| (root, 0)).collect();
    while let Some((outline, depth)) = stack.pop() {
        if !seen.insert(outline.uuid) {
            continue;
        }

        rows.push(Row {
            outline,
            direction: if depth == 0 {
                Direction::None
            } else {
                Direction::Down
            },
            depth,
        });

        if depth < limit {
            stack.extend(
                related(directory, outline, Direction::Down)
                    .into_iter()
                    .rev()
                    .filter(|child| selection.contains(child) || depth + 1 < limit)
                    .map(|child| (child, depth + 1)),
            );
        }
    }

    rows.retain(|row| row.depth == 0 || selection.contains(row.outline));
    rows
}

/// Add the requirements around each row, up to `depth` links away.
pub(super) fn augment_with_context<'a>(
    directory: &'a Directory,
    mut rows: Vec<Row<'a>>,
    depth: usize,
) -> Vec<Row<'a>> {
    let mut seen: HashSet<_> = rows.iter().map(|row| row.outline.uuid).collect();

    let mut related = Vec::new();
    for row in &rows {
        for direction in [Direction::Up, Direction::Down] {
            related.extend(traverse(directory, &[row.outline], direction, depth));
        }
    }

    rows.extend(
        related
            .into_iter()
            .filter(|row| seen.insert(row.outline.uuid)),
    );
    rows
}

/// Walk breadth-first from the targets, up to `limit` links away. The targets
/// are not included unless they are related to each other.
fn traverse<'a>(
    directory: &'a Directory,
    targets: &[&Outline],
    direction: Direction,
    limit: usize,
) -> Vec<Row<'a>> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();

    let mut queue: VecDeque<_> = targets
        .iter()
        .flat_map(|target| related(directory, target, direction))
        .map(|outline| (outline, 1))
        .collect();
    while let Some((outline, depth)) = queue.pop_front() {
        if !seen.insert(outline.uuid) {
            continue;
        }

        rows.push(Row {
            outline,
            direction,
            depth,
        });

        if depth < limit {
            queue.extend(
                related(directory, outline, direction)
                    .into_iter()
                    .map(|next| (next, depth + 1)),
            );
        }
    }

    rows
}

pub(super) fn apply_sort(rows: &mut [Row], field: SortField) {
    rows.sort_by(|a, b| {
        let (outline_a, outline_b) = (a.outline, b.outline);
        match field {
            SortField::Hrid => Ordering::Equal,
            SortField::Kind => outline_a.hrid.kind().cmp(outline_b.hrid.kind()),
            SortField::Title => outline_a.title.cmp(&outline_b.title),
            SortField::Created => outline_a.created.cmp(&outline_b.created),
        }
        .then_with(|| outline_a.hrid.cmp(&outline_b.hrid))
        .then_with(|| a.depth.cmp(&b.depth))
    });
}

/// Number of rows cut off by the limit, not counting rows skipped by
/// `--offset`.
pub(super) fn truncation_count(
    total_rows: usize,
    offset: Option<usize>,
    limit: Option<usize>,
) -> usize {
    let remaining = total_rows.saturating_sub(offset.unwrap_or(0));
    limit.map_or(0, |limit| remaining.saturating_sub(limit))
}

pub(super) fn apply_offset_limit(
    mut rows: Vec<Row<'_>>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Vec<Row<'_>> {
    if let Some(off) = offset {
        if off < rows.len() {
            rows = rows.into_iter().skip(off).collect();
        } else {
            rows.clear();
        }
    }

    if let Some(max) = limit {
        rows.truncate(max);
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            filter::Filters,
            fixtures::{CHILD, LEAF, ROOT, SIBLING, find, store},
        },
        *,
    };

    /// Each row as (HRID, depth).
    fn positions(rows: &[Row]) -> Vec<(String, usize)> {
        rows.iter()
            .map(|row| (row.outline.hrid.display(3).to_string(), row.depth))
            .collect()
    }

    fn expected(rows: &[(&str, usize)]) -> Vec<(String, usize)> {
        rows.iter()
            .map(|(hrid, depth)| ((*hrid).to_string(), *depth))
            .collect()
    }

    fn base_rows<'a>(directory: &'a Directory, hrids: &[&str]) -> Vec<Row<'a>> {
        let targets: Vec<_> = hrids.iter().map(|hrid| find(directory, hrid)).collect();
        produce_base_rows(&Selection::All, &targets)
    }

    #[test]
    fn direction_rows_follow_links_up_to_the_limit() {
        let (_tmp, directory) = store();
        for (target, direction, limit, rows) in [
            (LEAF, Direction::Up, 1, &[(CHILD, 1)][..]),
            (LEAF, Direction::Up, 9, &[(CHILD, 1), (ROOT, 2)]),
            (ROOT, Direction::Down, 1, &[(CHILD, 1), (SIBLING, 1)]),
            (
                ROOT,
                Direction::Down,
                9,
                &[(CHILD, 1), (SIBLING, 1), (LEAF, 2)],
            ),
        ] {
            let targets = [find(&directory, target)];
            let actual =
                produce_direction_rows(&directory, &Selection::All, &targets, direction, limit);
            assert_eq!(positions(&actual), expected(rows), "{target} {direction:?}");
        }
    }

    #[test]
    fn direction_rows_are_filtered_after_walking() {
        // The leaf is only reachable through a requirement that is filtered
        // out.
        let (_tmp, directory) = store();
        let filters = Filters {
            kinds: vec!["usr".to_string()],
            ..Filters::default()
        };
        let selection = filters.select(&directory).unwrap();
        let targets = [find(&directory, ROOT)];
        let rows = produce_direction_rows(&directory, &selection, &targets, Direction::Down, 9);
        assert_eq!(positions(&rows), expected(&[(LEAF, 2)]));
    }

    #[test]
    fn tree_rows_put_children_below_their_parent() {
        let (_tmp, directory) = store();
        let all = &[(ROOT, 0), (CHILD, 1), (LEAF, 2), (SIBLING, 1)][..];
        for (targets, limit, rows) in [
            (&[][..], usize::MAX, all),
            (&[ROOT], usize::MAX, all),
            (&[], 1, &[(ROOT, 0), (CHILD, 1), (SIBLING, 1)]),
            (&[CHILD], usize::MAX, &[(CHILD, 0), (LEAF, 1)]),
        ] {
            let outlines: Vec<_> = targets.iter().map(|hrid| find(&directory, hrid)).collect();
            let actual = produce_tree_rows(&directory, &Selection::All, &outlines, limit);
            assert_eq!(positions(&actual), expected(rows), "{targets:?} {limit}");
        }
    }

    #[test]
    fn context_adds_each_neighbour_once() {
        let (_tmp, directory) = store();
        let rows = augment_with_context(&directory, base_rows(&directory, &[CHILD, SIBLING]), 1);
        assert_eq!(
            positions(&rows),
            expected(&[(CHILD, 0), (SIBLING, 0), (ROOT, 1), (LEAF, 1)])
        );
    }

    #[test]
    fn truncation_count_accounts_for_offset() {
        // 10 rows, no offset, limit 4: 6 cut off.
        assert_eq!(truncation_count(10, None, Some(4)), 6);
        // 10 rows, skip 3, limit 4: rows 4-7 shown, 3 cut off.
        assert_eq!(truncation_count(10, Some(3), Some(4)), 3);
        // Offset past the end: nothing left to cut off.
        assert_eq!(truncation_count(10, Some(20), Some(4)), 0);
        // Unlimited: never truncated.
        assert_eq!(truncation_count(10, Some(3), None), 0);
    }

    #[test]
    fn apply_sort_orders_by_each_field() {
        let (_tmp, directory) = store();
        for (field, order) in [
            (SortField::Hrid, [ROOT, CHILD, SIBLING, LEAF]),
            (SortField::Kind, [ROOT, CHILD, SIBLING, LEAF]),
            (SortField::Title, [CHILD, LEAF, ROOT, SIBLING]),
            (SortField::Created, [LEAF, SIBLING, CHILD, ROOT]),
        ] {
            let mut rows = base_rows(&directory, &[SIBLING, LEAF, CHILD, ROOT]);
            apply_sort(&mut rows, field);
            assert_eq!(
                positions(&rows),
                expected(&order.map(|hrid| (hrid, 0))),
                "{field:?}"
            );
        }
    }

    #[test]
    fn apply_offset_limit_slices_rows() {
        let (_tmp, directory) = store();
        let rows = base_rows(&directory, &[ROOT, CHILD, SIBLING]);

        let truncated = apply_offset_limit(rows.clone(), Some(1), Some(1));
        assert_eq!(positions(&truncated), expected(&[(CHILD, 0)]));

        let cleared = apply_offset_limit(rows, Some(5), None);
        assert!(cleared.is_empty());
    }

    #[test]
    fn resolve_depth_zero_becomes_unbounded() {
        assert_eq!(resolve_depth(Some(0), 2), usize::MAX);
        assert_eq!(resolve_depth(None, 3), 3);
    }
}
