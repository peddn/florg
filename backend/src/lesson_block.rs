//! Lesson blocks: generated from school days and timetables, and kept in
//! step with them (concept Z3 to Z7; data model D-B1 to D-B6).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use chrono::{Datelike, NaiveDate};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    sea_query::Expr,
};
use serde::Serialize;

use crate::{
    AppState, calendar,
    db::now,
    entity::{
        learning_group,
        lesson_block::{self, Origin, Status},
        timetable, timetable_entry,
    },
    error::ApiError,
    learning_group::find_group,
    school_year::{find_year, free_ranges},
    timetable::{entries_of, school_weeks_of, timetables_of},
};

/// Rows per statement. Databases limit the number of values in one.
const CHUNK: usize = 500;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new().route("/learning-groups/{id}/lesson-blocks", get(list))
}

/// How many blocks a change to timetables or school days touched.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BlockChanges {
    created: usize,
    changed: usize,
    removed: usize,
}

/// An answer together with what the change did to the lesson blocks.
#[derive(Serialize)]
pub struct WithBlockChanges<T> {
    #[serde(flatten)]
    pub data: T,
    pub block_changes: BlockChanges,
}

#[derive(Serialize)]
struct BlockList {
    /// Lessons of all blocks that are not cancelled (D-B6).
    lesson_budget: i64,
    blocks: Vec<Block>,
}

#[derive(Serialize)]
struct Block {
    id: i32,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
    status: Status,
    cancel_reason: Option<String>,
    origin: Origin,
    /// 1 = week A, 2 = week B. `None` without an A/B cycle on that day.
    cycle_week: Option<i32>,
}

/// Learning group, day and first lesson. Identifies a block.
type BlockKey = (i32, NaiveDate, i32);

/// The timetable valid on a day: the last one that has started.
/// `timetables` are sorted by their first day.
fn timetable_on(timetables: &[timetable::Model], day: NaiveDate) -> Option<&timetable::Model> {
    timetables
        .iter()
        .rev()
        .find(|table| table.valid_from <= day)
}

/// Week of the A/B cycle on a day, `None` if every week is the same.
fn cycle_week_on(
    timetable: &timetable::Model,
    school_weeks: &[NaiveDate],
    day: NaiveDate,
) -> Option<i32> {
    calendar::cycle_week(school_weeks, timetable.cycle_anchor_date?, day)
}

/// Whether a block may be changed or deleted automatically (D-B3, D-B4).
fn is_untouched(block: &lesson_block::Model) -> bool {
    block.status == Status::Planned && block.origin == Origin::Generated
}

/// Computes the generated blocks of the given school days with their
/// durations (D-B1, D-B2). Lessons that `kept` blocks of the same group
/// occupy are left out (D-B3a).
fn plan(
    school_days: impl Iterator<Item = NaiveDate>,
    school_weeks: &[NaiveDate],
    timetables: &[timetable::Model],
    entries: &[timetable_entry::Model],
    kept: &[lesson_block::Model],
) -> BTreeMap<BlockKey, i32> {
    let mut entries_on: HashMap<(i32, i32), Vec<&timetable_entry::Model>> = HashMap::new();
    for entry in entries {
        entries_on
            .entry((entry.timetable_id, entry.weekday))
            .or_default()
            .push(entry);
    }

    // All lessons as (group, day, period), in order.
    let mut lessons: BTreeSet<BlockKey> = BTreeSet::new();
    for day in school_days {
        let Some(timetable) = timetable_on(timetables, day) else {
            continue;
        };
        let week = cycle_week_on(timetable, school_weeks, day);
        let weekday = day.weekday().number_from_monday() as i32;
        for entry in entries_on
            .get(&(timetable.id, weekday))
            .into_iter()
            .flatten()
        {
            if entry.cycle_week.is_none() || entry.cycle_week == week {
                lessons.insert((entry.learning_group_id, day, entry.period));
            }
        }
    }
    for block in kept {
        for period in block.first_period..block.first_period + block.duration {
            lessons.remove(&(block.learning_group_id, block.date, period));
        }
    }

    // Consecutive lessons of a group on a day join into one block.
    let mut blocks: BTreeMap<BlockKey, i32> = BTreeMap::new();
    for (group, day, period) in lessons {
        match blocks.last_entry() {
            Some(mut last)
                if (last.key().0, last.key().1) == (group, day)
                    && last.key().2 + last.get() == period =>
            {
                *last.get_mut() += 1;
            }
            _ => {
                blocks.insert((group, day, period), 1);
            }
        }
    }
    blocks
}

/// Brings the blocks of a school year in line with its school days and
/// timetables (D-B3). Runs in the transaction of the change behind it.
pub async fn reconcile(db: &impl ConnectionTrait, year_id: i32) -> Result<BlockChanges, ApiError> {
    let year = find_year(db, year_id).await?;
    let free = free_ranges(db, year_id).await?;
    let school_weeks = school_weeks_of(db, &year).await?;
    let timetables = timetables_of(db, year_id).await?;
    let entries = entries_of(db, timetables.iter().map(|table| table.id).collect()).await?;
    let group_ids: Vec<i32> = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| group.id)
        .collect();
    let (untouched, kept): (Vec<_>, Vec<_>) = lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids))
        .all(db)
        .await?
        .into_iter()
        .partition(is_untouched);

    let mut missing = plan(
        calendar::school_days(year.start_date, year.end_date, &free),
        &school_weeks,
        &timetables,
        &entries,
        &kept,
    );
    let mut stale = Vec::new();
    // Ids of blocks with another duration than before, by new duration.
    let mut resized: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for block in untouched {
        match missing.remove(&(block.learning_group_id, block.date, block.first_period)) {
            None => stale.push(block.id),
            Some(duration) if duration != block.duration => {
                resized.entry(duration).or_default().push(block.id);
            }
            Some(_) => {}
        }
    }
    let changes = BlockChanges {
        created: missing.len(),
        changed: resized.values().map(Vec::len).sum(),
        removed: stale.len(),
    };

    let now = now();
    for ids in stale.chunks(CHUNK) {
        lesson_block::Entity::delete_many()
            .filter(lesson_block::Column::Id.is_in(ids.iter().copied()))
            .exec(db)
            .await?;
    }
    for (duration, ids) in resized {
        for ids in ids.chunks(CHUNK) {
            lesson_block::Entity::update_many()
                .col_expr(lesson_block::Column::Duration, Expr::value(duration))
                .col_expr(lesson_block::Column::UpdatedAt, Expr::value(now))
                .filter(lesson_block::Column::Id.is_in(ids.iter().copied()))
                .exec(db)
                .await?;
        }
    }
    let rows: Vec<_> = missing
        .into_iter()
        .map(
            |((learning_group_id, date, first_period), duration)| lesson_block::ActiveModel {
                learning_group_id: Set(learning_group_id),
                date: Set(date),
                first_period: Set(first_period),
                duration: Set(duration),
                status: Set(Status::Planned),
                cancel_reason: Set(None),
                origin: Set(Origin::Generated),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            },
        )
        .collect();
    for rows in rows.chunks(CHUNK) {
        lesson_block::Entity::insert_many(rows.to_vec())
            .exec(db)
            .await?;
    }
    Ok(changes)
}

/// Lesson budget per learning group (D-B6). Groups without lessons are
/// missing.
pub async fn lesson_budgets(
    db: &impl ConnectionTrait,
    group_ids: Vec<i32>,
) -> Result<HashMap<i32, i64>, ApiError> {
    let rows: Vec<(i32, i64)> = lesson_block::Entity::find()
        .select_only()
        .column(lesson_block::Column::LearningGroupId)
        .column_as(lesson_block::Column::Duration.sum(), "lesson_budget")
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids))
        .filter(lesson_block::Column::Status.ne(Status::Cancelled))
        .group_by(lesson_block::Column::LearningGroupId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

/// Lists the blocks of a learning group in order.
async fn list(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
) -> Result<Json<BlockList>, ApiError> {
    let group = find_group(&state.db, group_id).await?;
    let year = find_year(&state.db, group.school_year_id).await?;
    let school_weeks = school_weeks_of(&state.db, &year).await?;
    let timetables = timetables_of(&state.db, year.id).await?;
    let lesson_budget = lesson_budgets(&state.db, vec![group_id])
        .await?
        .get(&group_id)
        .copied()
        .unwrap_or(0);

    let blocks = lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.eq(group_id))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .all(&state.db)
        .await?
        .into_iter()
        .map(|block| Block {
            id: block.id,
            date: block.date,
            first_period: block.first_period,
            duration: block.duration,
            status: block.status,
            cancel_reason: block.cancel_reason,
            origin: block.origin,
            cycle_week: timetable_on(&timetables, block.date)
                .and_then(|table| cycle_week_on(table, &school_weeks, block.date)),
        })
        .collect();
    Ok(Json(BlockList {
        lesson_budget,
        blocks,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn table(id: i32, valid_from: NaiveDate, anchor: Option<NaiveDate>) -> timetable::Model {
        timetable::Model {
            id,
            school_year_id: 1,
            name: String::new(),
            valid_from,
            cycle_length: if anchor.is_some() { 2 } else { 1 },
            cycle_anchor_date: anchor,
            created_at: now(),
            updated_at: now(),
        }
    }

    fn entry(
        table: i32,
        group: i32,
        weekday: i32,
        period: i32,
        week: Option<i32>,
    ) -> timetable_entry::Model {
        timetable_entry::Model {
            id: 0,
            timetable_id: table,
            learning_group_id: group,
            weekday,
            period,
            cycle_week: week,
            created_at: now(),
            updated_at: now(),
        }
    }

    fn kept(group: i32, day: NaiveDate, first_period: i32, duration: i32) -> lesson_block::Model {
        lesson_block::Model {
            id: 0,
            learning_group_id: group,
            date: day,
            first_period,
            duration,
            status: Status::Cancelled,
            cancel_reason: None,
            origin: Origin::Generated,
            created_at: now(),
            updated_at: now(),
        }
    }

    /// Plans the Mondays of 14, 21 and 28 September 2026.
    fn plan_mondays(
        tables: &[timetable::Model],
        entries: &[timetable_entry::Model],
        kept: &[lesson_block::Model],
    ) -> Vec<(i32, NaiveDate, i32, i32)> {
        let mondays = [date(9, 14), date(9, 21), date(9, 28)];
        plan(mondays.into_iter(), &mondays, tables, entries, kept)
            .into_iter()
            .map(|((group, day, first), duration)| (group, day, first, duration))
            .collect()
    }

    #[test]
    fn consecutive_lessons_of_a_group_form_one_block() {
        let tables = [table(1, date(9, 28), None)];
        let entries = [
            entry(1, 1, 1, 1, None),
            entry(1, 1, 1, 2, None),
            entry(1, 2, 1, 3, None),
            entry(1, 1, 1, 4, None),
            entry(1, 1, 1, 5, None),
            entry(1, 1, 1, 6, None),
            // Another weekday.
            entry(1, 1, 2, 1, None),
        ];
        assert_eq!(
            plan_mondays(&tables, &entries, &[]),
            [
                (1, date(9, 28), 1, 2),
                (1, date(9, 28), 4, 3),
                (2, date(9, 28), 3, 1),
            ]
        );
    }

    #[test]
    fn the_cycle_goes_on_in_the_next_timetable() {
        let tables = [
            table(1, date(9, 14), Some(date(9, 14))),
            table(2, date(9, 28), Some(date(9, 14))),
        ];
        let entries = [
            entry(1, 1, 1, 1, Some(1)),
            entry(1, 2, 1, 1, Some(2)),
            // Every week and week A join on a day of week A.
            entry(2, 1, 1, 5, Some(1)),
            entry(2, 1, 1, 6, None),
        ];
        assert_eq!(
            plan_mondays(&tables, &entries, &[]),
            [
                (1, date(9, 14), 1, 1),
                (1, date(9, 28), 5, 2),
                (2, date(9, 21), 1, 1),
            ]
        );
    }

    #[test]
    fn kept_blocks_occupy_their_lessons() {
        let tables = [table(1, date(9, 28), None)];
        let entries = [
            entry(1, 1, 1, 1, None),
            entry(1, 1, 1, 2, None),
            entry(1, 1, 1, 3, None),
            entry(1, 2, 1, 5, None),
        ];
        // Only blocks of the same group on the same day count.
        let kept = [kept(1, date(9, 28), 2, 1), kept(1, date(9, 28), 5, 1)];
        assert_eq!(
            plan_mondays(&tables, &entries, &kept),
            [
                (1, date(9, 28), 1, 1),
                (1, date(9, 28), 3, 1),
                (2, date(9, 28), 5, 1),
            ]
        );
    }
}
