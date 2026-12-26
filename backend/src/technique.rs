//! Techniques: a small list maintained by the teacher, shared by all
//! learning groups and school years (concept, J9).

use std::collections::BTreeSet;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, PaginatorTrait,
    QueryFilter, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    db::now,
    entity::{learning_unit_technique, lesson_record_technique, technique, topic_area_technique},
    error::ApiError,
    validate::{clean_name, same_name, sort_key},
};

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/techniques", get(list).post(create))
        .route("/techniques/{id}", put(update).delete(remove))
}

#[derive(Serialize)]
struct Technique {
    id: i32,
    name: String,
}

#[derive(Deserialize)]
struct TechniqueInput {
    name: String,
}

impl From<technique::Model> for Technique {
    fn from(technique: technique::Model) -> Self {
        Self {
            id: technique.id,
            name: technique.name,
        }
    }
}

/// All techniques, sorted by name.
pub async fn load_all(db: &impl ConnectionTrait) -> Result<Vec<technique::Model>, ApiError> {
    let mut techniques = technique::Entity::find().all(db).await?;
    techniques.sort_by_key(|technique| sort_key(&technique.name));
    Ok(techniques)
}

/// Rejects a name that another technique already uses.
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
            "Eine Arbeitstechnik mit diesem Namen gibt es schon.",
        ));
    }
    Ok(())
}

async fn find(db: &impl ConnectionTrait, id: i32) -> Result<technique::Model, ApiError> {
    technique::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Techniques to assign, each only once. Rejects ids that do not exist.
pub async fn checked_techniques(
    db: &impl ConnectionTrait,
    ids: Vec<i32>,
) -> Result<BTreeSet<i32>, ApiError> {
    let ids: BTreeSet<i32> = ids.into_iter().collect();
    let found = technique::Entity::find()
        .filter(technique::Column::Id.is_in(ids.iter().copied()))
        .count(db)
        .await?;
    if found != ids.len() as u64 {
        return Err(ApiError::invalid(
            "Eine der Arbeitstechniken gibt es nicht mehr. Lade die Seite neu.",
        ));
    }
    Ok(ids)
}

/// Creates a technique after checking the rules of the data model.
pub async fn insert(db: &impl ConnectionTrait, name: &str) -> Result<technique::Model, ApiError> {
    let name = clean_name(name)?;
    ensure_unique(db, &name, None).await?;
    let now = now();
    Ok(technique::ActiveModel {
        name: Set(name),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// The technique with this name, created if missing.
pub async fn find_or_insert(
    db: &impl ConnectionTrait,
    name: &str,
) -> Result<technique::Model, ApiError> {
    let found = load_all(db)
        .await?
        .into_iter()
        .find(|technique| same_name(&technique.name, name));
    match found {
        Some(technique) => Ok(technique),
        None => insert(db, name).await,
    }
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<Technique>>, ApiError> {
    let techniques = load_all(&state.db).await?;
    Ok(Json(techniques.into_iter().map(Into::into).collect()))
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<TechniqueInput>,
) -> Result<(StatusCode, Json<Technique>), ApiError> {
    let technique = insert(&state.db, &input.name).await?;
    Ok((StatusCode::CREATED, Json(technique.into())))
}

/// Changes the name, wherever the technique is assigned.
async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<TechniqueInput>,
) -> Result<Json<Technique>, ApiError> {
    let name = clean_name(&input.name)?;
    let technique = find(&state.db, id).await?;
    ensure_unique(&state.db, &name, Some(id)).await?;
    let mut technique = technique.into_active_model();
    technique.name = Set(name);
    technique.updated_at = Set(now());
    Ok(Json(technique.update(&state.db).await?.into()))
}

/// Deletes a technique unless it is still assigned (D-J10).
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    find(&transaction, id).await?;
    let in_units = learning_unit_technique::Entity::find()
        .filter(learning_unit_technique::Column::TechniqueId.eq(id))
        .count(&transaction)
        .await?;
    if in_units > 0 {
        return Err(ApiError::conflict(
            "Die Arbeitstechnik wird noch von einer Lerneinheit genutzt.",
        ));
    }
    let in_areas = topic_area_technique::Entity::find()
        .filter(topic_area_technique::Column::TechniqueId.eq(id))
        .count(&transaction)
        .await?;
    if in_areas > 0 {
        return Err(ApiError::conflict(
            "Die Arbeitstechnik wird noch von einem Themenbereich genutzt.",
        ));
    }
    let in_records = lesson_record_technique::Entity::find()
        .filter(lesson_record_technique::Column::TechniqueId.eq(id))
        .count(&transaction)
        .await?;
    if in_records > 0 {
        return Err(ApiError::conflict(
            "Die Arbeitstechnik steht noch in einem Nachweis.",
        ));
    }
    technique::Entity::delete_by_id(id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
