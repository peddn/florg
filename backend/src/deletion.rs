//! Complete deletion of a student or a school year (concept P6 to P8; data
//! model D9).
//!
//! Every table with data of students or of a school year has to be covered
//! here. Rows are deleted explicitly, dependent ones first, instead of
//! relying on the cascades of the foreign keys. A forgotten table with a
//! restricting key then fails the whole transaction.

use std::collections::HashSet;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    entity::{
        absence, enrollment, group_membership, learning_group, learning_unit, lesson_block,
        lesson_record, note, observation, report_text, school_free_period, school_year, student,
        timetable, timetable_entry,
    },
    error::ApiError,
    school_year::find_year,
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/students/{id}", delete(remove_student))
        .route("/students/{id}/deletion", get(student_extent))
        .route("/school-years/{id}", delete(remove_year))
        .route("/school-years/{id}/deletion", get(year_extent))
}

/// What the complete deletion of a student covers.
#[derive(Serialize)]
struct StudentExtent {
    /// Names of the student's school years, latest first.
    school_years: Vec<String>,
    /// Number of learning groups the student is or was a member of.
    learning_groups: usize,
    absences: u64,
    /// Single stars, one per student, block and competency.
    observations: u64,
    notes: u64,
    report_texts: u64,
}

/// What the deletion of a school year covers.
#[derive(Serialize)]
struct YearExtent {
    /// Students who are in no other school year and get deleted as well.
    students_deleted: usize,
    /// Students who stay because they are in another school year, too.
    students_kept: usize,
    learning_groups: usize,
    learning_units: u64,
    timetables: u64,
    lesson_blocks: u64,
    lesson_records: u64,
    absences: u64,
    observations: u64,
    notes: u64,
    report_texts: u64,
    free_periods: u64,
}

#[derive(Deserialize)]
struct YearConfirmation {
    /// Name of the school year as typed by the user (P8).
    name: String,
}

async fn block_ids_of(db: &impl ConnectionTrait, group_ids: &[i32]) -> Result<Vec<i32>, ApiError> {
    Ok(lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids.iter().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|block| block.id)
        .collect())
}

async fn ensure_student_exists(db: &impl ConnectionTrait, id: i32) -> Result<(), ApiError> {
    student::Entity::find_by_id(id)
        .one(db)
        .await?
        .map(|_| ())
        .ok_or(ApiError::NOT_FOUND)
}

/// Deletes the notes and report texts of enrollments. Nothing else refers
/// to them.
async fn delete_texts(db: &impl ConnectionTrait, enrollment_ids: Vec<i32>) -> Result<(), ApiError> {
    report_text::Entity::delete_many()
        .filter(report_text::Column::EnrollmentId.is_in(enrollment_ids.iter().copied()))
        .exec(db)
        .await?;
    note::Entity::delete_many()
        .filter(note::Column::EnrollmentId.is_in(enrollment_ids))
        .exec(db)
        .await?;
    Ok(())
}

/// Ids of the enrollments with a value in a column.
async fn enrollment_ids_with(
    db: &impl ConnectionTrait,
    column: enrollment::Column,
    value: i32,
) -> Result<Vec<i32>, ApiError> {
    Ok(enrollment::Entity::find()
        .filter(column.eq(value))
        .all(db)
        .await?
        .into_iter()
        .map(|entry| entry.id)
        .collect())
}

/// Deletes a student with all data from all school years.
pub async fn delete_student(db: &impl ConnectionTrait, id: i32) -> Result<(), ApiError> {
    let enrollment_ids = enrollment_ids_with(db, enrollment::Column::StudentId, id).await?;
    delete_texts(db, enrollment_ids).await?;
    observation::Entity::delete_many()
        .filter(observation::Column::StudentId.eq(id))
        .exec(db)
        .await?;
    absence::Entity::delete_many()
        .filter(absence::Column::StudentId.eq(id))
        .exec(db)
        .await?;
    group_membership::Entity::delete_many()
        .filter(group_membership::Column::StudentId.eq(id))
        .exec(db)
        .await?;
    enrollment::Entity::delete_many()
        .filter(enrollment::Column::StudentId.eq(id))
        .exec(db)
        .await?;
    student::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

async fn group_ids_of(db: &impl ConnectionTrait, year_id: i32) -> Result<Vec<i32>, ApiError> {
    Ok(learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| group.id)
        .collect())
}

/// Students of a school year, split into those who are in no other school
/// year and those who are.
async fn students_of(
    db: &impl ConnectionTrait,
    year_id: i32,
) -> Result<(Vec<i32>, Vec<i32>), ApiError> {
    let students: Vec<i32> = enrollment::Entity::find()
        .filter(enrollment::Column::SchoolYearId.eq(year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|entry| entry.student_id)
        .collect();
    let elsewhere: HashSet<i32> = enrollment::Entity::find()
        .filter(enrollment::Column::SchoolYearId.ne(year_id))
        .filter(enrollment::Column::StudentId.is_in(students.iter().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|entry| entry.student_id)
        .collect();
    Ok(students
        .into_iter()
        .partition(|student_id| !elsewhere.contains(student_id)))
}

/// Deletes a school year with everything that belongs to it, including the
/// students who are in no other school year. Subjects, classes, catalogs and
/// topic areas stay, and so do techniques.
async fn delete_year(db: &impl ConnectionTrait, year_id: i32) -> Result<(), ApiError> {
    let group_ids = group_ids_of(db, year_id).await?;
    let (only_here, _) = students_of(db, year_id).await?;
    let timetable_ids: Vec<i32> = timetable::Entity::find()
        .filter(timetable::Column::SchoolYearId.eq(year_id))
        .all(db)
        .await?
        .into_iter()
        .map(|timetable| timetable.id)
        .collect();

    let enrollment_ids = enrollment_ids_with(db, enrollment::Column::SchoolYearId, year_id).await?;
    delete_texts(db, enrollment_ids).await?;
    // Techniques and absences of a record go with it.
    let block_ids = block_ids_of(db, &group_ids).await?;
    let record_ids: Vec<i32> = lesson_record::Entity::find()
        .filter(lesson_record::Column::LessonBlockId.is_in(block_ids.iter().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|record| record.id)
        .collect();
    observation::Entity::delete_many()
        .filter(observation::Column::LessonRecordId.is_in(record_ids))
        .exec(db)
        .await?;
    lesson_record::Entity::delete_many()
        .filter(lesson_record::Column::LessonBlockId.is_in(block_ids))
        .exec(db)
        .await?;
    learning_unit::Entity::delete_many()
        .filter(learning_unit::Column::LearningGroupId.is_in(group_ids.iter().copied()))
        .exec(db)
        .await?;
    lesson_block::Entity::delete_many()
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids.iter().copied()))
        .exec(db)
        .await?;
    timetable_entry::Entity::delete_many()
        .filter(timetable_entry::Column::TimetableId.is_in(timetable_ids))
        .exec(db)
        .await?;
    timetable::Entity::delete_many()
        .filter(timetable::Column::SchoolYearId.eq(year_id))
        .exec(db)
        .await?;
    group_membership::Entity::delete_many()
        .filter(group_membership::Column::LearningGroupId.is_in(group_ids))
        .exec(db)
        .await?;
    learning_group::Entity::delete_many()
        .filter(learning_group::Column::SchoolYearId.eq(year_id))
        .exec(db)
        .await?;
    enrollment::Entity::delete_many()
        .filter(enrollment::Column::SchoolYearId.eq(year_id))
        .exec(db)
        .await?;
    student::Entity::delete_many()
        .filter(student::Column::Id.is_in(only_here))
        .exec(db)
        .await?;
    school_free_period::Entity::delete_many()
        .filter(school_free_period::Column::SchoolYearId.eq(year_id))
        .exec(db)
        .await?;
    school_year::Entity::delete_by_id(year_id).exec(db).await?;
    Ok(())
}

async fn student_extent(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<StudentExtent>, ApiError> {
    ensure_student_exists(&state.db, id).await?;
    let year_ids = enrollment::Entity::find()
        .filter(enrollment::Column::StudentId.eq(id))
        .all(&state.db)
        .await?
        .into_iter()
        .map(|entry| entry.school_year_id);
    let school_years = school_year::Entity::find()
        .filter(school_year::Column::Id.is_in(year_ids))
        .order_by_desc(school_year::Column::StartDate)
        .all(&state.db)
        .await?
        .into_iter()
        .map(|year| year.name)
        .collect();
    // A student can have several memberships in one group.
    let groups: HashSet<i32> = group_membership::Entity::find()
        .filter(group_membership::Column::StudentId.eq(id))
        .all(&state.db)
        .await?
        .into_iter()
        .map(|membership| membership.learning_group_id)
        .collect();
    Ok(Json(StudentExtent {
        school_years,
        learning_groups: groups.len(),
        absences: absence::Entity::find()
            .filter(absence::Column::StudentId.eq(id))
            .count(&state.db)
            .await?,
        observations: observation::Entity::find()
            .filter(observation::Column::StudentId.eq(id))
            .count(&state.db)
            .await?,
        notes: note::Entity::find()
            .inner_join(enrollment::Entity)
            .filter(enrollment::Column::StudentId.eq(id))
            .count(&state.db)
            .await?,
        report_texts: report_text::Entity::find()
            .inner_join(enrollment::Entity)
            .filter(enrollment::Column::StudentId.eq(id))
            .count(&state.db)
            .await?,
    }))
}

async fn remove_student(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    ensure_student_exists(&transaction, id).await?;
    delete_student(&transaction, id).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn year_extent(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<YearExtent>, ApiError> {
    let db = &state.db;
    find_year(db, id).await?;
    let group_ids = group_ids_of(db, id).await?;
    let (only_here, elsewhere) = students_of(db, id).await?;
    let block_ids = block_ids_of(db, &group_ids).await?;
    Ok(Json(YearExtent {
        students_deleted: only_here.len(),
        students_kept: elsewhere.len(),
        learning_groups: group_ids.len(),
        learning_units: learning_unit::Entity::find()
            .filter(learning_unit::Column::LearningGroupId.is_in(group_ids.iter().copied()))
            .count(db)
            .await?,
        timetables: timetable::Entity::find()
            .filter(timetable::Column::SchoolYearId.eq(id))
            .count(db)
            .await?,
        lesson_blocks: block_ids.len() as u64,
        lesson_records: lesson_record::Entity::find()
            .filter(lesson_record::Column::LessonBlockId.is_in(block_ids.iter().copied()))
            .count(db)
            .await?,
        absences: absence::Entity::find()
            .inner_join(lesson_record::Entity)
            .filter(lesson_record::Column::LessonBlockId.is_in(block_ids.iter().copied()))
            .count(db)
            .await?,
        observations: observation::Entity::find()
            .inner_join(lesson_record::Entity)
            .filter(lesson_record::Column::LessonBlockId.is_in(block_ids))
            .count(db)
            .await?,
        notes: note::Entity::find()
            .inner_join(enrollment::Entity)
            .filter(enrollment::Column::SchoolYearId.eq(id))
            .count(db)
            .await?,
        report_texts: report_text::Entity::find()
            .inner_join(enrollment::Entity)
            .filter(enrollment::Column::SchoolYearId.eq(id))
            .count(db)
            .await?,
        free_periods: school_free_period::Entity::find()
            .filter(school_free_period::Column::SchoolYearId.eq(id))
            .count(db)
            .await?,
    }))
}

/// Deletes a school year if the typed name matches. The server checks it as
/// well, so that no request can delete a whole school year by accident.
async fn remove_year(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(confirmation): Json<YearConfirmation>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let year = find_year(&transaction, id).await?;
    if confirmation.name.trim() != year.name {
        return Err(ApiError::invalid(
            "Der eingegebene Name stimmt nicht mit dem Namen des Schuljahres überein.",
        ));
    }
    delete_year(&transaction, id).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
