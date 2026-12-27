//! Everything stored about one student, from all school years (concept P5
//! to P5b; data model D-O8). Always computed.
//!
//! Every table with data of students has to be covered here and in
//! `deletion` (D-O9). No other student is ever named.

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, TransactionTrait,
};
use serde::Serialize;

use crate::{
    AppState,
    catalog::{ListedCompetency, listed_competencies},
    entity::{
        absence, enrollment, group_membership, learning_group, lesson_block, lesson_record, note,
        observation, report_text, report_type, school_class, school_year,
        student::{self, FormOfAddress},
        subject,
    },
    error::ApiError,
    school_class::sort_key as class_sort_key,
    validate::sort_key,
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new().route("/students/{id}/overview", get(show))
}

#[derive(Serialize)]
struct Overview {
    first_name: String,
    last_name: Option<String>,
    form_of_address: FormOfAddress,
    /// Latest first.
    years: Vec<Year>,
}

#[derive(Serialize)]
struct Year {
    id: i32,
    name: String,
    school_class_name: Option<String>,
    memberships: Vec<Membership>,
    absences: Vec<Absence>,
    /// Sections with observations, in the order of the catalogs.
    sections: Vec<Section>,
    /// By subject, then in the order of the report types.
    report_texts: Vec<ReportText>,
    /// By date.
    notes: Vec<Note>,
}

#[derive(Serialize)]
struct ReportText {
    report_type_name: String,
    subject_name: String,
    text: String,
}

#[derive(Serialize)]
struct Note {
    id: i32,
    date: NaiveDate,
    text: String,
    /// The block the note was written for, if any.
    block_id: Option<i32>,
    learning_group_name: Option<String>,
}

#[derive(Serialize)]
struct Membership {
    learning_group_name: String,
    joined_on: Option<NaiveDate>,
    left_on: Option<NaiveDate>,
}

#[derive(Serialize)]
struct Absence {
    block_id: i32,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
    learning_group_name: String,
}

#[derive(Serialize)]
struct Section {
    #[serde(skip)]
    id: i32,
    number: String,
    title: String,
    competencies: Vec<Competency>,
}

#[derive(Serialize)]
struct Competency {
    text: String,
    /// By date.
    observations: Vec<Observation>,
}

#[derive(Clone, Serialize)]
struct Observation {
    block_id: i32,
    date: NaiveDate,
    stars: i32,
}

/// The blocks of records, by record id.
async fn blocks_of(
    db: &impl ConnectionTrait,
    record_ids: impl Iterator<Item = i32>,
) -> Result<HashMap<i32, lesson_block::Model>, ApiError> {
    Ok(lesson_record::Entity::find()
        .find_also_related(lesson_block::Entity)
        .filter(lesson_record::Column::Id.is_in(record_ids))
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(record, block)| Some((record.id, block?)))
        .collect())
}

/// The observations of one school year by section and competency, in the
/// order of the catalogs.
fn sections_of(
    all: &[ListedCompetency],
    mut observations: HashMap<i32, Vec<Observation>>,
) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for listed in all {
        let Some(mut observations) = observations.remove(&listed.id) else {
            continue;
        };
        observations.sort_by_key(|observation| (observation.date, observation.block_id));
        if sections.last().map(|section| section.id) != Some(listed.section_id) {
            sections.push(Section {
                id: listed.section_id,
                number: listed.number.clone(),
                title: listed.section_title.clone(),
                competencies: Vec::new(),
            });
        }
        let section = sections.last_mut().expect("a section was just added");
        section.competencies.push(Competency {
            text: listed.text.clone(),
            observations,
        });
    }
    sections
}

async fn load(db: &impl ConnectionTrait, id: i32) -> Result<Overview, ApiError> {
    let student = student::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    // By school year.
    let enrollments: HashMap<i32, enrollment::Model> = enrollment::Entity::find()
        .filter(enrollment::Column::StudentId.eq(id))
        .all(db)
        .await?
        .into_iter()
        .map(|entry| (entry.school_year_id, entry))
        .collect();
    let years = school_year::Entity::find()
        .filter(school_year::Column::Id.is_in(enrollments.keys().copied()))
        .order_by_desc(school_year::Column::StartDate)
        .all(db)
        .await?;
    let classes: HashMap<i32, String> = school_class::Entity::find()
        .filter(
            school_class::Column::Id.is_in(
                enrollments
                    .values()
                    .filter_map(|entry| entry.school_class_id),
            ),
        )
        .all(db)
        .await?
        .into_iter()
        .map(|class| (class.id, class.name))
        .collect();
    let groups: HashMap<i32, learning_group::Model> = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.is_in(enrollments.keys().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|group| (group.id, group))
        .collect();
    let memberships = group_membership::Entity::find()
        .filter(group_membership::Column::StudentId.eq(id))
        .all(db)
        .await?;
    let absences = absence::Entity::find()
        .filter(absence::Column::StudentId.eq(id))
        .all(db)
        .await?;
    let observations = observation::Entity::find()
        .filter(observation::Column::StudentId.eq(id))
        .all(db)
        .await?;
    let notes = note::Entity::find()
        .filter(note::Column::EnrollmentId.is_in(enrollments.values().map(|entry| entry.id)))
        .order_by_asc(note::Column::Date)
        .order_by_asc(note::Column::Id)
        .all(db)
        .await?;
    let mut report_texts = report_text::Entity::find()
        .filter(report_text::Column::EnrollmentId.is_in(enrollments.values().map(|entry| entry.id)))
        .order_by_asc(report_text::Column::ReportTypeId)
        .all(db)
        .await?;
    let subjects: HashMap<i32, String> = subject::Entity::find()
        .filter(subject::Column::Id.is_in(report_texts.iter().map(|row| row.subject_id)))
        .all(db)
        .await?
        .into_iter()
        .map(|subject| (subject.id, subject.name))
        .collect();
    let report_types: HashMap<i32, String> = report_type::Entity::find()
        .filter(report_type::Column::Id.is_in(report_texts.iter().map(|row| row.report_type_id)))
        .all(db)
        .await?
        .into_iter()
        .map(|report_type| (report_type.id, report_type.name))
        .collect();
    report_texts.sort_by_cached_key(|row| sort_key(&subjects[&row.subject_id]));
    let record_ids = absences
        .iter()
        .map(|row| row.lesson_record_id)
        .chain(observations.iter().map(|row| row.lesson_record_id))
        .chain(notes.iter().filter_map(|row| row.lesson_record_id));
    let blocks = blocks_of(db, record_ids).await?;
    let competencies = listed_competencies(db).await?;

    let years = years
        .into_iter()
        .map(|year| {
            let group_in_year = |id: i32| {
                groups
                    .get(&id)
                    .filter(|group| group.school_year_id == year.id)
            };
            let block_in_year = |record_id: i32| {
                let block = blocks.get(&record_id)?;
                Some((block, group_in_year(block.learning_group_id)?))
            };

            let mut own: Vec<_> = memberships
                .iter()
                .filter_map(|row| Some((row, group_in_year(row.learning_group_id)?)))
                .collect();
            own.sort_by_cached_key(|(row, group)| (class_sort_key(&group.name), row.joined_on));
            let mut missed: Vec<_> = absences
                .iter()
                .filter_map(|row| block_in_year(row.lesson_record_id))
                .collect();
            missed.sort_by_key(|(block, _)| (block.date, block.first_period));
            let mut stars: HashMap<i32, Vec<Observation>> = HashMap::new();
            for row in &observations {
                if let Some((block, _)) = block_in_year(row.lesson_record_id) {
                    stars
                        .entry(row.competency_id)
                        .or_default()
                        .push(Observation {
                            block_id: block.id,
                            date: block.date,
                            stars: row.stars,
                        });
                }
            }
            let entry = &enrollments[&year.id];
            let notes = notes
                .iter()
                .filter(|row| row.enrollment_id == entry.id)
                .map(|row| {
                    let place = row.lesson_record_id.and_then(block_in_year);
                    Note {
                        id: row.id,
                        date: row.date,
                        text: row.text.clone(),
                        block_id: place.map(|(block, _)| block.id),
                        learning_group_name: place.map(|(_, group)| group.name.clone()),
                    }
                })
                .collect();
            let report_texts = report_texts
                .iter()
                .filter(|row| row.enrollment_id == entry.id)
                .map(|row| ReportText {
                    report_type_name: report_types[&row.report_type_id].clone(),
                    subject_name: subjects[&row.subject_id].clone(),
                    text: row.text.clone(),
                })
                .collect();
            Year {
                school_class_name: entry
                    .school_class_id
                    .and_then(|id| classes.get(&id).cloned()),
                memberships: own
                    .into_iter()
                    .map(|(row, group)| Membership {
                        learning_group_name: group.name.clone(),
                        joined_on: row.joined_on,
                        left_on: row.left_on,
                    })
                    .collect(),
                absences: missed
                    .into_iter()
                    .map(|(block, group)| Absence {
                        block_id: block.id,
                        date: block.date,
                        first_period: block.first_period,
                        duration: block.duration,
                        learning_group_name: group.name.clone(),
                    })
                    .collect(),
                sections: sections_of(&competencies, stars),
                report_texts,
                notes,
                id: year.id,
                name: year.name,
            }
        })
        .collect();
    Ok(Overview {
        first_name: student.first_name,
        last_name: student.last_name,
        form_of_address: student.form_of_address,
        years,
    })
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Overview>, ApiError> {
    let transaction = state.db.begin().await?;
    Ok(Json(load(&transaction, id).await?))
}
