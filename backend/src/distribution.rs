//! Distributes the learning units of a group over its lesson blocks (concept,
//! J6; data model, D-J1 to D-J4). Always computed, never stored.

/// For every block the index of its learning unit, `None` after the last
/// unit. `durations` are those of the blocks that are not cancelled, in
/// order. A block belongs to the unit whose quota its first lesson falls
/// into (D-J2).
pub fn units_of_blocks(quotas: &[i32], durations: &[i32]) -> Vec<Option<usize>> {
    let mut unit = 0;
    let mut unit_end = quotas.first().copied().map_or(0, i64::from);
    let mut lesson = 0;
    durations
        .iter()
        .map(|&duration| {
            while unit < quotas.len() && lesson >= unit_end {
                unit += 1;
                unit_end += quotas.get(unit).copied().map_or(0, i64::from);
            }
            lesson += i64::from(duration);
            (unit < quotas.len()).then_some(unit)
        })
        .collect()
}

/// For every learning unit the lessons that do not fit into `lesson_budget`
/// any more (D-J3).
pub fn missing_lessons(quotas: &[i32], lesson_budget: i64) -> Vec<i64> {
    let mut end = 0;
    quotas
        .iter()
        .map(|&quota| {
            let quota = i64::from(quota);
            end += quota;
            (end - lesson_budget).clamp(0, quota)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_belong_to_the_unit_of_their_first_lesson() {
        // The blocks start at lessons 0, 2, 4 and 6, the units at 0 and 3.
        assert_eq!(
            units_of_blocks(&[3, 3], &[2, 2, 2, 2]),
            [Some(0), Some(0), Some(1), None]
        );
    }

    #[test]
    fn rounding_does_not_add_up() {
        // Ten units of 3 lessons in blocks of 2 end after 15 blocks.
        let units = units_of_blocks(&[3; 10], &[2; 16]);
        assert_eq!(units[14], Some(9));
        assert_eq!(units[15], None);
    }

    #[test]
    fn a_unit_within_a_block_gets_none() {
        assert_eq!(units_of_blocks(&[1, 1, 2], &[3, 1]), [Some(0), Some(2)]);
        assert_eq!(missing_lessons(&[1, 1, 2], 4), [0, 0, 0]);
    }

    #[test]
    fn nothing_to_distribute() {
        assert_eq!(units_of_blocks(&[], &[2]), [None]);
        assert!(units_of_blocks(&[5], &[]).is_empty());
    }

    #[test]
    fn lessons_beyond_the_budget_are_missing() {
        assert_eq!(missing_lessons(&[4, 4, 4], 6), [0, 2, 4]);
        assert_eq!(missing_lessons(&[4, 4], 8), [0, 0]);
    }
}
