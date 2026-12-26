//! Lesson records: what was done in a block and who was missing
//! (concept W3 to W6, W8; data model D-N3 to D-N11). florg never creates one by itself.

use std::collections::{BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use chrono::{Local, NaiveDate};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::Deserialize;

use crate::{
    AppState,
    db::now,
    distribution::plans_of,
    entity::{
        absence,
        lesson_block::{self, Status},
        lesson_record, lesson_record_technique,
    },
    error::ApiError,
    learning_group::members_on,
    learning_unit,
    lesson_block::find_block,
    observation::{drop_students, is_rated},
    student::StudentRow,
    technique::checked_techniques,
};

const MAX_REMARK_LENGTH: usize = 2000;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/lesson-blocks/{id}/record",
            put(save_record).delete(remove),
        )
        .route("/lesson-blocks/{id}/members", get(members))
}

#[derive(Debug, Default, Deserialize)]
pub struct RecordInput {
    /// `None` means "Ohne Lerneinheit" (W4).
    pub learning_unit_id: Option<i32>,
    pub remark: Option<String>,
    /// Techniques that were used. Voluntary (W6).
    pub technique_ids: Vec<i32>,
    /// Sets the quota of the learning unit to what it has used (W5a).
    pub finished: bool,
    /// Students of the group who were missing (W6a).
    pub absent_student_ids: Vec<i32>,
}

/// Today where the server runs. Decides which blocks can have a record.
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub async fn find_record(
    db: &impl ConnectionTrait,
    block_id: i32,
) -> Result<Option<lesson_record::Model>, ApiError> {
    Ok(lesson_record::Entity::find()
        .filter(lesson_record::Column::LessonBlockId.eq(block_id))
        .one(db)
        .await?)
}

/// The techniques of records, by record id.
pub async fn techniques_of(
    db: &impl ConnectionTrait,
    record_ids: Vec<i32>,
) -> Result<HashMap<i32, Vec<i32>>, ApiError> {
    let mut techniques: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in lesson_record_technique::Entity::find()
        .filter(lesson_record_technique::Column::LessonRecordId.is_in(record_ids))
        .order_by_asc(lesson_record_technique::Column::TechniqueId)
        .all(db)
        .await?
    {
        techniques
            .entry(row.lesson_record_id)
            .or_default()
            .push(row.technique_id);
    }
    Ok(techniques)
}

/// The missing students of records, by record id.
pub async fn absences_of(
    db: &impl ConnectionTrait,
    record_ids: Vec<i32>,
) -> Result<HashMap<i32, Vec<i32>>, ApiError> {
    let mut absences: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in absence::Entity::find()
        .filter(absence::Column::LessonRecordId.is_in(record_ids))
        .order_by_asc(absence::Column::StudentId)
        .all(db)
        .await?
    {
        absences
            .entry(row.lesson_record_id)
            .or_default()
            .push(row.student_id);
    }
    Ok(absences)
}

/// Creates the record of a block or replaces its content.
pub async fn save(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    input: RecordInput,
    today: NaiveDate,
) -> Result<(), ApiError> {
    if block.status == Status::Cancelled {
        return Err(ApiError::conflict(
            "Der Block ist ausgefallen. Nimm zuerst den Ausfall zurück.",
        ));
    }
    if block.date > today {
        return Err(ApiError::conflict(
            "Einen Nachweis gibt es erst ab dem Tag des Unterrichts.",
        ));
    }
    let remark = input
        .remark
        .as_deref()
        .map(str::trim)
        .filter(|remark| !remark.is_empty());
    if remark.is_some_and(|remark| remark.chars().count() > MAX_REMARK_LENGTH) {
        return Err(ApiError::invalid(
            "Die Bemerkung darf höchstens 2000 Zeichen lang sein.",
        ));
    }
    let technique_ids = checked_techniques(db, input.technique_ids).await?;
    match input.learning_unit_id {
        Some(id) => {
            let units = learning_unit::units_of(db, block.learning_group_id).await?;
            if !units.iter().any(|unit| unit.id == id) {
                return Err(ApiError::invalid(
                    "Diese Lerneinheit gibt es in der Lerngruppe nicht. Lade die Seite neu.",
                ));
            }
        }
        None if input.finished || !technique_ids.is_empty() => {
            return Err(ApiError::invalid(
                "Ohne Lerneinheit gibt es weder Arbeitstechniken noch „fertig“.",
            ));
        }
        None => {}
    }
    let absent_ids: BTreeSet<i32> = input.absent_student_ids.into_iter().collect();
    if !absent_ids.is_empty() {
        let members: BTreeSet<i32> = members_on(db, block.learning_group_id, block.date)
            .await?
            .into_iter()
            .map(|student| student.id)
            .collect();
        if !absent_ids.is_subset(&members) {
            return Err(ApiError::invalid(
                "Mindestens ein Schüler gehört an diesem Tag nicht zur Lerngruppe. Lade die Seite neu.",
            ));
        }
    }

    let now = now();
    let mut record = match find_record(db, block.id).await? {
        Some(record) => {
            if record.learning_unit_id != input.learning_unit_id && is_rated(db, record.id).await? {
                return Err(ApiError::conflict(
                    "Der Block ist bewertet. Entferne zuerst die Bewertung, um die Lerneinheit zu ändern.",
                ));
            }
            record.into_active_model()
        }
        None => lesson_record::ActiveModel {
            lesson_block_id: Set(block.id),
            created_at: Set(now),
            ..Default::default()
        },
    };
    record.learning_unit_id = Set(input.learning_unit_id);
    record.remark = Set(remark.map(str::to_owned));
    record.updated_at = Set(now);
    let record = record.save(db).await?;
    let record_id = record.id.unwrap();
    set_techniques(db, record_id, &technique_ids).await?;
    set_absences(db, record_id, &absent_ids).await?;
    drop_students(db, record_id, &absent_ids).await?;

    if let (Some(unit_id), true) = (input.learning_unit_id, input.finished) {
        finish_unit(db, block, unit_id).await?;
    }
    Ok(())
}

/// Replaces the techniques of a record.
async fn set_techniques(
    db: &impl ConnectionTrait,
    record_id: i32,
    technique_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    lesson_record_technique::Entity::delete_many()
        .filter(lesson_record_technique::Column::LessonRecordId.eq(record_id))
        .exec(db)
        .await?;
    if technique_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = technique_ids
        .iter()
        .map(|&technique_id| lesson_record_technique::ActiveModel {
            lesson_record_id: Set(record_id),
            technique_id: Set(technique_id),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    lesson_record_technique::Entity::insert_many(rows)
        .exec(db)
        .await?;
    Ok(())
}

/// Replaces the missing students of a record.
async fn set_absences(
    db: &impl ConnectionTrait,
    record_id: i32,
    student_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    absence::Entity::delete_many()
        .filter(absence::Column::LessonRecordId.eq(record_id))
        .exec(db)
        .await?;
    if student_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = student_ids.iter().map(|&student_id| absence::ActiveModel {
        lesson_record_id: Set(record_id),
        student_id: Set(student_id),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    });
    absence::Entity::insert_many(rows).exec(db).await?;
    Ok(())
}

/// Lowers the quota of a learning unit so that no lessons are left after
/// this block (D-N8).
async fn finish_unit(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    unit_id: i32,
) -> Result<(), ApiError> {
    let group_id = block.learning_group_id;
    let plans = plans_of(db, vec![group_id]).await?;
    if let Some(quota) = plans[&group_id].quota_if_finished(unit_id, block.id) {
        let mut unit = learning_unit::find(db, unit_id).await?.into_active_model();
        unit.lesson_quota = Set(quota);
        unit.updated_at = Set(now());
        unit.update(db).await?;
    }
    Ok(())
}

/// The students who belong to the group on the day of the block (W6a).
async fn members(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
) -> Result<Json<Vec<StudentRow>>, ApiError> {
    let block = find_block(&state.db, block_id).await?;
    Ok(Json(
        members_on(&state.db, block.learning_group_id, block.date).await?,
    ))
}

async fn save_record(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
    Json(input): Json<RecordInput>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let block = find_block(&transaction, block_id).await?;
    save(&transaction, &block, input, today()).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(state): State<AppState>,
    Path(block_id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let record = find_record(&transaction, block_id)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    if is_rated(&transaction, record.id).await? {
        return Err(ApiError::conflict(
            "Der Block ist bewertet. Entferne zuerst die Bewertung.",
        ));
    }
    // Its techniques and absences go with it.
    lesson_record::Entity::delete_by_id(record.id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
