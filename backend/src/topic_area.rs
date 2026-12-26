//! Topic areas: a small list maintained by the teacher, shared by all
//! learning groups and school years (concept, J2).

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, PaginatorTrait,
    QueryFilter, Set,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    db::now,
    entity::{learning_unit, topic_area},
    error::ApiError,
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
}

#[derive(Deserialize)]
struct TopicAreaInput {
    name: String,
}

impl From<topic_area::Model> for TopicArea {
    fn from(area: topic_area::Model) -> Self {
        Self {
            id: area.id,
            name: area.name,
        }
    }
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
    let areas = load_all(&state.db).await?;
    Ok(Json(areas.into_iter().map(Into::into).collect()))
}

/// Creates a topic area after checking the rules of the data model.
pub async fn insert(db: &impl ConnectionTrait, name: &str) -> Result<topic_area::Model, ApiError> {
    let name = clean_name(name)?;
    ensure_unique(db, &name, None).await?;
    let now = now();
    Ok(topic_area::ActiveModel {
        name: Set(name),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<TopicAreaInput>,
) -> Result<(StatusCode, Json<TopicArea>), ApiError> {
    let area = insert(&state.db, &input.name).await?;
    Ok((StatusCode::CREATED, Json(area.into())))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<TopicAreaInput>,
) -> Result<Json<TopicArea>, ApiError> {
    let name = clean_name(&input.name)?;
    let area = find(&state.db, id).await?;
    ensure_unique(&state.db, &name, Some(id)).await?;

    let mut area = area.into_active_model();
    area.name = Set(name);
    area.updated_at = Set(now());
    Ok(Json(area.update(&state.db).await?.into()))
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
