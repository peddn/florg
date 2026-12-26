//! The records of a learning group in a period, to be printed or copied
//! (concept W7; data model D-N12 and D-N13). Always computed.

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::NaiveDate;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{SectionNode, load_trees},
    distribution::plans_of,
    entity::{
        learning_unit,
        lesson_block::{self, Status},
    },
    error::ApiError,
    learning_group::find_group,
    learning_unit::{competencies_of, techniques_of},
    lesson_record::{self, absences_of, today},
    school_year::find_year,
    student::{StudentRow, load_rows},
    technique::load_all,
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new().route("/learning-groups/{id}/record-list", get(show))
}

#[derive(Deserialize)]
struct Period {
    /// Without it: the first school day.
    from: Option<NaiveDate>,
    /// Without it: today.
    to: Option<NaiveDate>,
}

#[derive(Serialize)]
struct RecordList {
    learning_group_name: String,
    school_year_name: String,
    /// The period the list covers, within the school year.
    from: NaiveDate,
    to: NaiveDate,
    held_lessons: i32,
    cancelled_lessons: i32,
    open_lessons: i32,
    blocks: Vec<Block>,
    /// The learning units held in the period, in the order of the plan.
    units: Vec<Unit>,
}

#[derive(Serialize)]
struct Block {
    id: i32,
    date: NaiveDate,
    first_period: i32,
    duration: i32,
    status: Status,
    cancel_reason: Option<String>,
    /// `None` for cancelled blocks and those without a record (W3b).
    record: Option<Record>,
}

#[derive(Serialize)]
struct Record {
    /// `None` means "Ohne Lerneinheit".
    learning_unit_name: Option<String>,
    /// Names of the techniques that were used, else those of the learning
    /// unit (W7b). Sorted.
    techniques: Vec<String>,
    remark: Option<String>,
    /// In display order.
    absent_students: Vec<StudentRow>,
}

#[derive(Serialize)]
struct Unit {
    id: i32,
    name: String,
    lessons: i32,
    /// In the order of the catalogs.
    competencies: Vec<Competency>,
}

#[derive(Clone, Serialize)]
struct Competency {
    #[serde(skip)]
    id: i32,
    /// Number of its section, e.g. "1.5.2".
    number: String,
    text: String,
}

/// Adds the competencies of sections and everything below, in order.
fn collect(sections: &[SectionNode], list: &mut Vec<Competency>) {
    for section in sections {
        for competency in &section.competencies {
            list.push(Competency {
                id: competency.id.unwrap_or_default(),
                number: section.number.clone(),
                text: competency.text.clone(),
            });
        }
        collect(&section.sections, list);
    }
}

async fn units_of(
    db: &impl ConnectionTrait,
    held: Vec<(learning_unit::Model, i32)>,
) -> Result<Vec<Unit>, ApiError> {
    let models: Vec<_> = held.iter().map(|(unit, _)| unit.clone()).collect();
    let assigned = competencies_of(db, &models).await?;
    let mut all = Vec::new();
    for tree in load_trees(db, true).await? {
        collect(&tree.sections, &mut all);
    }
    Ok(held
        .into_iter()
        .map(|(unit, lessons)| {
            let ids = assigned.get(&unit.id).map_or(&[][..], Vec::as_slice);
            Unit {
                competencies: all
                    .iter()
                    .filter(|competency| ids.contains(&competency.id))
                    .cloned()
                    .collect(),
                id: unit.id,
                name: unit.name,
                lessons,
            }
        })
        .collect())
}

async fn load(
    db: &impl ConnectionTrait,
    group_id: i32,
    period: &Period,
    today: NaiveDate,
) -> Result<RecordList, ApiError> {
    let group = find_group(db, group_id).await?;
    let year = find_year(db, group.school_year_id).await?;
    if let (Some(from), Some(to)) = (period.from, period.to)
        && from > to
    {
        return Err(ApiError::invalid(
            "Der Beginn des Zeitraums liegt nach seinem Ende.",
        ));
    }
    if period.from.is_some_and(|date| date > year.end_date)
        || period.to.is_some_and(|date| date < year.start_date)
    {
        return Err(ApiError::invalid(
            "Der Zeitraum liegt außerhalb des Schuljahres.",
        ));
    }
    let within = |date: NaiveDate| date.clamp(year.start_date, year.end_date);
    let from = within(period.from.unwrap_or(year.start_date));
    // A period that starts in the future is just empty.
    let to = within(period.to.unwrap_or(today)).max(from);

    let plan = plans_of(db, vec![group_id])
        .await?
        .remove(&group_id)
        .unwrap_or_default();
    let blocks: Vec<_> = lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.eq(group_id))
        .filter(lesson_block::Column::Date.between(from, to))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .order_by_asc(lesson_block::Column::Id)
        .all(db)
        .await?
        .into_iter()
        .filter(|block| {
            let settled = block.status == Status::Cancelled || plan.records.contains_key(&block.id);
            block.date < today || (block.date == today && settled)
        })
        .collect();

    let record_ids: Vec<i32> = blocks
        .iter()
        .filter_map(|block| plan.records.get(&block.id))
        .map(|record| record.id)
        .collect();
    let used = lesson_record::techniques_of(db, record_ids.clone()).await?;
    let planned = techniques_of(db, &plan.units).await?;
    let absences = absences_of(db, record_ids).await?;
    let techniques = load_all(db).await?;
    let students = load_rows(db, year.id).await?;

    let (mut held_lessons, mut cancelled_lessons, mut open_lessons) = (0, 0, 0);
    let mut lessons_of: HashMap<i32, i32> = HashMap::new();
    let mut rows = Vec::new();
    for block in blocks {
        let record = plan.records.get(&block.id).map(|record| {
            let unit = record
                .learning_unit_id
                .and_then(|id| plan.units.iter().find(|unit| unit.id == id));
            if let Some(unit) = unit {
                *lessons_of.entry(unit.id).or_default() += block.duration;
            }
            let technique_ids = used
                .get(&record.id)
                .or_else(|| planned.get(&unit?.id))
                .map_or(&[][..], Vec::as_slice);
            let absent = absences.get(&record.id).map_or(&[][..], Vec::as_slice);
            Record {
                learning_unit_name: unit.map(|unit| unit.name.clone()),
                techniques: techniques
                    .iter()
                    .filter(|technique| technique_ids.contains(&technique.id))
                    .map(|technique| technique.name.clone())
                    .collect(),
                remark: record.remark.clone(),
                absent_students: students
                    .iter()
                    .filter(|student| absent.contains(&student.id))
                    .cloned()
                    .collect(),
            }
        });
        *match (&record, block.status) {
            (Some(_), _) => &mut held_lessons,
            (None, Status::Cancelled) => &mut cancelled_lessons,
            (None, _) => &mut open_lessons,
        } += block.duration;
        rows.push(Block {
            id: block.id,
            date: block.date,
            first_period: block.first_period,
            duration: block.duration,
            status: block.status,
            cancel_reason: block.cancel_reason,
            record,
        });
    }
    let held = plan
        .units
        .into_iter()
        .filter_map(|unit| {
            let lessons = *lessons_of.get(&unit.id)?;
            Some((unit, lessons))
        })
        .collect();

    Ok(RecordList {
        learning_group_name: group.name,
        school_year_name: year.name,
        from,
        to,
        held_lessons,
        cancelled_lessons,
        open_lessons,
        blocks: rows,
        units: units_of(db, held).await?,
    })
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Query(period): Query<Period>,
) -> Result<Json<RecordList>, ApiError> {
    let transaction = state.db.begin().await?;
    Ok(Json(load(&transaction, id, &period, today()).await?))
}
