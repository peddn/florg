//! Notes about students, written for a recorded block or at any time
//! (concept B8 to B8c; data model D-O10 to D-O13).

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::NaiveDate;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, QuerySelect, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    db::now,
    entity::{enrollment, lesson_block, lesson_record, note, school_year},
    error::ApiError,
    learning_group::{find_group, members_on},
    lesson_block::find_block,
    lesson_record::{find_record, today},
    student::{StudentRow, load_rows as load_students},
};

/// Longest text of a note in characters.
const MAX_TEXT_LENGTH: usize = 2000;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/lesson-blocks/{id}/notes",
            get(show_block).post(create_in_block),
        )
        .route("/students/{id}/notes", post(create))
        .route("/notes/{id}", put(update).delete(remove))
}

/// The notes of a block and the students they can be about.
#[derive(Serialize)]
struct BlockNotes {
    /// Members on the day of the block, also missing ones, and students
    /// who have a note here. In display order.
    students: Vec<StudentRow>,
    /// In the order of the students.
    notes: Vec<BlockNote>,
}

#[derive(Serialize)]
struct BlockNote {
    id: i32,
    student_id: i32,
    text: String,
}

#[derive(Deserialize)]
struct BlockNoteInput {
    student_id: i32,
    text: String,
}

#[derive(Deserialize)]
struct NoteInput {
    date: NaiveDate,
    text: String,
}

#[derive(Deserialize)]
struct NoteChange {
    /// Ignored for the note of a block, which keeps the day of the block.
    date: Option<NaiveDate>,
    text: String,
}

fn clean_text(text: &str) -> Result<String, ApiError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::invalid("Der Text der Notiz fehlt."));
    }
    if text.chars().count() > MAX_TEXT_LENGTH {
        return Err(ApiError::invalid(
            "Die Notiz darf höchstens 2000 Zeichen lang sein.",
        ));
    }
    Ok(text.to_owned())
}

fn check_date(date: NaiveDate, today: NaiveDate) -> Result<(), ApiError> {
    if date > today {
        return Err(ApiError::invalid(
            "Das Datum der Notiz liegt in der Zukunft.",
        ));
    }
    Ok(())
}

async fn find(db: &impl ConnectionTrait, id: i32) -> Result<note::Model, ApiError> {
    note::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Number of notes of records, by record id. Records without any are
/// missing.
pub async fn note_counts_of(
    db: &impl ConnectionTrait,
    record_ids: Vec<i32>,
) -> Result<HashMap<i32, i64>, ApiError> {
    let rows: Vec<(i32, i64)> = note::Entity::find()
        .select_only()
        .column(note::Column::LessonRecordId)
        .column_as(note::Column::Id.count(), "count")
        .filter(note::Column::LessonRecordId.is_in(record_ids))
        .group_by(note::Column::LessonRecordId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

/// The enrollment a note without a block belongs to: the last school year
/// of the student that had begun by then, else the first one (D-O11).
async fn enrollment_at(
    db: &impl ConnectionTrait,
    student_id: i32,
    date: NaiveDate,
) -> Result<i32, ApiError> {
    let entries: HashMap<i32, i32> = enrollment::Entity::find()
        .filter(enrollment::Column::StudentId.eq(student_id))
        .all(db)
        .await?
        .into_iter()
        .map(|entry| (entry.school_year_id, entry.id))
        .collect();
    let years = school_year::Entity::find()
        .filter(school_year::Column::Id.is_in(entries.keys().copied()))
        .order_by_asc(school_year::Column::StartDate)
        .all(db)
        .await?;
    years
        .iter()
        .rfind(|year| year.start_date <= date)
        .or(years.first())
        .map(|year| entries[&year.id])
        .ok_or(ApiError::NOT_FOUND)
}

async fn insert(
    db: &impl ConnectionTrait,
    enrollment_id: i32,
    lesson_record_id: Option<i32>,
    date: NaiveDate,
    text: String,
) -> Result<(), ApiError> {
    let now = now();
    note::ActiveModel {
        enrollment_id: Set(enrollment_id),
        lesson_record_id: Set(lesson_record_id),
        date: Set(date),
        text: Set(text),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Adds a note without a block.
pub async fn add(
    db: &impl ConnectionTrait,
    student_id: i32,
    date: NaiveDate,
    text: &str,
    today: NaiveDate,
) -> Result<(), ApiError> {
    let text = clean_text(text)?;
    check_date(date, today)?;
    let enrollment_id = enrollment_at(db, student_id, date).await?;
    insert(db, enrollment_id, None, date, text).await
}

async fn record_of(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
) -> Result<lesson_record::Model, ApiError> {
    find_record(db, block.id).await?.ok_or(ApiError::conflict(
        "Der Block hat keinen Nachweis. Trage ihn zuerst ein.",
    ))
}

/// Adds a note to a recorded block (D-O10).
pub async fn add_to_block(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    student_id: i32,
    text: &str,
) -> Result<(), ApiError> {
    let text = clean_text(text)?;
    let record = record_of(db, block).await?;
    let members = members_on(db, block.learning_group_id, block.date).await?;
    if !members.iter().any(|student| student.id == student_id) {
        return Err(ApiError::conflict(
            "Der Schüler gehört an diesem Tag nicht zur Lerngruppe. Lade die Seite neu.",
        ));
    }
    let group = find_group(db, block.learning_group_id).await?;
    let entry = enrollment::Entity::find()
        .filter(enrollment::Column::SchoolYearId.eq(group.school_year_id))
        .filter(enrollment::Column::StudentId.eq(student_id))
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    insert(db, entry.id, Some(record.id), block.date, text).await
}

async fn load_block(db: &impl ConnectionTrait, block_id: i32) -> Result<BlockNotes, ApiError> {
    let block = find_block(db, block_id).await?;
    let record = record_of(db, &block).await?;
    let rows: Vec<(note::Model, i32)> = note::Entity::find()
        .find_also_related(enrollment::Entity)
        .filter(note::Column::LessonRecordId.eq(record.id))
        .order_by_asc(note::Column::Id)
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(note, entry)| Some((note, entry?.student_id)))
        .collect();
    let mut listed: HashSet<i32> = members_on(db, block.learning_group_id, block.date)
        .await?
        .into_iter()
        .map(|student| student.id)
        .collect();
    listed.extend(rows.iter().map(|(_, student_id)| student_id));
    let group = find_group(db, block.learning_group_id).await?;
    let mut students = load_students(db, group.school_year_id).await?;
    students.retain(|student| listed.contains(&student.id));
    let place: HashMap<i32, usize> = students
        .iter()
        .enumerate()
        .map(|(index, student)| (student.id, index))
        .collect();
    let mut notes: Vec<_> = rows
        .into_iter()
        .map(|(note, student_id)| BlockNote {
            id: note.id,
            student_id,
            text: note.text,
        })
        .collect();
    notes.sort_by_key(|note| place.get(&note.student_id).copied());
    Ok(BlockNotes { students, notes })
}

async fn show_block(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
) -> Result<Json<BlockNotes>, ApiError> {
    let transaction = state.db.begin().await?;
    Ok(Json(load_block(&transaction, block_id).await?))
}

async fn create_in_block(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
    Json(input): Json<BlockNoteInput>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, block_id).await?;
    add_to_block(&transaction, &block, input.student_id, &input.text).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create(
    State(state): State<AppState>,
    Path(student_id): Path<i32>,
    Json(input): Json<NoteInput>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    add(&transaction, student_id, input.date, &input.text, today()).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<NoteChange>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let existing = find(&transaction, id).await?;
    let text = clean_text(&input.text)?;
    let new_date = input
        .date
        .filter(|date| existing.lesson_record_id.is_none() && *date != existing.date);
    let enrollment_id = existing.enrollment_id;
    let mut changed = existing.into_active_model();
    if let Some(date) = new_date {
        check_date(date, today())?;
        let entry = enrollment::Entity::find_by_id(enrollment_id)
            .one(&transaction)
            .await?
            .ok_or(ApiError::NOT_FOUND)?;
        changed.enrollment_id = Set(enrollment_at(&transaction, entry.student_id, date).await?);
        changed.date = Set(date);
    }
    changed.text = Set(text);
    changed.updated_at = Set(now());
    changed.update(&transaction).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let deleted = note::Entity::delete_by_id(id).exec(&state.db).await?;
    if deleted.rows_affected == 0 {
        return Err(ApiError::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}
