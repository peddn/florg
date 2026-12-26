//! One week of all learning groups of a school year (concept W1; data
//! model D-N1 and D-N2). Computed from blocks and annual plans.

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
    entity::{
        learning_group, learning_unit,
        lesson_block::{self, Status},
        school_year,
    },
    error::ApiError,
    learning_unit::techniques_of,
    lesson_block::{block_units, cycle_weeks},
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
    /// `None` for cancelled blocks and after the last unit (D-J2).
    learning_unit: Option<Unit>,
    /// The group has an annual plan, but no unit is left for this block
    /// (D-J4).
    unplanned: bool,
}

#[derive(Serialize)]
struct Unit {
    id: i32,
    name: String,
    description: Option<String>,
    /// Names of the techniques, sorted.
    techniques: Vec<String>,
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

    // The learning units of these blocks, and which groups have a plan.
    let mut units: HashMap<i32, learning_unit::Model> = HashMap::new();
    let mut planned_groups = BTreeSet::new();
    let group_ids: BTreeSet<_> = blocks.iter().map(|block| block.learning_group_id).collect();
    for group_id in group_ids {
        let of_group = block_units(db, group_id).await?;
        // With a plan, at least the first block has a learning unit.
        if !of_group.is_empty() {
            planned_groups.insert(group_id);
        }
        units.extend(of_group);
    }
    units.retain(|id, _| blocks.iter().any(|block| block.id == *id));
    let shown: Vec<_> = units.values().cloned().collect();
    let technique_ids = techniques_of(db, &shown).await?;
    let techniques = load_all(db).await?;
    let technique_names = |unit_id: i32| -> Vec<String> {
        let ids = technique_ids.get(&unit_id).map_or(&[][..], Vec::as_slice);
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
        let learning_unit = units.remove(&block.id).map(|unit| Unit {
            techniques: technique_names(unit.id),
            id: unit.id,
            name: unit.name,
            description: unit.description,
        });
        let day = (block.date - monday).num_days() as usize;
        days[day].blocks.push(Block {
            unplanned: learning_unit.is_none()
                && block.status != Status::Cancelled
                && planned_groups.contains(&block.learning_group_id),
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
    })
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Query(query): Query<WeekQuery>,
) -> Result<Json<Week>, ApiError> {
    let transaction = state.db.begin().await?;
    let year = find_year(&transaction, id).await?;
    Ok(Json(load(&transaction, &year, &query).await?))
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
