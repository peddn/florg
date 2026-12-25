//! Timetables of a school year and the lessons in their weekly grid
//! (concept Z2, Z2a; data model `timetable`, `timetable_entry`).

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use chrono::{Duration, NaiveDate};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, PaginatorTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState, calendar,
    db::now,
    entity::{learning_group, school_year, timetable, timetable_entry},
    error::ApiError,
    lesson_block::{BlockChanges, reconcile},
    school_year::{find_year, free_ranges},
    validate::clean_name,
};

/// Number of the last lesson of a day.
pub const LAST_PERIOD: i32 = 10;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/school-years/{year_id}/timetables", get(list).post(create))
        .route("/timetables/{id}", put(update).delete(remove))
        .route("/timetables/{id}/entries", put(update_entries))
}

/// Everything the timetable page shows of a school year.
#[derive(Serialize)]
struct Overview {
    /// Mondays of all school weeks, to choose week A from.
    school_weeks: Vec<NaiveDate>,
    /// By first day of validity.
    timetables: Vec<TimetableDetail>,
}

#[derive(Serialize)]
struct TimetableDetail {
    id: i32,
    name: String,
    valid_from: NaiveDate,
    /// Last day before the next timetable starts, or the last school day.
    valid_to: NaiveDate,
    cycle_length: i32,
    cycle_anchor_date: Option<NaiveDate>,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    learning_group_id: i32,
    weekday: i32,
    period: i32,
    cycle_week: Option<i32>,
}

#[derive(Serialize)]
struct Created {
    id: i32,
    block_changes: BlockChanges,
}

#[derive(Deserialize)]
pub struct TimetableInput {
    pub name: String,
    pub valid_from: NaiveDate,
    pub cycle_length: i32,
    /// Any day of a week A. Ignored if every week is the same.
    pub cycle_anchor_date: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct CreateInput {
    #[serde(flatten)]
    timetable: TimetableInput,
    /// Timetable of the same school year whose lessons are taken over.
    copy_from_id: Option<i32>,
}

#[derive(Clone, Copy, Deserialize)]
pub struct EntryInput {
    pub learning_group_id: i32,
    pub weekday: i32,
    pub period: i32,
    pub cycle_week: Option<i32>,
}

#[derive(Deserialize)]
struct EntriesInput {
    entries: Vec<EntryInput>,
}

async fn find_timetable(db: &impl ConnectionTrait, id: i32) -> Result<timetable::Model, ApiError> {
    timetable::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

pub async fn timetables_of(
    db: &impl ConnectionTrait,
    year_id: i32,
) -> Result<Vec<timetable::Model>, ApiError> {
    Ok(timetable::Entity::find()
        .filter(timetable::Column::SchoolYearId.eq(year_id))
        .order_by_asc(timetable::Column::ValidFrom)
        .all(db)
        .await?)
}

pub async fn entries_of(
    db: &impl ConnectionTrait,
    timetable_ids: Vec<i32>,
) -> Result<Vec<timetable_entry::Model>, ApiError> {
    Ok(timetable_entry::Entity::find()
        .filter(timetable_entry::Column::TimetableId.is_in(timetable_ids))
        .order_by_asc(timetable_entry::Column::Weekday)
        .order_by_asc(timetable_entry::Column::Period)
        .order_by_asc(timetable_entry::Column::CycleWeek)
        .all(db)
        .await?)
}

pub async fn school_weeks_of(
    db: &impl ConnectionTrait,
    year: &school_year::Model,
) -> Result<Vec<NaiveDate>, ApiError> {
    let free = free_ranges(db, year.id).await?;
    Ok(calendar::school_weeks(
        year.start_date,
        year.end_date,
        &free,
    ))
}

/// Checks the values of a timetable. The anchor of the A/B cycle becomes
/// the Monday of its week. `except_id` is the timetable being changed.
async fn validated(
    db: &impl ConnectionTrait,
    year: &school_year::Model,
    input: TimetableInput,
    except_id: Option<i32>,
) -> Result<TimetableInput, ApiError> {
    let name = clean_name(&input.name)?;
    if input.valid_from < year.start_date || input.valid_from > year.end_date {
        return Err(ApiError::invalid(
            "Der Beginn des Stundenplans liegt nicht im Schuljahr.",
        ));
    }
    let taken = timetables_of(db, year.id)
        .await?
        .iter()
        .any(|other| Some(other.id) != except_id && other.valid_from == input.valid_from);
    if taken {
        return Err(ApiError::conflict(
            "An diesem Tag beginnt schon ein anderer Stundenplan.",
        ));
    }

    let cycle_anchor_date = match input.cycle_length {
        1 => None,
        2 => {
            let anchor = input
                .cycle_anchor_date
                .map(calendar::monday_of)
                .ok_or(ApiError::invalid("Wähle eine A-Woche."))?;
            if !school_weeks_of(db, year).await?.contains(&anchor) {
                return Err(ApiError::invalid(
                    "Die A-Woche muss eine Woche mit mindestens einem Schultag sein.",
                ));
            }
            Some(anchor)
        }
        _ => {
            return Err(ApiError::invalid(
                "Möglich sind nur gleiche Wochen oder der Wechsel von A- und B-Woche.",
            ));
        }
    };
    Ok(TimetableInput {
        name,
        cycle_anchor_date,
        ..input
    })
}

/// Checks that all timetables of a school year still fit after its dates
/// or free periods have changed. Runs in the transaction of the change.
pub async fn ensure_timetables_fit(
    db: &impl ConnectionTrait,
    year_id: i32,
) -> Result<(), ApiError> {
    let timetables = timetables_of(db, year_id).await?;
    if timetables.is_empty() {
        return Ok(());
    }
    let year = find_year(db, year_id).await?;
    if timetables
        .iter()
        .any(|table| table.valid_from < year.start_date || table.valid_from > year.end_date)
    {
        return Err(ApiError::invalid(
            "Mindestens ein Stundenplan begänne dann außerhalb des Schuljahres. Ändere zuerst seinen Beginn.",
        ));
    }
    let weeks = school_weeks_of(db, &year).await?;
    if timetables
        .iter()
        .filter_map(|table| table.cycle_anchor_date)
        .any(|anchor| !weeks.contains(&anchor))
    {
        return Err(ApiError::invalid(
            "Die festgelegte A-Woche eines Stundenplans hätte dann keinen Schultag mehr. Wähle dort zuerst eine andere A-Woche.",
        ));
    }
    Ok(())
}

/// Creates a timetable without lessons after checking the rules of the
/// data model.
pub async fn insert(
    db: &impl ConnectionTrait,
    year_id: i32,
    input: TimetableInput,
) -> Result<timetable::Model, ApiError> {
    let year = find_year(db, year_id).await?;
    let input = validated(db, &year, input, None).await?;
    let now = now();
    Ok(timetable::ActiveModel {
        school_year_id: Set(year_id),
        name: Set(input.name),
        valid_from: Set(input.valid_from),
        cycle_length: Set(input.cycle_length),
        cycle_anchor_date: Set(input.cycle_anchor_date),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Checks the lessons of a timetable. `group_ids` are the learning groups
/// of its school year.
fn check_entries(
    cycle_length: i32,
    group_ids: &HashSet<i32>,
    entries: &[EntryInput],
) -> Result<(), ApiError> {
    // Weeks taken per place in the grid. "Every week" takes both.
    let mut taken = HashSet::new();
    for entry in entries {
        if !(1..=5).contains(&entry.weekday) || !(1..=LAST_PERIOD).contains(&entry.period) {
            return Err(ApiError::invalid(
                "Möglich sind Montag bis Freitag und die Stunden 1 bis 10.",
            ));
        }
        if !group_ids.contains(&entry.learning_group_id) {
            return Err(ApiError::invalid(
                "Mindestens eine Lerngruppe gehört nicht zum Schuljahr des Stundenplans.",
            ));
        }
        let weeks: &[i32] = match entry.cycle_week {
            None => &[1, 2],
            Some(1) if cycle_length == 2 => &[1],
            Some(2) if cycle_length == 2 => &[2],
            Some(_) => {
                return Err(ApiError::invalid(
                    "Stunden nur für A oder B brauchen einen Stundenplan mit A/B-Wechsel.",
                ));
            }
        };
        for week in weeks {
            if !taken.insert((entry.weekday, entry.period, *week)) {
                return Err(ApiError::invalid(
                    "Mindestens eine Stunde ist doppelt belegt.",
                ));
            }
        }
    }
    Ok(())
}

/// Replaces all lessons of a timetable at once.
pub async fn replace_entries(
    db: &impl ConnectionTrait,
    timetable: &timetable::Model,
    entries: &[EntryInput],
) -> Result<(), ApiError> {
    let group_ids = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(timetable.school_year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| group.id)
        .collect();
    check_entries(timetable.cycle_length, &group_ids, entries)?;

    delete_entries_of(db, timetable.id).await?;
    if entries.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = entries.iter().map(|entry| timetable_entry::ActiveModel {
        timetable_id: Set(timetable.id),
        learning_group_id: Set(entry.learning_group_id),
        weekday: Set(entry.weekday),
        period: Set(entry.period),
        cycle_week: Set(entry.cycle_week),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    });
    timetable_entry::Entity::insert_many(rows).exec(db).await?;
    Ok(())
}

async fn delete_entries_of(db: &impl ConnectionTrait, timetable_id: i32) -> Result<(), ApiError> {
    timetable_entry::Entity::delete_many()
        .filter(timetable_entry::Column::TimetableId.eq(timetable_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Lists the timetables of a school year with their lessons.
async fn list(
    State(state): State<AppState>,
    Path(year_id): Path<i32>,
) -> Result<Json<Overview>, ApiError> {
    let year = find_year(&state.db, year_id).await?;
    let school_weeks = school_weeks_of(&state.db, &year).await?;
    let timetables = timetables_of(&state.db, year_id).await?;

    let mut entries: HashMap<i32, Vec<Entry>> = HashMap::new();
    let ids = timetables.iter().map(|table| table.id).collect();
    for entry in entries_of(&state.db, ids).await? {
        entries.entry(entry.timetable_id).or_default().push(Entry {
            learning_group_id: entry.learning_group_id,
            weekday: entry.weekday,
            period: entry.period,
            cycle_week: entry.cycle_week,
        });
    }

    // Each timetable ends the day before the next one starts.
    let ends: Vec<_> = timetables
        .iter()
        .skip(1)
        .map(|next| next.valid_from - Duration::days(1))
        .chain([year.end_date])
        .collect();
    let timetables = timetables
        .into_iter()
        .zip(ends)
        .map(|(table, valid_to)| TimetableDetail {
            id: table.id,
            name: table.name,
            valid_from: table.valid_from,
            valid_to,
            cycle_length: table.cycle_length,
            cycle_anchor_date: table.cycle_anchor_date,
            entries: entries.remove(&table.id).unwrap_or_default(),
        })
        .collect();
    Ok(Json(Overview {
        school_weeks,
        timetables,
    }))
}

/// Creates a timetable, optionally with the lessons of another one.
async fn create(
    State(state): State<AppState>,
    Path(year_id): Path<i32>,
    Json(input): Json<CreateInput>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let transaction = state.db.begin().await?;
    let timetable = insert(&transaction, year_id, input.timetable).await?;
    if let Some(source_id) = input.copy_from_id {
        let source = timetable::Entity::find_by_id(source_id)
            .one(&transaction)
            .await?
            .filter(|source| source.school_year_id == year_id)
            .ok_or(ApiError::invalid(
                "Den Stundenplan zum Übernehmen gibt es in diesem Schuljahr nicht.",
            ))?;
        let entries: Vec<_> = entries_of(&transaction, vec![source.id])
            .await?
            .into_iter()
            .map(|entry| EntryInput {
                learning_group_id: entry.learning_group_id,
                weekday: entry.weekday,
                period: entry.period,
                cycle_week: entry.cycle_week,
            })
            .collect();
        replace_entries(&transaction, &timetable, &entries).await?;
    }
    let block_changes = reconcile(&transaction, year_id).await?;
    transaction.commit().await?;
    let created = Created {
        id: timetable.id,
        block_changes,
    };
    Ok((StatusCode::CREATED, Json(created)))
}

/// Changes name, first day and cycle of a timetable.
async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<TimetableInput>,
) -> Result<Json<BlockChanges>, ApiError> {
    let transaction = state.db.begin().await?;
    let timetable = find_timetable(&transaction, id).await?;
    let year = find_year(&transaction, timetable.school_year_id).await?;
    let input = validated(&transaction, &year, input, Some(id)).await?;
    if input.cycle_length == 1 {
        let alternating = timetable_entry::Entity::find()
            .filter(timetable_entry::Column::TimetableId.eq(id))
            .filter(timetable_entry::Column::CycleWeek.is_not_null())
            .count(&transaction)
            .await?;
        if alternating > 0 {
            return Err(ApiError::conflict(
                "Der Stundenplan hat noch Stunden nur für A oder B. Ändere sie zuerst.",
            ));
        }
    }

    let mut timetable = timetable.into_active_model();
    timetable.name = Set(input.name);
    timetable.valid_from = Set(input.valid_from);
    timetable.cycle_length = Set(input.cycle_length);
    timetable.cycle_anchor_date = Set(input.cycle_anchor_date);
    timetable.updated_at = Set(now());
    timetable.update(&transaction).await?;
    let changes = reconcile(&transaction, year.id).await?;
    transaction.commit().await?;
    Ok(Json(changes))
}

/// Replaces the lessons of a timetable.
async fn update_entries(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<EntriesInput>,
) -> Result<Json<BlockChanges>, ApiError> {
    let transaction = state.db.begin().await?;
    let timetable = find_timetable(&transaction, id).await?;
    replace_entries(&transaction, &timetable, &input.entries).await?;
    let changes = reconcile(&transaction, timetable.school_year_id).await?;
    transaction.commit().await?;
    Ok(Json(changes))
}

/// Deletes a timetable with its lessons.
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<BlockChanges>, ApiError> {
    let transaction = state.db.begin().await?;
    let timetable = find_timetable(&transaction, id).await?;
    delete_entries_of(&transaction, id).await?;
    timetable::Entity::delete_by_id(id)
        .exec(&transaction)
        .await?;
    let changes = reconcile(&transaction, timetable.school_year_id).await?;
    transaction.commit().await?;
    Ok(Json(changes))
}
