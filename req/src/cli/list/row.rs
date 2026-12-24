//! Row production: graph traversal, sorting, and pagination.

use std::{
    cmp::Ordering,
    collections::{HashSet, VecDeque},
};

use super::{entry::Entries, filter::Filters, SortField};

/// Relationship of a row to the primary targets.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub(super) enum Direction {
    None,
    Up,
    Down,
}

/// A single result row: an entry index plus its relationship to the targets.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub(super) index: usize,
    pub(super) direction: Direction,
    pub(super) depth: usize,
}

pub(super) fn produce_base_rows(
    entries: &Entries,
    filters: &Filters,
    targets: &[usize],
) -> Vec<Row> {
    targets
        .iter()
        .filter(|&&index| filters.matches(&entries[index]))
        .map(|&index| Row {
            index,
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
pub(super) fn produce_direction_rows(
    entries: &Entries,
    filters: &Filters,
    targets: &[usize],
    direction: Direction,
    limit: usize,
) -> Vec<Row> {
    let mut rows = traverse(entries, targets, direction, limit);
    rows.retain(|row| filters.matches(&entries[row.index]));
    rows
}

/// Rows for the tree view, parents before their children. Each requirement is
/// shown once. Without targets, the tree starts from requirements that have no
/// parents.
pub(super) fn produce_tree_rows(
    entries: &Entries,
    filters: &Filters,
    targets: &[usize],
    limit: usize,
) -> Vec<Row> {
    let roots: Vec<usize> = if targets.is_empty() {
        (0..entries.len())
            .filter(|&index| entries[index].parents.is_empty())
            .collect()
    } else {
        targets.to_vec()
    };

    let mut rows = Vec::new();
    let mut seen = HashSet::new();

    // Depth-first. Rows are pushed in reverse so that they are popped in order.
    let mut stack: Vec<(usize, usize)> = roots.into_iter().rev().map(|index| (index, 0)).collect();
    while let Some((index, depth)) = stack.pop() {
        if !seen.insert(index) {
            continue;
        }

        rows.push(Row {
            index,
            direction: if depth == 0 {
                Direction::None
            } else {
                Direction::Down
            },
            depth,
        });

        if depth < limit {
            stack.extend(
                entries
                    .related(index, Direction::Down)
                    .rev()
                    .filter(|&child| filters.matches(&entries[child]) || depth + 1 < limit)
                    .map(|child| (child, depth + 1)),
            );
        }
    }

    rows.retain(|row| row.depth == 0 || filters.matches(&entries[row.index]));
    rows
}

/// Add the requirements around each row, up to `depth` links away.
pub(super) fn augment_with_context(
    entries: &Entries,
    mut rows: Vec<Row>,
    depth: usize,
) -> Vec<Row> {
    let mut seen: HashSet<usize> = rows.iter().map(|row| row.index).collect();

    let mut related = Vec::new();
    for row in &rows {
        for direction in [Direction::Up, Direction::Down] {
            related.extend(traverse(entries, &[row.index], direction, depth));
        }
    }

    rows.extend(related.into_iter().filter(|row| seen.insert(row.index)));
    rows
}

/// Walk breadth-first from the targets, up to `limit` links away. The targets
/// are not included unless they are related to each other.
fn traverse(entries: &Entries, targets: &[usize], direction: Direction, limit: usize) -> Vec<Row> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();

    let mut queue: VecDeque<(usize, usize)> = targets
        .iter()
        .flat_map(|&target| entries.related(target, direction))
        .map(|index| (index, 1))
        .collect();
    while let Some((index, depth)) = queue.pop_front() {
        if !seen.insert(index) {
            continue;
        }

        rows.push(Row {
            index,
            direction,
            depth,
        });

        if depth < limit {
            queue.extend(
                entries
                    .related(index, direction)
                    .map(|next| (next, depth + 1)),
            );
        }
    }

    rows
}

pub(super) fn apply_sort(rows: &mut [Row], entries: &Entries, field: SortField, digits: usize) {
    let hrid = |row: &Row| entries[row.index].hrid.display(digits).to_string();

    rows.sort_by(|a, b| {
        let (entry_a, entry_b) = (&entries[a.index], &entries[b.index]);
        match field {
            SortField::Hrid => Ordering::Equal,
            SortField::Kind => entry_a.hrid.kind().cmp(entry_b.hrid.kind()),
            SortField::Title => entry_a.title.cmp(&entry_b.title),
            SortField::Created => entry_a.created.cmp(&entry_b.created),
        }
        .then_with(|| hrid(a).cmp(&hrid(b)))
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
    mut rows: Vec<Row>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Vec<Row> {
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
        super::fixtures::{entries, no_filters, CHILD, LEAF, ROOT, SIBLING},
        *,
    };

    /// Each row as (index, depth).
    fn positions(rows: &[Row]) -> Vec<(usize, usize)> {
        rows.iter().map(|row| (row.index, row.depth)).collect()
    }

    fn kind_filter(kind: &str) -> Filters {
        Filters {
            kinds: vec![kind.to_string()],
            ..no_filters()
        }
    }

    #[test]
    fn direction_rows_follow_links_up_to_the_limit() {
        let entries = entries();
        let rows = |target, direction, limit| {
            positions(&produce_direction_rows(
                &entries,
                &no_filters(),
                &[target],
                direction,
                limit,
            ))
        };

        assert_eq!(rows(LEAF, Direction::Up, 1), [(CHILD, 1)]);
        assert_eq!(rows(LEAF, Direction::Up, 9), [(CHILD, 1), (ROOT, 2)]);
        assert_eq!(rows(ROOT, Direction::Down, 1), [(CHILD, 1), (SIBLING, 1)]);
        assert_eq!(
            rows(ROOT, Direction::Down, 9),
            [(CHILD, 1), (SIBLING, 1), (LEAF, 2)]
        );
    }

    #[test]
    fn direction_rows_are_filtered_after_walking() {
        // The leaf is only reachable through a requirement that is filtered
        // out.
        let entries = entries();
        let filters = kind_filter("usr");
        let rows = produce_direction_rows(&entries, &filters, &[ROOT], Direction::Down, 9);
        assert_eq!(positions(&rows), [(LEAF, 2)]);
    }

    #[test]
    fn tree_rows_put_children_below_their_parent() {
        let entries = entries();
        let rows = |targets: &[usize], limit| {
            positions(&produce_tree_rows(&entries, &no_filters(), targets, limit))
        };

        let all = [(ROOT, 0), (CHILD, 1), (LEAF, 2), (SIBLING, 1)];
        assert_eq!(rows(&[], usize::MAX), all);
        assert_eq!(rows(&[ROOT], usize::MAX), all);
        assert_eq!(rows(&[], 1), [(ROOT, 0), (CHILD, 1), (SIBLING, 1)]);
        assert_eq!(rows(&[CHILD], usize::MAX), [(CHILD, 0), (LEAF, 1)]);
    }

    #[test]
    fn context_adds_each_neighbour_once() {
        let entries = entries();
        let base = produce_base_rows(&entries, &no_filters(), &[CHILD, SIBLING]);
        let rows = augment_with_context(&entries, base, 1);
        assert_eq!(
            positions(&rows),
            [(CHILD, 0), (SIBLING, 0), (ROOT, 1), (LEAF, 1)]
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
        let entries = entries();
        for (field, expected) in [
            (SortField::Hrid, [ROOT, CHILD, SIBLING, LEAF]),
            (SortField::Kind, [ROOT, CHILD, SIBLING, LEAF]),
            (SortField::Title, [CHILD, LEAF, ROOT, SIBLING]),
            (SortField::Created, [LEAF, SIBLING, CHILD, ROOT]),
        ] {
            let mut rows =
                produce_base_rows(&entries, &no_filters(), &[SIBLING, LEAF, CHILD, ROOT]);
            apply_sort(&mut rows, &entries, field, 3);
            let order: Vec<_> = rows.iter().map(|row| row.index).collect();
            assert_eq!(order, expected, "{field:?}");
        }
    }

    #[test]
    fn apply_offset_limit_slices_rows() {
        let rows = produce_base_rows(&entries(), &no_filters(), &[0, 1, 2]);

        let truncated = apply_offset_limit(rows.clone(), Some(1), Some(1));
        assert_eq!(truncated.len(), 1);
        assert_eq!(truncated[0].index, 1);

        let cleared = apply_offset_limit(rows, Some(5), None);
        assert!(cleared.is_empty());
    }

    #[test]
    fn resolve_depth_zero_becomes_unbounded() {
        assert_eq!(resolve_depth(Some(0), 2), usize::MAX);
        assert_eq!(resolve_depth(None, 3), 3);
    }
}
