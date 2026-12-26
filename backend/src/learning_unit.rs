//! The annual plan of a learning group: its learning units in order
//! (concept, J1 to J5; data model, `learning_unit`).

use std::collections::{BTreeSet, HashMap};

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
    catalog::checked_competencies,
    db::now,
    distribution::{missing_lessons, units_of_blocks},
    entity::{
        learning_unit::{self, Kind},
        learning_unit_competency, learning_unit_technique, topic_area,
    },
    error::ApiError,
    learning_group::find_group,
    lesson_block::active_blocks_of,
    technique::checked_techniques,
    validate::clean_name,
};

/// Far above the lessons of any school year.
const MAX_LESSON_QUOTA: i32 = 500;
const MAX_DESCRIPTION_LENGTH: usize = 2000;

/// Routes of this module. All of them need a session. Every change answers
/// with the whole plan.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/learning-groups/{id}/learning-units",
            get(show).post(create),
        )
        .route("/learning-groups/{id}/learning-units/copy", post(copy))
        .route("/learning-units/{id}", put(update).delete(remove))
        .route("/learning-units/{id}/move", post(shift))
}

#[derive(Serialize)]
pub struct Plan {
    /// Available lessons of the learning group (D-B6).
    lesson_budget: i64,
    /// Sum of all quotas. May exceed the budget (J5).
    planned_lessons: i64,
    /// In the order of the plan.
    units: Vec<Unit>,
}

#[derive(Serialize)]
struct Unit {
    id: i32,
    name: String,
    topic_area_id: i32,
    topic_area_name: String,
    kind: Kind,
    lesson_quota: i32,
    description: Option<String>,
    competency_ids: Vec<i32>,
    technique_ids: Vec<i32>,
    /// Days of the first and the last block. `None` without a block.
    first_date: Option<NaiveDate>,
    last_date: Option<NaiveDate>,
    block_count: usize,
    /// Lessons that do not fit into the school year any more (D-J3).
    missing_lessons: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitInput {
    pub name: String,
    pub topic_area_id: i32,
    pub kind: Kind,
    pub lesson_quota: i32,
    pub description: Option<String>,
    pub competency_ids: Vec<i32>,
    pub technique_ids: Vec<i32>,
}

#[derive(Deserialize)]
struct CopyInput {
    unit_ids: BTreeSet<i32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Up,
    Down,
}

#[derive(Deserialize)]
struct MoveInput {
    direction: Direction,
}

/// Checks what does not depend on the database and returns the name and the
/// description without surrounding spaces.
pub fn clean_fields(
    name: &str,
    lesson_quota: i32,
    description: Option<&str>,
) -> Result<(String, Option<String>), ApiError> {
    let name = clean_name(name)?;
    if !(1..=MAX_LESSON_QUOTA).contains(&lesson_quota) {
        return Err(ApiError::invalid(
            "Die Stunden müssen zwischen 1 und 500 liegen.",
        ));
    }
    let description = description.map(str::trim).filter(|text| !text.is_empty());
    if description.is_some_and(|text| text.chars().count() > MAX_DESCRIPTION_LENGTH) {
        return Err(ApiError::invalid(
            "Die Beschreibung darf höchstens 2000 Zeichen lang sein.",
        ));
    }
    Ok((name, description.map(str::to_owned)))
}

impl UnitInput {
    async fn validated(self, db: &impl ConnectionTrait) -> Result<Self, ApiError> {
        let (name, description) =
            clean_fields(&self.name, self.lesson_quota, self.description.as_deref())?;
        topic_area::Entity::find_by_id(self.topic_area_id)
            .one(db)
            .await?
            .ok_or(ApiError::invalid("Diesen Themenbereich gibt es nicht."))?;
        Ok(Self {
            name,
            description,
            ..self
        })
    }
}

/// The learning units of a group in the order of the plan.
pub async fn units_of(
    db: &impl ConnectionTrait,
    group_id: i32,
) -> Result<Vec<learning_unit::Model>, ApiError> {
    Ok(learning_unit::Entity::find()
        .filter(learning_unit::Column::LearningGroupId.eq(group_id))
        .order_by_asc(learning_unit::Column::Position)
        .order_by_asc(learning_unit::Column::Id)
        .all(db)
        .await?)
}

/// Planned lessons per learning group. Groups without a plan are missing.
pub async fn planned_lessons(
    db: &impl ConnectionTrait,
    group_ids: Vec<i32>,
) -> Result<HashMap<i32, i64>, ApiError> {
    let rows: Vec<(i32, i64)> = learning_unit::Entity::find()
        .select_only()
        .column(learning_unit::Column::LearningGroupId)
        .column_as(learning_unit::Column::LessonQuota.sum(), "planned_lessons")
        .filter(learning_unit::Column::LearningGroupId.is_in(group_ids))
        .group_by(learning_unit::Column::LearningGroupId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

/// The competencies of learning units, by unit id.
pub async fn competencies_of(
    db: &impl ConnectionTrait,
    units: &[learning_unit::Model],
) -> Result<HashMap<i32, Vec<i32>>, ApiError> {
    let mut competencies: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in learning_unit_competency::Entity::find()
        .filter(
            learning_unit_competency::Column::LearningUnitId
                .is_in(units.iter().map(|unit| unit.id)),
        )
        .order_by_asc(learning_unit_competency::Column::CompetencyId)
        .all(db)
        .await?
    {
        competencies
            .entry(row.learning_unit_id)
            .or_default()
            .push(row.competency_id);
    }
    Ok(competencies)
}

/// The techniques of learning units, by unit id.
pub async fn techniques_of(
    db: &impl ConnectionTrait,
    units: &[learning_unit::Model],
) -> Result<HashMap<i32, Vec<i32>>, ApiError> {
    let mut techniques: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in learning_unit_technique::Entity::find()
        .filter(
            learning_unit_technique::Column::LearningUnitId.is_in(units.iter().map(|unit| unit.id)),
        )
        .order_by_asc(learning_unit_technique::Column::TechniqueId)
        .all(db)
        .await?
    {
        techniques
            .entry(row.learning_unit_id)
            .or_default()
            .push(row.technique_id);
    }
    Ok(techniques)
}

/// Replaces the competencies of a learning unit.
async fn set_competencies(
    db: &impl ConnectionTrait,
    id: i32,
    competency_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    learning_unit_competency::Entity::delete_many()
        .filter(learning_unit_competency::Column::LearningUnitId.eq(id))
        .exec(db)
        .await?;
    if competency_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = competency_ids
        .iter()
        .map(|&competency_id| learning_unit_competency::ActiveModel {
            learning_unit_id: Set(id),
            competency_id: Set(competency_id),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    learning_unit_competency::Entity::insert_many(rows)
        .exec(db)
        .await?;
    Ok(())
}

/// Replaces the techniques of a learning unit.
async fn set_techniques(
    db: &impl ConnectionTrait,
    id: i32,
    technique_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    learning_unit_technique::Entity::delete_many()
        .filter(learning_unit_technique::Column::LearningUnitId.eq(id))
        .exec(db)
        .await?;
    if technique_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = technique_ids
        .iter()
        .map(|&technique_id| learning_unit_technique::ActiveModel {
            learning_unit_id: Set(id),
            technique_id: Set(technique_id),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    learning_unit_technique::Entity::insert_many(rows)
        .exec(db)
        .await?;
    Ok(())
}

pub async fn load_plan(db: &impl ConnectionTrait, group_id: i32) -> Result<Plan, ApiError> {
    let areas: HashMap<i32, String> = topic_area::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .map(|area| (area.id, area.name))
        .collect();
    let units = units_of(db, group_id).await?;
    let mut competencies = competencies_of(db, &units).await?;
    let mut techniques = techniques_of(db, &units).await?;
    let quotas: Vec<_> = units.iter().map(|unit| unit.lesson_quota).collect();
    let blocks = active_blocks_of(db, group_id).await?;
    let durations: Vec<_> = blocks.iter().map(|block| block.duration).collect();
    let lesson_budget = durations.iter().copied().map(i64::from).sum();

    let mut dates: Vec<Vec<NaiveDate>> = vec![Vec::new(); units.len()];
    for (block, unit) in blocks.iter().zip(units_of_blocks(&quotas, &durations)) {
        if let Some(unit) = unit {
            dates[unit].push(block.date);
        }
    }

    let units = units
        .into_iter()
        .zip(dates)
        .zip(missing_lessons(&quotas, lesson_budget))
        .map(|((unit, dates), missing_lessons)| Unit {
            id: unit.id,
            name: unit.name,
            topic_area_id: unit.topic_area_id,
            topic_area_name: areas.get(&unit.topic_area_id).cloned().unwrap_or_default(),
            kind: unit.kind,
            lesson_quota: unit.lesson_quota,
            description: unit.description,
            competency_ids: competencies.remove(&unit.id).unwrap_or_default(),
            technique_ids: techniques.remove(&unit.id).unwrap_or_default(),
            first_date: dates.first().copied(),
            last_date: dates.last().copied(),
            block_count: dates.len(),
            missing_lessons,
        })
        .collect();
    Ok(Plan {
        lesson_budget,
        planned_lessons: quotas.into_iter().map(i64::from).sum(),
        units,
    })
}

async fn find(db: &impl ConnectionTrait, id: i32) -> Result<learning_unit::Model, ApiError> {
    learning_unit::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Adds a learning unit at the end of the plan.
pub async fn insert(
    db: &impl ConnectionTrait,
    group_id: i32,
    input: UnitInput,
) -> Result<learning_unit::Model, ApiError> {
    find_group(db, group_id).await?;
    let input = input.validated(db).await?;
    let competency_ids = checked_competencies(db, input.competency_ids).await?;
    let technique_ids = checked_techniques(db, input.technique_ids).await?;
    let position = units_of(db, group_id)
        .await?
        .last()
        .map_or(1, |unit| unit.position + 1);
    let now = now();
    let unit = learning_unit::ActiveModel {
        learning_group_id: Set(group_id),
        topic_area_id: Set(input.topic_area_id),
        name: Set(input.name),
        kind: Set(input.kind),
        lesson_quota: Set(input.lesson_quota),
        description: Set(input.description),
        position: Set(position),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?;
    set_competencies(db, unit.id, &competency_ids).await?;
    set_techniques(db, unit.id, &technique_ids).await?;
    Ok(unit)
}

async fn show(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
) -> Result<Json<Plan>, ApiError> {
    find_group(&state.db, group_id).await?;
    Ok(Json(load_plan(&state.db, group_id).await?))
}

async fn create(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
    Json(input): Json<UnitInput>,
) -> Result<(StatusCode, Json<Plan>), ApiError> {
    let transaction = state.db.begin().await?;
    insert(&transaction, group_id, input).await?;
    let plan = load_plan(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(plan)))
}

/// The learning units with these ids in the order of their plan. Rejects ids
/// that do not exist, and none at all.
pub async fn chosen_units(
    db: &impl ConnectionTrait,
    ids: &BTreeSet<i32>,
) -> Result<Vec<learning_unit::Model>, ApiError> {
    let units = learning_unit::Entity::find()
        .filter(learning_unit::Column::Id.is_in(ids.iter().copied()))
        .order_by_asc(learning_unit::Column::LearningGroupId)
        .order_by_asc(learning_unit::Column::Position)
        .order_by_asc(learning_unit::Column::Id)
        .all(db)
        .await?;
    if units.is_empty() || units.len() != ids.len() {
        return Err(ApiError::invalid(
            "Eine der Lerneinheiten gibt es nicht mehr. Lade die Seite neu.",
        ));
    }
    Ok(units)
}

/// Copies learning units, usually of another group, to the end of the plan
/// (J7). They keep their order.
async fn copy(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
    Json(input): Json<CopyInput>,
) -> Result<(StatusCode, Json<Plan>), ApiError> {
    let transaction = state.db.begin().await?;
    find_group(&transaction, group_id).await?;
    let units = chosen_units(&transaction, &input.unit_ids).await?;
    let mut competencies = competencies_of(&transaction, &units).await?;
    let mut techniques = techniques_of(&transaction, &units).await?;
    for unit in units {
        let copy = UnitInput {
            name: unit.name,
            topic_area_id: unit.topic_area_id,
            kind: unit.kind,
            lesson_quota: unit.lesson_quota,
            description: unit.description,
            competency_ids: competencies.remove(&unit.id).unwrap_or_default(),
            technique_ids: techniques.remove(&unit.id).unwrap_or_default(),
        };
        insert(&transaction, group_id, copy).await?;
    }
    let plan = load_plan(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(plan)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<UnitInput>,
) -> Result<Json<Plan>, ApiError> {
    let transaction = state.db.begin().await?;
    let unit = find(&transaction, id).await?;
    let group_id = unit.learning_group_id;
    let input = input.validated(&transaction).await?;
    let competency_ids = checked_competencies(&transaction, input.competency_ids).await?;
    let technique_ids = checked_techniques(&transaction, input.technique_ids).await?;

    let mut unit = unit.into_active_model();
    unit.name = Set(input.name);
    unit.topic_area_id = Set(input.topic_area_id);
    unit.kind = Set(input.kind);
    unit.lesson_quota = Set(input.lesson_quota);
    unit.description = Set(input.description);
    unit.updated_at = Set(now());
    unit.update(&transaction).await?;
    set_competencies(&transaction, id, &competency_ids).await?;
    set_techniques(&transaction, id, &technique_ids).await?;
    let plan = load_plan(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(plan))
}

/// Swaps a learning unit with its neighbour. At the end of the plan nothing
/// changes.
async fn shift(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<MoveInput>,
) -> Result<Json<Plan>, ApiError> {
    let transaction = state.db.begin().await?;
    let unit = find(&transaction, id).await?;
    let group_id = unit.learning_group_id;
    let units = units_of(&transaction, group_id).await?;
    let index = units.iter().position(|other| other.id == id);
    let neighbour = index
        .and_then(|index| match input.direction {
            Direction::Up => index.checked_sub(1),
            Direction::Down => index.checked_add(1),
        })
        .and_then(|index| units.get(index));
    if let Some(neighbour) = neighbour {
        let now = now();
        for (moved, position) in [(&unit, neighbour.position), (neighbour, unit.position)] {
            let mut moved = moved.clone().into_active_model();
            moved.position = Set(position);
            moved.updated_at = Set(now);
            moved.update(&transaction).await?;
        }
    }
    let plan = load_plan(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(plan))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Plan>, ApiError> {
    let transaction = state.db.begin().await?;
    let unit = find(&transaction, id).await?;
    learning_unit::Entity::delete_by_id(id)
        .exec(&transaction)
        .await?;
    let plan = load_plan(&transaction, unit.learning_group_id).await?;
    transaction.commit().await?;
    Ok(Json(plan))
}
