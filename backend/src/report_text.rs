//! Report texts of students: suggested from their stars, written by the
//! teacher (concept, S7b to S12a; data model, D-Z13 to D-Z17).

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use chrono::NaiveDate;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{SectionNode, load_trees},
    db::now,
    entity::{
        enrollment, group_membership, learning_group, lesson_block, lesson_record, note,
        observation, report_text,
        report_type::{self, Period},
        school_year, subject,
    },
    error::ApiError,
    learning_group::find_group,
    phrase::{LEVELS, Texts, load as load_phrases},
    placeholder,
    report_type::find as find_type,
    school_year::find_year,
    student::{StudentRow, load_rows as load_students},
};

/// Longest report text in characters.
const MAX_TEXT_LENGTH: usize = 5000;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    const STUDENT: &str = "/learning-groups/{id}/report-texts/{type_id}/{student_id}";
    Router::new()
        .route("/learning-groups/{id}/report-texts/{type_id}", get(list))
        .route(STUDENT, get(show).put(save).delete(remove))
        .route(&format!("{STUDENT}/compose"), post(compose))
}

/// The students of a learning group with their saved texts.
#[derive(Serialize)]
struct TextList {
    learning_group_name: String,
    subject_name: String,
    school_year_name: String,
    report_type_name: String,
    /// In display order.
    students: Vec<ListedStudent>,
}

#[derive(Serialize)]
struct ListedStudent {
    #[serde(flatten)]
    student: StudentRow,
    /// Last day in the group, if the student left it.
    left_on: Option<NaiveDate>,
    /// The saved text, if any.
    text: Option<String>,
}

/// Everything the page needs to write one text.
#[derive(Serialize)]
struct Draft {
    /// The saved text, if any.
    text: Option<String>,
    /// All sections that can be chosen, in the order of the catalogs.
    sections: Vec<Section>,
    /// In the order of the catalogs (S11).
    suggestion: Vec<Choice>,
    /// By date.
    notes: Vec<Note>,
}

#[derive(Serialize)]
struct Section {
    id: i32,
    catalog_title: String,
    number: String,
    title: String,
    /// How often there was 1 star, 2 stars and so on.
    stars: [usize; LEVELS],
    /// The rounded average (S8). `None` without observations.
    level: Option<usize>,
    /// The phrase of each level for this student.
    sentences: Texts,
}

/// A section with the level its sentence is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Choice {
    section_id: i32,
    level: usize,
}

#[derive(Serialize)]
struct Note {
    id: i32,
    date: NaiveDate,
    text: String,
    /// The group in whose block the note was written, if any.
    learning_group_name: Option<String>,
}

#[derive(Deserialize)]
struct ComposeInput {
    /// In the order of the sentences.
    choices: Vec<Choice>,
}

#[derive(Serialize)]
struct Composed {
    text: String,
}

#[derive(Deserialize)]
struct TextInput {
    text: String,
}

/// What a report text belongs to.
struct Place {
    group: learning_group::Model,
    year: school_year::Model,
    report_type: report_type::Model,
    student: StudentRow,
    enrollment_id: i32,
}

/// First and last day whose observations count (S3).
fn period_of(year: &school_year::Model, period: Period) -> (NaiveDate, NaiveDate) {
    match period {
        Period::FirstTerm => (year.start_date, year.first_term_end),
        Period::SchoolYear => (year.start_date, year.end_date),
    }
}

/// The average level, rounded half up (S8, D-Z15).
fn level_of(stars: &[usize; LEVELS]) -> Option<usize> {
    let count: usize = stars.iter().sum();
    let sum: usize = (1..).zip(stars).map(|(value, count)| value * count).sum();
    (count > 0).then(|| (2 * sum + count) / (2 * count))
}

/// The sections with the most observations, back in the order of the
/// catalogs (S9 to S11).
fn suggest(sections: &[Section], report_type: &report_type::Model) -> Vec<Choice> {
    let mut found: Vec<(usize, usize, Choice)> = sections
        .iter()
        .enumerate()
        .filter_map(|(place, section)| {
            let count: usize = section.stars.iter().sum();
            let choice = Choice {
                section_id: section.id,
                level: section.level?,
            };
            (count >= report_type.min_observations as usize).then_some((place, count, choice))
        })
        .collect();
    // Stable, so the earlier section comes first among equals (D-Z16).
    found.sort_by_key(|(_, count, _)| std::cmp::Reverse(*count));
    found.truncate(report_type.sentence_count as usize);
    found.sort_by_key(|(place, _, _)| *place);
    found.into_iter().map(|(_, _, choice)| choice).collect()
}

/// Joins the phrases of the choices to one text. Missing phrases are left
/// out (S10).
fn join(
    phrases: &HashMap<i32, Texts>,
    choices: &[Choice],
    student: &StudentRow,
) -> Result<String, ApiError> {
    let mut named = false;
    let mut sentences = Vec::new();
    for choice in choices {
        let Some(phrase) = phrases
            .get(&choice.section_id)
            .and_then(|texts| texts.get(choice.level.checked_sub(1)?)?.as_deref())
        else {
            continue;
        };
        let template = placeholder::parse(phrase).map_err(ApiError::internal)?;
        sentences.push(template.render(&student.first_name, student.form_of_address, &mut named));
    }
    Ok(sentences.join(" "))
}

fn clean_text(text: &str) -> Result<String, ApiError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::invalid("Der Zeugnistext fehlt."));
    }
    if text.chars().count() > MAX_TEXT_LENGTH {
        return Err(ApiError::invalid(
            "Der Zeugnistext darf höchstens 5000 Zeichen lang sein.",
        ));
    }
    Ok(text.to_owned())
}

/// Checks that the student is or was in the group.
async fn find_place(
    db: &impl ConnectionTrait,
    group_id: i32,
    type_id: i32,
    student_id: i32,
) -> Result<Place, ApiError> {
    let group = find_group(db, group_id).await?;
    let report_type = find_type(db, type_id).await?;
    let year = find_year(db, group.school_year_id).await?;
    group_membership::Entity::find()
        .filter(group_membership::Column::LearningGroupId.eq(group_id))
        .filter(group_membership::Column::StudentId.eq(student_id))
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    let entry = enrollment::Entity::find()
        .filter(enrollment::Column::SchoolYearId.eq(year.id))
        .filter(enrollment::Column::StudentId.eq(student_id))
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    let student = load_students(db, year.id)
        .await?
        .into_iter()
        .find(|student| student.id == student_id)
        .ok_or(ApiError::NOT_FOUND)?;
    Ok(Place {
        group,
        year,
        report_type,
        student,
        enrollment_id: entry.id,
    })
}

async fn find_text(
    db: &impl ConnectionTrait,
    place: &Place,
) -> Result<Option<report_text::Model>, ApiError> {
    Ok(report_text::Entity::find()
        .filter(report_text::Column::EnrollmentId.eq(place.enrollment_id))
        .filter(report_text::Column::SubjectId.eq(place.group.subject_id))
        .filter(report_text::Column::ReportTypeId.eq(place.report_type.id))
        .one(db)
        .await?)
}

/// How often the student got how many stars for each competency, in all
/// groups of the subject and within the period (D-Z15).
async fn stars_of(
    db: &impl ConnectionTrait,
    place: &Place,
) -> Result<HashMap<i32, [usize; LEVELS]>, ApiError> {
    let group_ids: Vec<i32> = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(place.year.id))
        .filter(learning_group::Column::SubjectId.eq(place.group.subject_id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| group.id)
        .collect();
    let observations = observation::Entity::find()
        .filter(observation::Column::StudentId.eq(place.student.id))
        .all(db)
        .await?;
    let (start, end) = period_of(&place.year, place.report_type.period);
    let record_ids: HashSet<i32> = observations
        .iter()
        .map(|row| row.lesson_record_id)
        .collect();
    let counted: HashSet<i32> = lesson_record::Entity::find()
        .inner_join(lesson_block::Entity)
        .filter(lesson_record::Column::Id.is_in(record_ids))
        .filter(lesson_block::Column::LearningGroupId.is_in(group_ids))
        .filter(lesson_block::Column::Date.between(start, end))
        .all(db)
        .await?
        .into_iter()
        .map(|record| record.id)
        .collect();
    let mut stars: HashMap<i32, [usize; LEVELS]> = HashMap::new();
    for row in observations {
        if counted.contains(&row.lesson_record_id) {
            stars.entry(row.competency_id).or_default()[row.stars as usize - 1] += 1;
        }
    }
    Ok(stars)
}

/// The sections that have competencies or phrases, like on the page of the
/// phrases (D-Z4).
async fn sections_of(
    db: &impl ConnectionTrait,
    place: &Place,
    phrases: &HashMap<i32, Texts>,
) -> Result<Vec<Section>, ApiError> {
    let by_competency = stars_of(db, place).await?;
    let mut sections = Vec::new();
    for tree in load_trees(db, true).await? {
        let mut open: Vec<SectionNode> = tree.sections;
        open.reverse();
        while let Some(node) = open.pop() {
            let id = node.id.unwrap_or_default();
            if !node.competencies.is_empty() || phrases.contains_key(&id) {
                let mut stars = [0; LEVELS];
                for competency in &node.competencies {
                    let found = competency.id.and_then(|id| by_competency.get(&id));
                    for (sum, count) in stars.iter_mut().zip(found.into_iter().flatten()) {
                        *sum += count;
                    }
                }
                let mut sentences = Texts::default();
                for (level, sentence) in (1..).zip(&mut sentences) {
                    let choice = Choice {
                        section_id: id,
                        level,
                    };
                    let text = join(phrases, &[choice], &place.student)?;
                    *sentence = (!text.is_empty()).then_some(text);
                }
                sections.push(Section {
                    id,
                    catalog_title: tree.title.clone(),
                    number: node.number,
                    title: node.title,
                    stars,
                    level: level_of(&stars),
                    sentences,
                });
            }
            open.extend(node.sections.into_iter().rev());
        }
    }
    Ok(sections)
}

/// The notes of the school year up to the end of the period (D-Z17).
async fn notes_of(db: &impl ConnectionTrait, place: &Place) -> Result<Vec<Note>, ApiError> {
    let (_, end) = period_of(&place.year, place.report_type.period);
    let mut query = note::Entity::find().filter(note::Column::EnrollmentId.eq(place.enrollment_id));
    // The summer holidays still belong to the school year (D-O11).
    if place.report_type.period == Period::FirstTerm {
        query = query.filter(note::Column::Date.lte(end));
    }
    let notes = query
        .order_by_asc(note::Column::Date)
        .order_by_asc(note::Column::Id)
        .all(db)
        .await?;
    let group_ids: HashMap<i32, i32> = lesson_record::Entity::find()
        .find_also_related(lesson_block::Entity)
        .filter(
            lesson_record::Column::Id.is_in(notes.iter().filter_map(|note| note.lesson_record_id)),
        )
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(record, block)| Some((record.id, block?.learning_group_id)))
        .collect();
    let names: HashMap<i32, String> = learning_group::Entity::find()
        .filter(learning_group::Column::Id.is_in(group_ids.values().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect();
    Ok(notes
        .into_iter()
        .map(|note| Note {
            id: note.id,
            date: note.date,
            text: note.text,
            learning_group_name: note
                .lesson_record_id
                .and_then(|id| group_ids.get(&id))
                .and_then(|id| names.get(id))
                .cloned(),
        })
        .collect())
}

async fn store(db: &impl ConnectionTrait, place: &Place, text: String) -> Result<(), ApiError> {
    let now = now();
    if let Some(existing) = find_text(db, place).await? {
        let mut changed = existing.into_active_model();
        changed.text = Set(text);
        changed.updated_at = Set(now);
        changed.update(db).await?;
    } else {
        report_text::ActiveModel {
            enrollment_id: Set(place.enrollment_id),
            subject_id: Set(place.group.subject_id),
            report_type_id: Set(place.report_type.id),
            text: Set(text),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(db)
        .await?;
    }
    Ok(())
}

/// Saves the suggested text, for the example data. Without a suggestion
/// nothing is saved.
pub async fn save_suggestion(
    db: &impl ConnectionTrait,
    group_id: i32,
    type_id: i32,
    student_id: i32,
) -> Result<(), ApiError> {
    let place = find_place(db, group_id, type_id, student_id).await?;
    let phrases = load_phrases(db, type_id).await?;
    let sections = sections_of(db, &place, &phrases).await?;
    let choices = suggest(&sections, &place.report_type);
    let text = join(&phrases, &choices, &place.student)?;
    if !text.is_empty() {
        store(db, &place, text).await?;
    }
    Ok(())
}

async fn list(
    State(state): State<AppState>,
    Path((group_id, type_id)): Path<(i32, i32)>,
) -> Result<Json<TextList>, ApiError> {
    let transaction = state.db.begin().await?;
    let db = &transaction;
    let group = find_group(db, group_id).await?;
    let report_type = find_type(db, type_id).await?;
    let year = find_year(db, group.school_year_id).await?;
    let subject = subject::Entity::find_by_id(group.subject_id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    let mut texts: HashMap<i32, String> = report_text::Entity::find()
        .find_also_related(enrollment::Entity)
        .filter(enrollment::Column::SchoolYearId.eq(year.id))
        .filter(report_text::Column::SubjectId.eq(subject.id))
        .filter(report_text::Column::ReportTypeId.eq(type_id))
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(row, entry)| Some((entry?.student_id, row.text)))
        .collect();
    let (_, end) = period_of(&year, report_type.period);
    let mut periods: HashMap<i32, Vec<group_membership::Model>> = HashMap::new();
    for row in group_membership::Entity::find()
        .filter(group_membership::Column::LearningGroupId.eq(group_id))
        .all(db)
        .await?
    {
        periods.entry(row.student_id).or_default().push(row);
    }
    let students = load_students(db, year.id)
        .await?
        .into_iter()
        .filter_map(|student| {
            let rows = periods.get(&student.id)?;
            let text = texts.remove(&student.id);
            // Who joins later has nothing to report yet.
            let in_period = rows
                .iter()
                .any(|row| row.joined_on.is_none_or(|date| date <= end));
            if text.is_none() && !in_period {
                return None;
            }
            let last = rows.iter().max_by_key(|row| row.joined_on)?;
            Some(ListedStudent {
                left_on: last.left_on,
                text,
                student,
            })
        })
        .collect();
    Ok(Json(TextList {
        learning_group_name: group.name,
        subject_name: subject.name,
        school_year_name: year.name,
        report_type_name: report_type.name,
        students,
    }))
}

async fn show(
    State(state): State<AppState>,
    Path((group_id, type_id, student_id)): Path<(i32, i32, i32)>,
) -> Result<Json<Draft>, ApiError> {
    let transaction = state.db.begin().await?;
    let place = find_place(&transaction, group_id, type_id, student_id).await?;
    let phrases = load_phrases(&transaction, type_id).await?;
    let sections = sections_of(&transaction, &place, &phrases).await?;
    Ok(Json(Draft {
        text: find_text(&transaction, &place).await?.map(|row| row.text),
        suggestion: suggest(&sections, &place.report_type),
        notes: notes_of(&transaction, &place).await?,
        sections,
    }))
}

/// Puts the sentences of the chosen sections together. Nothing is saved.
async fn compose(
    State(state): State<AppState>,
    Path((group_id, type_id, student_id)): Path<(i32, i32, i32)>,
    Json(input): Json<ComposeInput>,
) -> Result<Json<Composed>, ApiError> {
    let transaction = state.db.begin().await?;
    let place = find_place(&transaction, group_id, type_id, student_id).await?;
    let phrases = load_phrases(&transaction, type_id).await?;
    let text = join(&phrases, &input.choices, &place.student)?;
    if text.is_empty() {
        return Err(ApiError::invalid(
            "Zu den gewählten Abschnitten und Stufen gibt es keinen Satz.",
        ));
    }
    Ok(Json(Composed { text }))
}

async fn save(
    State(state): State<AppState>,
    Path((group_id, type_id, student_id)): Path<(i32, i32, i32)>,
    Json(input): Json<TextInput>,
) -> Result<StatusCode, ApiError> {
    let text = clean_text(&input.text)?;
    let transaction = state.db.begin().await?;
    let place = find_place(&transaction, group_id, type_id, student_id).await?;
    store(&transaction, &place, text).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(state): State<AppState>,
    Path((group_id, type_id, student_id)): Path<(i32, i32, i32)>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    let place = find_place(&transaction, group_id, type_id, student_id).await?;
    let text = find_text(&transaction, &place)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    report_text::Entity::delete_by_id(text.id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_are_rounded_half_up() {
        assert_eq!(level_of(&[0; LEVELS]), None);
        assert_eq!(level_of(&[0, 0, 4, 0, 0]), Some(3));
        assert_eq!(level_of(&[0, 0, 1, 1, 0]), Some(4));
        assert_eq!(level_of(&[0, 1, 1, 0, 0]), Some(3));
        // 12 ratings, 2 of them with 5 stars, stay at 3.
        assert_eq!(level_of(&[0, 0, 10, 0, 2]), Some(3));
        assert_eq!(level_of(&[3, 0, 0, 0, 0]), Some(1));
        assert_eq!(level_of(&[0, 0, 0, 0, 3]), Some(5));
    }

    #[test]
    fn the_most_observed_sections_are_suggested_in_catalog_order() {
        let now = now();
        let report_type = report_type::Model {
            id: 1,
            name: "Probe".to_owned(),
            period: Period::SchoolYear,
            sentence_count: 2,
            min_observations: 3,
            created_at: now,
            updated_at: now,
        };
        let sections: Vec<Section> = [0, 4, 2, 4, 9, 4]
            .into_iter()
            .enumerate()
            .map(|(id, count)| {
                let stars = [0, 0, count, 0, 0];
                Section {
                    id: id as i32,
                    catalog_title: String::new(),
                    number: String::new(),
                    title: String::new(),
                    stars,
                    level: level_of(&stars),
                    sentences: Texts::default(),
                }
            })
            .collect();
        let ids: Vec<i32> = suggest(&sections, &report_type)
            .iter()
            .map(|choice| choice.section_id)
            .collect();
        assert_eq!(ids, [1, 4]);
    }
}
