//! Lesson blocks: generated from school days and timetables, and kept in
//! step with them (concept Z3 to Z7; data model D-B1 to D-B6).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, QuerySelect, Set, TransactionTrait, sea_query::Expr,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState, calendar,
    db::now,
    distribution::units_of_blocks,
    entity::{
        learning_group, learning_unit,
        lesson_block::{self, Origin, Status},
        school_year, timetable, timetable_entry,
    },
    error::ApiError,
    learning_group::find_group,
    learning_unit::units_of,
    school_year::{find_year, free_ranges},
    timetable::{LAST_PERIOD, entries_of, school_weeks_of, timetables_of},
    validate::MAX_NAME_LENGTH,
};

/// Rows per statement. Databases limit the number of values in one.
const CHUNK: usize = 500;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/learning-groups/{id}/lesson-blocks",
            get(list).post(create),
        )
        .route("/learning-groups/{id}/lesson-blocks/reset", post(reset))
        .route("/lesson-blocks/{id}/split", post(split))
        .route("/lesson-blocks/{id}/cancel", post(cancel))
        .route("/lesson-blocks/{id}/restore", post(restore))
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
    hints: Vec<Hint>,
    /// The learning unit of this block (D-J2). `None` for cancelled blocks
    /// and after the last unit.
    learning_unit: Option<BlockUnit>,
}

#[derive(Serialize)]
struct BlockUnit {
    id: i32,
    name: String,
}

/// Why a block needs a look (D-B4). Cancelled blocks never do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hint {
    /// The block lies on a day without lessons.
    FreeDay,
    /// A split block has lessons that are not in the timetable.
    OffTimetable,
    /// Another learning group has lessons at the same time.
    Collision,
}

#[derive(Deserialize)]
struct CreateInput {
    date: NaiveDate,
    first_period: i32,
    duration: i32,
}

#[derive(Deserialize)]
struct SplitInput {
    /// Duration of the first part.
    first_duration: i32,
}

#[derive(Deserialize)]
struct CancelInput {
    reason: Option<String>,
}

#[derive(Deserialize)]
struct ResetInput {
    date: NaiveDate,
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

/// The lessons of a block as (group, day, period).
fn lessons_of(block: &lesson_block::Model) -> impl Iterator<Item = BlockKey> {
    let (group, date) = (block.learning_group_id, block.date);
    (block.first_period..block.first_period + block.duration)
        .map(move |period| (group, date, period))
}

/// What the blocks of a school year are generated from.
struct Source {
    school_days: Vec<NaiveDate>,
    school_weeks: Vec<NaiveDate>,
    /// By first day of validity.
    timetables: Vec<timetable::Model>,
    entries: Vec<timetable_entry::Model>,
}

impl Source {
    async fn load(db: &impl ConnectionTrait, year: &school_year::Model) -> Result<Self, ApiError> {
        let free = free_ranges(db, year.id).await?;
        let timetables = timetables_of(db, year.id).await?;
        let entries = entries_of(db, timetables.iter().map(|table| table.id).collect()).await?;
        Ok(Self {
            school_days: calendar::school_days(year.start_date, year.end_date, &free).collect(),
            school_weeks: school_weeks_of(db, year).await?,
            timetables,
            entries,
        })
    }

    /// All lessons of the timetables on school days (D-B1), as (group,
    /// day, period).
    fn lessons(&self) -> BTreeSet<BlockKey> {
        let mut entries_on: HashMap<(i32, i32), Vec<&timetable_entry::Model>> = HashMap::new();
        for entry in &self.entries {
            entries_on
                .entry((entry.timetable_id, entry.weekday))
                .or_default()
                .push(entry);
        }

        let mut lessons = BTreeSet::new();
        for &day in &self.school_days {
            let Some(timetable) = timetable_on(&self.timetables, day) else {
                continue;
            };
            let week = cycle_week_on(timetable, &self.school_weeks, day);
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
        lessons
    }

    /// Computes the generated blocks with their durations. Lessons that
    /// `kept` blocks of the same group occupy are left out (D-B3a).
    fn plan(&self, kept: &[lesson_block::Model]) -> BTreeMap<BlockKey, i32> {
        let mut lessons = self.lessons();
        for lesson in kept.iter().flat_map(lessons_of) {
            lessons.remove(&lesson);
        }

        // Consecutive lessons of a group on a day join into one block
        // (D-B2).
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

    /// Finds the blocks that need a look, by id (D-B4). `blocks` are all
    /// blocks of the school year.
    fn hints(&self, blocks: &[lesson_block::Model]) -> HashMap<i32, Vec<Hint>> {
        let active = || {
            blocks
                .iter()
                .filter(|block| block.status != Status::Cancelled)
        };
        let planned = self.lessons();
        // Groups with a lesson at a time.
        let mut groups_at: HashMap<(NaiveDate, i32), BTreeSet<i32>> = HashMap::new();
        for (group, day, period) in active().flat_map(lessons_of) {
            groups_at.entry((day, period)).or_default().insert(group);
        }

        let mut hints = HashMap::new();
        for block in active() {
            let mut found = Vec::new();
            if self.school_days.binary_search(&block.date).is_err() {
                found.push(Hint::FreeDay);
            } else if block.origin == Origin::Split
                && lessons_of(block).any(|lesson| !planned.contains(&lesson))
            {
                found.push(Hint::OffTimetable);
            }
            if lessons_of(block).any(|(_, day, period)| groups_at[&(day, period)].len() > 1) {
                found.push(Hint::Collision);
            }
            if !found.is_empty() {
                hints.insert(block.id, found);
            }
        }
        hints
    }
}

/// All blocks of a school year, in order.
async fn blocks_of_year(
    db: &impl ConnectionTrait,
    year_id: i32,
) -> Result<Vec<lesson_block::Model>, ApiError> {
    let group_ids: Vec<i32> = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| group.id)
        .collect();
    Ok(lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .all(db)
        .await?)
}

/// Whether a block that is never changed automatically lies outside
/// `start` to `end`. Checked before the dates of a school year change
/// (D-B4a).
pub async fn any_kept_outside(
    db: &impl ConnectionTrait,
    year_id: i32,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<bool, ApiError> {
    Ok(blocks_of_year(db, year_id)
        .await?
        .iter()
        .any(|block| !is_untouched(block) && (block.date < start || block.date > end)))
}

/// Number of blocks that need a look, per learning group of a school year.
/// Groups without any are missing.
pub async fn hint_counts(
    db: &impl ConnectionTrait,
    year: &school_year::Model,
) -> Result<HashMap<i32, usize>, ApiError> {
    let blocks = blocks_of_year(db, year.id).await?;
    let hints = Source::load(db, year).await?.hints(&blocks);
    let mut counts = HashMap::new();
    for block in blocks.iter().filter(|block| hints.contains_key(&block.id)) {
        *counts.entry(block.learning_group_id).or_default() += 1;
    }
    Ok(counts)
}

/// Brings the blocks of a school year in line with its school days and
/// timetables (D-B3). Runs in the transaction of the change behind it.
pub async fn reconcile(db: &impl ConnectionTrait, year_id: i32) -> Result<BlockChanges, ApiError> {
    let year = find_year(db, year_id).await?;
    let source = Source::load(db, &year).await?;
    let (untouched, kept): (Vec<_>, Vec<_>) = blocks_of_year(db, year_id)
        .await?
        .into_iter()
        .partition(is_untouched);

    let mut missing = source.plan(&kept);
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

/// The blocks of a learning group that are not cancelled, in order.
pub async fn active_blocks_of(
    db: &impl ConnectionTrait,
    group_id: i32,
) -> Result<Vec<lesson_block::Model>, ApiError> {
    Ok(lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.eq(group_id))
        .filter(lesson_block::Column::Status.ne(Status::Cancelled))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .all(db)
        .await?)
}

/// The learning unit of each block, by block id (D-J1). Blocks without one
/// are missing.
pub async fn block_units(
    db: &impl ConnectionTrait,
    group_id: i32,
) -> Result<HashMap<i32, learning_unit::Model>, ApiError> {
    let units = units_of(db, group_id).await?;
    let blocks = active_blocks_of(db, group_id).await?;
    let quotas: Vec<_> = units.iter().map(|unit| unit.lesson_quota).collect();
    let durations: Vec<_> = blocks.iter().map(|block| block.duration).collect();
    Ok(blocks
        .iter()
        .zip(units_of_blocks(&quotas, &durations))
        .filter_map(|(block, unit)| Some((block.id, units[unit?].clone())))
        .collect())
}

/// Week of the A/B cycle for each of these days, `None` without a cycle.
pub async fn cycle_weeks(
    db: &impl ConnectionTrait,
    year: &school_year::Model,
    days: &[NaiveDate],
) -> Result<Vec<Option<i32>>, ApiError> {
    let timetables = timetables_of(db, year.id).await?;
    let school_weeks = school_weeks_of(db, year).await?;
    Ok(days
        .iter()
        .map(|&day| cycle_week_on(timetable_on(&timetables, day)?, &school_weeks, day))
        .collect())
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

async fn find_block(db: &impl ConnectionTrait, id: i32) -> Result<lesson_block::Model, ApiError> {
    lesson_block::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Rejects lessons on a day at a time when another block already lies.
/// Cancelled blocks only count for their own group.
async fn ensure_time_is_free(
    db: &impl ConnectionTrait,
    group: &learning_group::Model,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
    except_id: Option<i32>,
) -> Result<(), ApiError> {
    let overlapping: Vec<_> = blocks_of_year(db, group.school_year_id)
        .await?
        .into_iter()
        .filter(|other| {
            Some(other.id) != except_id
                && other.date == date
                && other.first_period < first_period + duration
                && first_period < other.first_period + other.duration
        })
        .collect();
    if overlapping
        .iter()
        .any(|other| other.status != Status::Cancelled)
    {
        return Err(ApiError::conflict(
            "In dieser Zeit liegt schon ein anderer Block. Markiere ihn zuerst als Ausfall.",
        ));
    }
    if overlapping
        .iter()
        .any(|other| other.learning_group_id == group.id)
    {
        return Err(ApiError::conflict(
            "In dieser Zeit liegt ein ausgefallener Block dieser Lerngruppe. Nimm seinen Ausfall zurück.",
        ));
    }
    Ok(())
}

/// Creates a block by hand (Z5a).
pub async fn insert_manual(
    db: &impl ConnectionTrait,
    group_id: i32,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
) -> Result<lesson_block::Model, ApiError> {
    let group = find_group(db, group_id).await?;
    let year = find_year(db, group.school_year_id).await?;
    if date < year.start_date || date > year.end_date {
        return Err(ApiError::invalid("Der Tag liegt nicht im Schuljahr."));
    }
    if date.weekday().number_from_monday() > 5 {
        return Err(ApiError::invalid("Möglich sind nur Montag bis Freitag."));
    }
    let periods = 1..=LAST_PERIOD;
    if !periods.contains(&first_period)
        || !periods.contains(&duration)
        || first_period + duration - 1 > LAST_PERIOD
    {
        return Err(ApiError::invalid(
            "Der Block muss in den Stunden 1 bis 10 liegen.",
        ));
    }
    ensure_time_is_free(db, &group, date, first_period, duration, None).await?;
    let now = now();
    Ok(lesson_block::ActiveModel {
        learning_group_id: Set(group_id),
        date: Set(date),
        first_period: Set(first_period),
        duration: Set(duration),
        status: Set(Status::Planned),
        cancel_reason: Set(None),
        origin: Set(Origin::Manual),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Splits a block after its first `first_duration` lessons and returns
/// the second part (Z5, D-B5).
pub async fn split_block(
    db: &impl ConnectionTrait,
    block: lesson_block::Model,
    first_duration: i32,
) -> Result<lesson_block::Model, ApiError> {
    if block.status != Status::Planned {
        return Err(ApiError::conflict(
            "Teilen lässt sich nur ein geplanter Block.",
        ));
    }
    if first_duration < 1 || first_duration >= block.duration {
        return Err(ApiError::invalid(
            "Beide Teile brauchen mindestens eine Stunde.",
        ));
    }
    // A block created by hand never followed the timetable, and neither do
    // its parts.
    let origin = match block.origin {
        Origin::Manual => Origin::Manual,
        Origin::Generated | Origin::Split => Origin::Split,
    };
    let now = now();
    let second = lesson_block::ActiveModel {
        learning_group_id: Set(block.learning_group_id),
        date: Set(block.date),
        first_period: Set(block.first_period + first_duration),
        duration: Set(block.duration - first_duration),
        status: Set(Status::Planned),
        cancel_reason: Set(None),
        origin: Set(origin),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    };
    let mut first = block.into_active_model();
    first.duration = Set(first_duration);
    first.origin = Set(origin);
    first.updated_at = Set(now);
    first.update(db).await?;
    Ok(second.insert(db).await?)
}

/// Marks a block as cancelled, or changes the reason of a cancelled one
/// (Z6).
pub async fn cancel_block(
    db: &impl ConnectionTrait,
    block: lesson_block::Model,
    reason: Option<&str>,
) -> Result<(), ApiError> {
    if block.status == Status::Held {
        return Err(ApiError::conflict(
            "Ein gehaltener Block kann nicht ausfallen.",
        ));
    }
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
    if reason.is_some_and(|reason| reason.chars().count() > MAX_NAME_LENGTH) {
        return Err(ApiError::invalid("Der Grund ist zu lang."));
    }
    let mut block = block.into_active_model();
    block.status = Set(Status::Cancelled);
    block.cancel_reason = Set(reason.map(str::to_owned));
    block.updated_at = Set(now());
    block.update(db).await?;
    Ok(())
}

async fn load_list(db: &impl ConnectionTrait, group_id: i32) -> Result<BlockList, ApiError> {
    let group = find_group(db, group_id).await?;
    let year = find_year(db, group.school_year_id).await?;
    let source = Source::load(db, &year).await?;
    let all = blocks_of_year(db, year.id).await?;
    let mut hints = source.hints(&all);
    let mut units = block_units(db, group_id).await?;
    let lesson_budget = lesson_budgets(db, vec![group_id])
        .await?
        .get(&group_id)
        .copied()
        .unwrap_or(0);

    let blocks = all
        .into_iter()
        .filter(|block| block.learning_group_id == group_id)
        .map(|block| Block {
            id: block.id,
            date: block.date,
            first_period: block.first_period,
            duration: block.duration,
            status: block.status,
            cancel_reason: block.cancel_reason,
            origin: block.origin,
            cycle_week: timetable_on(&source.timetables, block.date)
                .and_then(|table| cycle_week_on(table, &source.school_weeks, block.date)),
            hints: hints.remove(&block.id).unwrap_or_default(),
            learning_unit: units.remove(&block.id).map(|unit| BlockUnit {
                id: unit.id,
                name: unit.name,
            }),
        })
        .collect();
    Ok(BlockList {
        lesson_budget,
        blocks,
    })
}

/// Lists the blocks of a learning group in order. The changes below answer
/// with the same list.
async fn list(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
) -> Result<Json<BlockList>, ApiError> {
    Ok(Json(load_list(&state.db, group_id).await?))
}

async fn create(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
    Json(input): Json<CreateInput>,
) -> Result<(StatusCode, Json<BlockList>), ApiError> {
    let transaction = state.db.begin().await?;
    insert_manual(
        &transaction,
        group_id,
        input.date,
        input.first_period,
        input.duration,
    )
    .await?;
    let list = load_list(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(list)))
}

async fn split(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<SplitInput>,
) -> Result<Json<BlockList>, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, id).await?;
    let group_id = block.learning_group_id;
    split_block(&transaction, block, input.first_duration).await?;
    let list = load_list(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(list))
}

async fn cancel(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<CancelInput>,
) -> Result<Json<BlockList>, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, id).await?;
    let group_id = block.learning_group_id;
    cancel_block(&transaction, block, input.reason.as_deref()).await?;
    let list = load_list(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(list))
}

/// Takes back a cancellation. A generated block then follows the timetable
/// again.
async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<BlockList>, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, id).await?;
    if block.status != Status::Cancelled {
        return Err(ApiError::conflict("Der Block ist nicht ausgefallen."));
    }
    let group = find_group(&transaction, block.learning_group_id).await?;
    ensure_time_is_free(
        &transaction,
        &group,
        block.date,
        block.first_period,
        block.duration,
        Some(id),
    )
    .await?;
    let mut block = block.into_active_model();
    block.status = Set(Status::Planned);
    block.cancel_reason = Set(None);
    block.updated_at = Set(now());
    block.update(&transaction).await?;
    reconcile(&transaction, group.school_year_id).await?;
    let list = load_list(&transaction, group.id).await?;
    transaction.commit().await?;
    Ok(Json(list))
}

/// Sets a day of a learning group back to the timetable (Z5c, D-B5b).
async fn reset(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
    Json(input): Json<ResetInput>,
) -> Result<Json<BlockList>, ApiError> {
    let transaction = state.db.begin().await?;
    let group = find_group(&transaction, group_id).await?;
    lesson_block::Entity::delete_many()
        .filter(lesson_block::Column::LearningGroupId.eq(group_id))
        .filter(lesson_block::Column::Date.eq(input.date))
        .filter(lesson_block::Column::Status.ne(Status::Held))
        .exec(&transaction)
        .await?;
    reconcile(&transaction, group.school_year_id).await?;
    let list = load_list(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(list))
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
        let mondays = vec![date(9, 14), date(9, 21), date(9, 28)];
        let source = Source {
            school_days: mondays.clone(),
            school_weeks: mondays,
            timetables: tables.to_vec(),
            entries: entries.to_vec(),
        };
        source
            .plan(kept)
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
