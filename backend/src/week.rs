//! One week of all learning groups of a school year (concept W1; data
//! model D-N1 and D-N2). Computed from blocks, annual plans and records.

use std::collections::{BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::{Duration, NaiveDate};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState, calendar,
    distribution::plans_of,
    entity::{
        learning_group, learning_unit,
        lesson_block::{self, Status},
        school_year,
    },
    error::ApiError,
    learning_unit::techniques_of,
    lesson_block::cycle_weeks,
    lesson_record::{self, today},
    note::note_counts_of,
    observation::rated_students_of,
    school_year::{find_periods, find_year},
    technique::load_all,
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new().route("/school-years/{id}/week", get(show))
}

#[derive(Deserialize)]
struct WeekQuery {
    day: NaiveDate,
    /// Moves on to the next school day if `day` is none (D-N2).
    #[serde(default)]
    next_school_day: bool,
}

#[derive(Serialize)]
struct Week {
    monday: NaiveDate,
    /// Mondays of the weeks before and after. `None` at the ends of the
    /// school year.
    previous: Option<NaiveDate>,
    next: Option<NaiveDate>,
    /// 1 = week A, 2 = week B. `None` without an A/B cycle in this week.
    cycle_week: Option<i32>,
    /// Monday to Friday.
    days: Vec<Day>,
    /// Past blocks of the school year without a record (W3b).
    open_records: OpenRecords,
}

#[derive(Serialize)]
struct OpenRecords {
    count: usize,
    oldest: Option<OpenBlock>,
}

#[derive(Serialize)]
struct OpenBlock {
    id: i32,
    date: NaiveDate,
}

#[derive(Serialize)]
struct Day {
    date: NaiveDate,
    in_school_year: bool,
    /// Names of the school-free periods on this day.
    free_periods: Vec<String>,
    blocks: Vec<Block>,
}

#[derive(Serialize)]
struct Block {
    id: i32,
    learning_group_id: i32,
    learning_group_name: String,
    first_period: i32,
    duration: i32,
    status: Status,
    cancel_reason: Option<String>,
    /// The recorded unit, else the planned one (D-N5). `None` for cancelled
    /// blocks, without a learning unit and after the last one.
    learning_unit: Option<Unit>,
    /// The group has an annual plan, but no unit is left for this block
    /// (D-J4).
    unplanned: bool,
    record: Option<Record>,
    /// Whether the block can have a record (D-N4).
    recordable: bool,
    /// Whether it lies in the past without one (W3b).
    open: bool,
}

#[derive(Serialize)]
struct Unit {
    id: i32,
    name: String,
    description: Option<String>,
    /// Names of the techniques, sorted.
    techniques: Vec<String>,
}

#[derive(Serialize)]
struct Record {
    remark: Option<String>,
    technique_ids: Vec<i32>,
    /// Names of the techniques, sorted.
    techniques: Vec<String>,
    absent_student_ids: Vec<i32>,
    /// Empty without a rating (D-O1).
    rated_student_ids: BTreeSet<i32>,
    /// Only how many: the texts must not show on a projector (B8b).
    note_count: i64,
}

/// The day whose week is shown first: `day` or the next school day after
/// it, else the last one before it (D-N2). `day` itself without any.
fn start_day(day: NaiveDate, school_days: &[NaiveDate]) -> NaiveDate {
    school_days
        .iter()
        .find(|other| **other >= day)
        .or(school_days.last())
        .copied()
        .unwrap_or(day)
}

async fn load(
    db: &impl ConnectionTrait,
    year: &school_year::Model,
    query: &WeekQuery,
    today: NaiveDate,
) -> Result<Week, ApiError> {
    let periods = find_periods(db, year.id).await?;
    let mut day = query.day;
    if query.next_school_day {
        let free: Vec<_> = periods
            .iter()
            .map(|period| (period.start_date, period.end_date))
            .collect();
        let school_days: Vec<_> =
            calendar::school_days(year.start_date, year.end_date, &free).collect();
        day = start_day(day, &school_days);
    }
    // Days outside the school year lead to its first or last week.
    let monday = calendar::monday_of(day.clamp(year.start_date, year.end_date));
    let dates: Vec<_> = monday.iter_days().take(5).collect();

    let groups: HashMap<i32, String> = learning_group::Entity::find()
        .filter(learning_group::Column::SchoolYearId.eq(year.id))
        .all(db)
        .await?
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect();
    let blocks = lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.is_in(groups.keys().copied()))
        .filter(lesson_block::Column::Date.between(dates[0], dates[4]))
        .order_by_asc(lesson_block::Column::Date)
        .order_by_asc(lesson_block::Column::FirstPeriod)
        .order_by_asc(lesson_block::Column::Id)
        .all(db)
        .await?;

    let plans = plans_of(db, groups.keys().copied().collect()).await?;
    let mut open: Vec<_> = plans
        .values()
        .flat_map(|plan| {
            plan.blocks
                .iter()
                .filter(|block| block.date < today && !plan.records.contains_key(&block.id))
        })
        .collect();
    open.sort_by_key(|block| (block.date, block.first_period, block.id));

    // The learning units and records of the blocks of this week.
    let shown = |block: &lesson_block::Model| dates.contains(&block.date);
    let units: HashMap<i32, learning_unit::Model> = plans
        .values()
        .flat_map(|plan| plan.blocks_with_units())
        .filter(|(block, _)| shown(block))
        .filter_map(|(block, unit)| Some((block.id, unit?.clone())))
        .collect();
    let unit_list: Vec<_> = units.values().cloned().collect();
    let unit_techniques = techniques_of(db, &unit_list).await?;
    let record_ids: Vec<i32> = blocks
        .iter()
        .filter_map(|block| plans[&block.learning_group_id].records.get(&block.id))
        .map(|record| record.id)
        .collect();
    let mut record_techniques = lesson_record::techniques_of(db, record_ids.clone()).await?;
    let mut absences = lesson_record::absences_of(db, record_ids.clone()).await?;
    let mut rated_students = rated_students_of(db, record_ids.clone()).await?;
    let note_counts = note_counts_of(db, record_ids).await?;
    let techniques = load_all(db).await?;
    let names_of = |ids: &[i32]| -> Vec<String> {
        techniques
            .iter()
            .filter(|technique| ids.contains(&technique.id))
            .map(|technique| technique.name.clone())
            .collect()
    };

    let mut days: Vec<_> = dates
        .iter()
        .map(|&date| Day {
            date,
            in_school_year: (year.start_date..=year.end_date).contains(&date),
            free_periods: periods
                .iter()
                .filter(|period| (period.start_date..=period.end_date).contains(&date))
                .map(|period| period.name.clone())
                .collect(),
            blocks: Vec::new(),
        })
        .collect();
    for block in blocks {
        let plan = &plans[&block.learning_group_id];
        let learning_unit = units.get(&block.id).map(|unit| Unit {
            id: unit.id,
            name: unit.name.clone(),
            description: unit.description.clone(),
            techniques: names_of(unit_techniques.get(&unit.id).map_or(&[], Vec::as_slice)),
        });
        let record = plan.records.get(&block.id).map(|record| {
            let technique_ids = record_techniques.remove(&record.id).unwrap_or_default();
            Record {
                remark: record.remark.clone(),
                techniques: names_of(&technique_ids),
                technique_ids,
                absent_student_ids: absences.remove(&record.id).unwrap_or_default(),
                rated_student_ids: rated_students.remove(&record.id).unwrap_or_default(),
                note_count: note_counts.get(&record.id).copied().unwrap_or(0),
            }
        });
        let active = block.status != Status::Cancelled;
        let day = (block.date - monday).num_days() as usize;
        days[day].blocks.push(Block {
            unplanned: active
                && record.is_none()
                && learning_unit.is_none()
                && !plan.units.is_empty(),
            recordable: active && block.date <= today,
            open: active && record.is_none() && block.date < today,
            record,
            id: block.id,
            learning_group_id: block.learning_group_id,
            learning_group_name: groups[&block.learning_group_id].clone(),
            first_period: block.first_period,
            duration: block.duration,
            status: block.status,
            cancel_reason: block.cancel_reason,
            learning_unit,
        });
    }

    let previous = monday - Duration::days(7);
    let next = monday + Duration::days(7);
    Ok(Week {
        monday,
        previous: (previous >= calendar::monday_of(year.start_date)).then_some(previous),
        next: (next <= year.end_date).then_some(next),
        cycle_week: cycle_weeks(db, year, &dates)
            .await?
            .into_iter()
            .flatten()
            .next(),
        days,
        open_records: OpenRecords {
            count: open.len(),
            oldest: open.first().map(|block| OpenBlock {
                id: block.id,
                date: block.date,
            }),
        },
    })
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Query(query): Query<WeekQuery>,
) -> Result<Json<Week>, ApiError> {
    let transaction = state.db.begin().await?;
    let year = find_year(&transaction, id).await?;
    Ok(Json(load(&transaction, &year, &query, today()).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_week_shown_has_a_school_day() {
        let date = |day| NaiveDate::from_ymd_opt(2026, 9, day).unwrap();
        let school_days = [date(15), date(16), date(21)];
        assert_eq!(start_day(date(1), &school_days), date(15));
        assert_eq!(start_day(date(16), &school_days), date(16));
        assert_eq!(start_day(date(17), &school_days), date(21));
        assert_eq!(start_day(date(30), &school_days), date(21));
        assert_eq!(start_day(date(30), &[]), date(30));
    }
}
