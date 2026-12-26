//! Topic areas: a small list maintained by the teacher, shared by all
//! learning groups and school years (concept, J2).

use std::collections::{BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, PaginatorTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::checked_competencies,
    db::now,
    entity::{learning_unit, topic_area, topic_area_competency, topic_area_technique},
    error::ApiError,
    technique::checked_techniques,
    validate::{clean_name, same_name},
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/topic-areas", get(list).post(create))
        .route("/topic-areas/{id}", put(update).delete(remove))
}

#[derive(Serialize)]
struct TopicArea {
    id: i32,
    name: String,
    /// What new learning units start with (J4).
    competency_ids: Vec<i32>,
    technique_ids: Vec<i32>,
}

#[derive(Deserialize)]
struct TopicAreaInput {
    name: String,
    competency_ids: Vec<i32>,
    technique_ids: Vec<i32>,
}

/// All topic areas, sorted by name without regard to case.
pub async fn load_all(db: &impl ConnectionTrait) -> Result<Vec<topic_area::Model>, ApiError> {
    let mut areas = topic_area::Entity::find().all(db).await?;
    areas.sort_by_key(|area| area.name.to_lowercase());
    Ok(areas)
}

/// Rejects a name that another topic area already uses.
async fn ensure_unique(
    db: &impl ConnectionTrait,
    name: &str,
    except_id: Option<i32>,
) -> Result<(), ApiError> {
    let taken = load_all(db)
        .await?
        .iter()
        .any(|other| Some(other.id) != except_id && same_name(&other.name, name));
    if taken {
        return Err(ApiError::conflict(
            "Einen Themenbereich mit diesem Namen gibt es schon.",
        ));
    }
    Ok(())
}

async fn find(db: &impl ConnectionTrait, id: i32) -> Result<topic_area::Model, ApiError> {
    topic_area::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<TopicArea>>, ApiError> {
    Ok(Json(load_list(&state.db).await?))
}

/// All topic areas with their competencies and techniques, in display order.
async fn load_list(db: &impl ConnectionTrait) -> Result<Vec<TopicArea>, ApiError> {
    let mut competencies: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in topic_area_competency::Entity::find()
        .order_by_asc(topic_area_competency::Column::CompetencyId)
        .all(db)
        .await?
    {
        competencies
            .entry(row.topic_area_id)
            .or_default()
            .push(row.competency_id);
    }
    let mut techniques: HashMap<i32, Vec<i32>> = HashMap::new();
    for row in topic_area_technique::Entity::find()
        .order_by_asc(topic_area_technique::Column::TechniqueId)
        .all(db)
        .await?
    {
        techniques
            .entry(row.topic_area_id)
            .or_default()
            .push(row.technique_id);
    }
    let areas = load_all(db).await?.into_iter().map(|area| TopicArea {
        competency_ids: competencies.remove(&area.id).unwrap_or_default(),
        technique_ids: techniques.remove(&area.id).unwrap_or_default(),
        id: area.id,
        name: area.name,
    });
    Ok(areas.collect())
}

/// Replaces the competencies of a topic area. Existing learning units keep
/// theirs (J4).
async fn set_competencies(
    db: &impl ConnectionTrait,
    id: i32,
    competency_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    topic_area_competency::Entity::delete_many()
        .filter(topic_area_competency::Column::TopicAreaId.eq(id))
        .exec(db)
        .await?;
    if competency_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = competency_ids
        .iter()
        .map(|&competency_id| topic_area_competency::ActiveModel {
            topic_area_id: Set(id),
            competency_id: Set(competency_id),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    topic_area_competency::Entity::insert_many(rows)
        .exec(db)
        .await?;
    Ok(())
}

/// Replaces the techniques of a topic area. Existing learning units keep
/// theirs (J4).
async fn set_techniques(
    db: &impl ConnectionTrait,
    id: i32,
    technique_ids: &BTreeSet<i32>,
) -> Result<(), ApiError> {
    topic_area_technique::Entity::delete_many()
        .filter(topic_area_technique::Column::TopicAreaId.eq(id))
        .exec(db)
        .await?;
    if technique_ids.is_empty() {
        return Ok(());
    }
    let now = now();
    let rows = technique_ids
        .iter()
        .map(|&technique_id| topic_area_technique::ActiveModel {
            topic_area_id: Set(id),
            technique_id: Set(technique_id),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        });
    topic_area_technique::Entity::insert_many(rows)
        .exec(db)
        .await?;
    Ok(())
}

/// Creates a topic area after checking the rules of the data model.
pub async fn insert(
    db: &impl ConnectionTrait,
    name: &str,
    competency_ids: Vec<i32>,
    technique_ids: Vec<i32>,
) -> Result<topic_area::Model, ApiError> {
    let name = clean_name(name)?;
    ensure_unique(db, &name, None).await?;
    let competency_ids = checked_competencies(db, competency_ids).await?;
    let technique_ids = checked_techniques(db, technique_ids).await?;
    let now = now();
    let area = topic_area::ActiveModel {
        name: Set(name),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?;
    set_competencies(db, area.id, &competency_ids).await?;
    set_techniques(db, area.id, &technique_ids).await?;
    Ok(area)
}

/// The topic area with this name, created without presets if missing.
pub async fn find_or_insert(
    db: &impl ConnectionTrait,
    name: &str,
) -> Result<topic_area::Model, ApiError> {
    let found = load_all(db)
        .await?
        .into_iter()
        .find(|area| same_name(&area.name, name));
    match found {
        Some(area) => Ok(area),
        None => insert(db, name, Vec::new(), Vec::new()).await,
    }
}

async fn show(db: &impl ConnectionTrait, id: i32) -> Result<TopicArea, ApiError> {
    load_list(db)
        .await?
        .into_iter()
        .find(|area| area.id == id)
        .ok_or(ApiError::NOT_FOUND)
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<TopicAreaInput>,
) -> Result<(StatusCode, Json<TopicArea>), ApiError> {
    let transaction = state.db.begin().await?;
    let area = insert(
        &transaction,
        &input.name,
        input.competency_ids,
        input.technique_ids,
    )
    .await?;
    let area = show(&transaction, area.id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(area)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<TopicAreaInput>,
) -> Result<Json<TopicArea>, ApiError> {
    let name = clean_name(&input.name)?;
    let transaction = state.db.begin().await?;
    let area = find(&transaction, id).await?;
    ensure_unique(&transaction, &name, Some(id)).await?;
    let competency_ids = checked_competencies(&transaction, input.competency_ids).await?;
    let technique_ids = checked_techniques(&transaction, input.technique_ids).await?;

    let mut area = area.into_active_model();
    area.name = Set(name);
    area.updated_at = Set(now());
    area.update(&transaction).await?;
    set_competencies(&transaction, id, &competency_ids).await?;
    set_techniques(&transaction, id, &technique_ids).await?;
    let area = show(&transaction, id).await?;
    transaction.commit().await?;
    Ok(Json(area))
}

/// Deletes a topic area unless a learning unit still uses it.
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    find(&state.db, id).await?;
    let in_use = learning_unit::Entity::find()
        .filter(learning_unit::Column::TopicAreaId.eq(id))
        .count(&state.db)
        .await?;
    if in_use > 0 {
        return Err(ApiError::conflict(
            "Der Themenbereich wird noch von einer Lerneinheit genutzt.",
        ));
    }
    topic_area::Entity::delete_by_id(id).exec(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}
