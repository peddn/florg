//! The rating of a lesson block: stars for up to three competencies and
//! every student who was there (concept B1 to B9; data model D-O1 to D-O7).

use std::collections::{BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{ListedCompetency, listed_competencies},
    db::now,
    entity::{learning_unit, lesson_block, lesson_record, observation},
    error::ApiError,
    learning_group::{find_group, members_on},
    learning_unit::competencies_of,
    lesson_block::find_block,
    lesson_record::{absences_of, find_record},
    student::StudentRow,
};

/// Most competencies that are rated in one block (B3).
pub const MAX_FOCUS: usize = 3;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/lesson-blocks/{id}/rating",
        get(show).put(save_rating).delete(remove),
    )
}

/// Everything the page needs to rate a block.
#[derive(Serialize)]
struct Rating {
    school_year_id: i32,
    learning_group_id: i32,
    learning_group_name: String,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
    learning_unit_name: String,
    /// What there is to choose from, in the order of the catalogs (D-O3).
    competencies: Vec<ListedCompetency>,
    /// The rated competencies, else those of the last rating (D-O4).
    focus_ids: Vec<i32>,
    rated: bool,
    /// The students who were there, in display order.
    students: Vec<StudentRow>,
    absent_count: usize,
    observations: Vec<Stars>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Stars {
    pub student_id: i32,
    pub competency_id: i32,
    pub stars: i32,
}

#[derive(Deserialize)]
struct RatingInput {
    observations: Vec<Stars>,
}

/// The rated students of records, by record id. Records without a rating
/// are missing (D-O1).
pub async fn rated_students_of(
    db: &impl ConnectionTrait,
    record_ids: Vec<i32>,
) -> Result<HashMap<i32, BTreeSet<i32>>, ApiError> {
    let mut rated: HashMap<i32, BTreeSet<i32>> = HashMap::new();
    let rows: Vec<(i32, i32)> = observation::Entity::find()
        .select_only()
        .column(observation::Column::LessonRecordId)
        .column(observation::Column::StudentId)
        .distinct()
        .filter(observation::Column::LessonRecordId.is_in(record_ids))
        .into_tuple()
        .all(db)
        .await?;
    for (record_id, student_id) in rows {
        rated.entry(record_id).or_default().insert(student_id);
    }
    Ok(rated)
}

pub async fn is_rated(db: &impl ConnectionTrait, record_id: i32) -> Result<bool, ApiError> {
    let count = observation::Entity::find()
        .filter(observation::Column::LessonRecordId.eq(record_id))
        .count(db)
        .await?;
    Ok(count > 0)
}

/// Deletes the observations of students who turn out to have been missing
/// in a block (D-O5).
pub async fn drop_students(
    db: &impl ConnectionTrait,
    record_id: i32,
    student_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    observation::Entity::delete_many()
        .filter(observation::Column::LessonRecordId.eq(record_id))
        .filter(observation::Column::StudentId.is_in(student_ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

async fn observations_of(
    db: &impl ConnectionTrait,
    record_id: i32,
) -> Result<Vec<observation::Model>, ApiError> {
    Ok(observation::Entity::find()
        .filter(observation::Column::LessonRecordId.eq(record_id))
        .order_by_asc(observation::Column::Id)
        .all(db)
        .await?)
}

/// The record of a block and the learning unit held in it. Both are needed
/// for a rating (B1, B3).
async fn ratable(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
) -> Result<(lesson_record::Model, learning_unit::Model), ApiError> {
    let record = find_record(db, block.id).await?.ok_or(ApiError::conflict(
        "Der Block hat keinen Nachweis. Trage ihn zuerst ein.",
    ))?;
    let unit_id = record.learning_unit_id.ok_or(ApiError::conflict(
        "Ein Block ohne Lerneinheit lässt sich nicht bewerten.",
    ))?;
    let unit = crate::learning_unit::find(db, unit_id).await?;
    Ok((record, unit))
}

/// The students who were there, in display order, and the number of those
/// who were missing (D-O2).
async fn present_students(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    record: &lesson_record::Model,
) -> Result<(Vec<StudentRow>, usize), ApiError> {
    let absent = absences_of(db, vec![record.id])
        .await?
        .remove(&record.id)
        .unwrap_or_default();
    let mut students = members_on(db, block.learning_group_id, block.date).await?;
    students.retain(|student| !absent.contains(&student.id));
    Ok((students, absent.len()))
}

/// Ids of the competencies there are to choose from (D-O3).
async fn candidates(
    db: &impl ConnectionTrait,
    unit: &learning_unit::Model,
    existing: &[observation::Model],
) -> Result<BTreeSet<i32>, ApiError> {
    let assigned = competencies_of(db, std::slice::from_ref(unit)).await?;
    Ok(assigned
        .into_values()
        .flatten()
        .chain(existing.iter().map(|row| row.competency_id))
        .collect())
}

/// The competencies of the last rating of a learning unit before a block
/// (D-O4).
async fn last_focus(
    db: &impl ConnectionTrait,
    unit: &learning_unit::Model,
    block: &lesson_block::Model,
) -> Result<BTreeSet<i32>, ApiError> {
    let mut earlier: Vec<_> = lesson_record::Entity::find()
        .find_also_related(lesson_block::Entity)
        .filter(lesson_record::Column::LearningUnitId.eq(unit.id))
        .filter(lesson_block::Column::Date.lte(block.date))
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(record, other)| Some((record.id, other?)))
        .map(|(record_id, other)| ((other.date, other.first_period), record_id))
        .filter(|(place, _)| *place < (block.date, block.first_period))
        .collect();
    earlier.sort_unstable();
    let rated = rated_students_of(db, earlier.iter().map(|(_, id)| *id).collect()).await?;
    let last = earlier.iter().rev().find(|(_, id)| rated.contains_key(id));
    match last {
        Some((_, record_id)) => Ok(observations_of(db, *record_id)
            .await?
            .into_iter()
            .map(|row| row.competency_id)
            .collect()),
        None => Ok(BTreeSet::new()),
    }
}

async fn load(db: &impl ConnectionTrait, block_id: i32) -> Result<Rating, ApiError> {
    let block = find_block(db, block_id).await?;
    let group = find_group(db, block.learning_group_id).await?;
    let (record, unit) = ratable(db, &block).await?;
    let existing = observations_of(db, record.id).await?;
    let ids = candidates(db, &unit, &existing).await?;
    let mut competencies = listed_competencies(db).await?;
    competencies.retain(|competency| ids.contains(&competency.id));
    let focus = if existing.is_empty() {
        last_focus(db, &unit, &block).await?
    } else {
        existing.iter().map(|row| row.competency_id).collect()
    };
    let (students, absent_count) = present_students(db, &block, &record).await?;
    Ok(Rating {
        school_year_id: group.school_year_id,
        learning_group_id: group.id,
        learning_group_name: group.name,
        date: block.date,
        first_period: block.first_period,
        duration: block.duration,
        learning_unit_name: unit.name,
        focus_ids: competencies
            .iter()
            .map(|competency| competency.id)
            .filter(|id| focus.contains(id))
            .collect(),
        competencies,
        rated: !existing.is_empty(),
        students,
        absent_count,
        observations: existing
            .into_iter()
            .map(|row| Stars {
                student_id: row.student_id,
                competency_id: row.competency_id,
                stars: row.stars,
            })
            .collect(),
    })
}

/// Saves the rating of a block as a whole and replaces an earlier one
/// (D-O2).
pub async fn save(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    observations: Vec<Stars>,
) -> Result<(), ApiError> {
    let (record, unit) = ratable(db, block).await?;
    let focus: BTreeSet<i32> = observations.iter().map(|row| row.competency_id).collect();
    if !(1..=MAX_FOCUS).contains(&focus.len()) {
        return Err(ApiError::invalid("Wähle 1 bis 3 Kompetenzen."));
    }
    if observations.iter().any(|row| !(1..=5).contains(&row.stars)) {
        return Err(ApiError::invalid("Möglich sind 1 bis 5 Sterne."));
    }
    let existing = observations_of(db, record.id).await?;
    if !focus.is_subset(&candidates(db, &unit, &existing).await?) {
        return Err(ApiError::conflict(
            "Die Kompetenzen der Lerneinheit haben sich geändert. Lade die Seite neu.",
        ));
    }
    let (students, _) = present_students(db, block, &record).await?;
    let expected: BTreeSet<(i32, i32)> = students
        .iter()
        .flat_map(|student| focus.iter().map(|&id| (student.id, id)))
        .collect();
    let given: BTreeSet<(i32, i32)> = observations
        .iter()
        .map(|row| (row.student_id, row.competency_id))
        .collect();
    if given != expected || given.len() != observations.len() {
        return Err(ApiError::conflict(
            "Wer da war, hat sich inzwischen geändert. Lade die Seite neu.",
        ));
    }

    observation::Entity::delete_many()
        .filter(observation::Column::LessonRecordId.eq(record.id))
        .exec(db)
        .await?;
    let now = now();
    let rows = observations
        .into_iter()
        .map(|row| observation::ActiveModel {
            lesson_record_id: Set(record.id),
            student_id: Set(row.student_id),
            competency_id: Set(row.competency_id),
            stars: Set(row.stars),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    observation::Entity::insert_many(rows).exec(db).await?;
    Ok(())
}

async fn show(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
) -> Result<Json<Rating>, ApiError> {
    let transaction = state.db.begin().await?;
    Ok(Json(load(&transaction, block_id).await?))
}

async fn save_rating(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
    Json(input): Json<RatingInput>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, block_id).await?;
    save(&transaction, &block, input.observations).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes the whole rating. The record of the block stays.
async fn remove(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let record = find_record(&transaction, block_id)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    let deleted = observation::Entity::delete_many()
        .filter(observation::Column::LessonRecordId.eq(record.id))
        .exec(&transaction)
        .await?;
    if deleted.rows_affected == 0 {
        return Err(ApiError::NOT_FOUND);
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
