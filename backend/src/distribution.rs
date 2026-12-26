//! Distributes the learning units of a group over its lesson blocks (concept,
//! J6, W5; data model, D-J1 to D-J4 and D-N5 to D-N9). Always computed, never
//! stored.

use std::collections::HashMap;

use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::{
    entity::{
        learning_unit,
        lesson_block::{self, Status},
        lesson_record,
    },
    error::ApiError,
};

/// What the distribution needs to know about a block.
#[derive(Debug, Clone, Copy)]
pub enum Lessons {
    /// Without a record: follows the plan.
    Planned(i32),
    /// With a record: the unit it names, or `None` without a learning unit.
    Held(i32, Option<usize>),
}

/// Result of the distribution. Units are given by their index.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Distribution {
    /// The unit of each block. `None` without a learning unit and after the
    /// last one.
    pub units: Vec<Option<usize>>,
    /// Lessons of each unit that no block has used. They do not fit into
    /// the school year any more (D-J3).
    pub remaining: Vec<i64>,
    /// Lessons held for units that had none left (D-N6).
    pub overrun: i64,
}

/// Walks through the blocks in order and lets each use up lessons of its
/// unit. If the unit has fewer left than the block lasts, the rest is taken
/// from the units after it, so rounding does not add up (D-J2, D-N6).
pub fn distribute(quotas: &[i32], blocks: &[Lessons]) -> Distribution {
    let mut remaining: Vec<i64> = quotas.iter().copied().map(i64::from).collect();
    let mut overrun = 0;
    let units = blocks
        .iter()
        .map(|&block| {
            let (duration, unit) = match block {
                Lessons::Planned(duration) => {
                    (duration, remaining.iter().position(|&lessons| lessons > 0))
                }
                Lessons::Held(duration, unit) => (duration, unit),
            };
            let mut lessons = i64::from(duration);
            if let Some(unit) = unit {
                if remaining[unit] == 0 {
                    overrun += lessons;
                } else {
                    for left in &mut remaining[unit..] {
                        let used = lessons.min(*left);
                        *left -= used;
                        lessons -= used;
                    }
                }
            }
            unit
        })
        .collect();
    Distribution {
        units,
        remaining,
        overrun,
    }
}

/// The annual plan of a learning group on its blocks.
#[derive(Debug, Default)]
pub struct GroupPlan {
    /// In the order of the plan.
    pub units: Vec<learning_unit::Model>,
    /// Blocks that are not cancelled, in order.
    pub blocks: Vec<lesson_block::Model>,
    /// By block id.
    pub records: HashMap<i32, lesson_record::Model>,
    pub distribution: Distribution,
}

impl GroupPlan {
    fn new(
        units: Vec<learning_unit::Model>,
        blocks: Vec<lesson_block::Model>,
        records: HashMap<i32, lesson_record::Model>,
    ) -> Self {
        let mut plan = Self {
            units,
            blocks,
            records,
            distribution: Distribution::default(),
        };
        plan.distribution = plan.distribute_first(plan.blocks.len());
        plan
    }

    /// The distribution over the first `count` blocks only.
    fn distribute_first(&self, count: usize) -> Distribution {
        let quotas: Vec<_> = self.units.iter().map(|unit| unit.lesson_quota).collect();
        let blocks: Vec<_> = self.blocks[..count]
            .iter()
            .map(|block| match self.records.get(&block.id) {
                None => Lessons::Planned(block.duration),
                Some(record) => {
                    let unit = record
                        .learning_unit_id
                        .and_then(|id| self.units.iter().position(|unit| unit.id == id));
                    Lessons::Held(block.duration, unit)
                }
            })
            .collect();
        distribute(&quotas, &blocks)
    }

    /// Every block with its learning unit: the recorded or the planned one.
    pub fn blocks_with_units(
        &self,
    ) -> impl Iterator<Item = (&lesson_block::Model, Option<&learning_unit::Model>)> {
        self.blocks
            .iter()
            .zip(&self.distribution.units)
            .map(|(block, unit)| (block, unit.map(|unit| &self.units[unit])))
    }

    /// Lessons available for the plan: those of all blocks, except for
    /// blocks held without a learning unit (D-B6, D-N7).
    pub fn lesson_budget(&self) -> i64 {
        self.blocks
            .iter()
            .filter(|block| {
                self.records
                    .get(&block.id)
                    .is_none_or(|record| record.learning_unit_id.is_some())
            })
            .map(|block| i64::from(block.duration))
            .sum()
    }

    /// Lessons the plan needs: all quotas and what was held beyond them
    /// (D-N9).
    pub fn planned_lessons(&self) -> i64 {
        let quotas: i64 = self
            .units
            .iter()
            .map(|unit| i64::from(unit.lesson_quota))
            .sum();
        quotas + self.distribution.overrun
    }

    /// The quota a unit has if it is finished with this block (D-N8).
    pub fn quota_if_finished(&self, unit_id: i32, block_id: i32) -> Option<i32> {
        let unit = self.units.iter().position(|unit| unit.id == unit_id)?;
        let block = self.blocks.iter().position(|block| block.id == block_id)?;
        let remaining = self.distribute_first(block + 1).remaining[unit];
        Some(self.units[unit].lesson_quota - i32::try_from(remaining).ok()?)
    }
}

/// The plans of learning groups, by group id. Every group has one, even if
/// it is empty.
pub async fn plans_of(
    db: &impl ConnectionTrait,
    group_ids: Vec<i32>,
) -> Result<HashMap<i32, GroupPlan>, ApiError> {
    let mut units: HashMap<i32, Vec<learning_unit::Model>> = HashMap::new();
    for unit in learning_unit::Entity::find()
        .filter(learning_unit::Column::LearningGroupId.is_in(group_ids.iter().copied()))
        .order_by_asc(learning_unit::Column::Position)
        .order_by_asc(learning_unit::Column::Id)
        .all(db)
        .await?
    {
        units.entry(unit.learning_group_id).or_default().push(unit);
    }

    let mut blocks: HashMap<i32, Vec<lesson_block::Model>> = HashMap::new();
    let mut records: HashMap<i32, HashMap<i32, lesson_record::Model>> = HashMap::new();
    for (block, record) in lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids.iter().copied()))
        .filter(lesson_block::Column::Status.ne(Status::Cancelled))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .find_also_related(lesson_record::Entity)
        .all(db)
        .await?
    {
        let group_id = block.learning_group_id;
        if let Some(record) = record {
            records
                .entry(group_id)
                .or_default()
                .insert(block.id, record);
        }
        blocks.entry(group_id).or_default().push(block);
    }

    Ok(group_ids
        .into_iter()
        .map(|id| {
            let plan = GroupPlan::new(
                units.remove(&id).unwrap_or_default(),
                blocks.remove(&id).unwrap_or_default(),
                records.remove(&id).unwrap_or_default(),
            );
            (id, plan)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{Lessons::*, *};

    /// Units of the blocks, as numbers from 1. 0 means none.
    fn units(result: &Distribution) -> Vec<usize> {
        result
            .units
            .iter()
            .map(|unit| unit.map_or(0, |unit| unit + 1))
            .collect()
    }

    #[test]
    fn blocks_belong_to_the_unit_of_their_first_lesson() {
        // The blocks start at lessons 0, 2, 4 and 6, the units at 0 and 3.
        let result = distribute(&[3, 3], &[Planned(2); 4]);
        assert_eq!(units(&result), [1, 1, 2, 0]);
        assert_eq!(result.remaining, [0, 0]);
    }

    #[test]
    fn rounding_does_not_add_up() {
        // Ten units of 3 lessons in blocks of 2 end after 15 blocks.
        let result = distribute(&[3; 10], &[Planned(2); 16]);
        assert_eq!(result.units[14], Some(9));
        assert_eq!(result.units[15], None);
    }

    #[test]
    fn a_unit_within_a_block_gets_none() {
        let result = distribute(&[1, 1, 2], &[Planned(3), Planned(1)]);
        assert_eq!(units(&result), [1, 3]);
        assert_eq!(result.remaining, [0, 0, 0]);
    }

    #[test]
    fn nothing_to_distribute() {
        assert_eq!(units(&distribute(&[], &[Planned(2)])), [0]);
        assert_eq!(distribute(&[5], &[]).remaining, [5]);
    }

    #[test]
    fn lessons_beyond_the_budget_remain() {
        assert_eq!(distribute(&[4, 4, 4], &[Planned(6)]).remaining, [0, 2, 4]);
    }

    #[test]
    fn holding_blocks_as_planned_changes_nothing() {
        let quotas = [3, 3, 1, 1, 4];
        let planned = distribute(&quotas, &[Planned(2); 7]);
        for held in 1..=7 {
            let blocks: Vec<_> = (0..7)
                .map(|i| match i < held {
                    true => Held(2, planned.units[i]),
                    false => Planned(2),
                })
                .collect();
            assert_eq!(distribute(&quotas, &blocks), planned);
        }
    }

    #[test]
    fn lessons_held_early_are_missing_later() {
        // The second block belongs to unit 2, which then needs one less.
        let result = distribute(
            &[4, 4],
            &[
                Planned(2),
                Held(2, Some(1)),
                Planned(2),
                Planned(2),
                Planned(2),
            ],
        );
        assert_eq!(units(&result), [1, 2, 1, 2, 0]);
        assert_eq!(result.overrun, 0);
    }

    #[test]
    fn a_unit_that_takes_longer_moves_the_others() {
        let result = distribute(
            &[2, 4],
            &[Planned(2), Held(2, Some(0)), Planned(2), Planned(2)],
        );
        assert_eq!(units(&result), [1, 1, 2, 2]);
        assert_eq!(result.overrun, 2);
    }

    #[test]
    fn blocks_without_a_unit_move_the_plan() {
        let result = distribute(&[2, 2], &[Held(2, None), Planned(2), Planned(2)]);
        assert_eq!(units(&result), [0, 1, 2]);
    }
}
