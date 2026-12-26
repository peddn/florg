//! Competencies of the teacher that are in no curriculum (concept, K7; data
//! model, D-K7 to D-K9). They live in a catalog of their own, the only one
//! that can be changed.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use serde::Deserialize;

use crate::{
    AppState,
    catalog::{CatalogTree, MAX_TEXT_LENGTH, OWN_KEY, ensure_unused, load_tree},
    db::now,
    entity::{catalog, competency, section},
    error::ApiError,
    validate::{clean_name, same_name},
};

const TITLE: &str = "Eigene Kompetenzen";
/// Own sections are numbered "E1", "E2" and so on, unlike any curriculum.
const NUMBER_PREFIX: &str = "E";

/// Routes of this module. All of them need a session. Every change answers
/// with the whole tree.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/own-competencies", get(show))
        .route("/own-competencies/sections", post(create_section))
        .route(
            "/own-competencies/sections/{id}",
            put(update_section).delete(remove_section),
        )
        .route(
            "/own-competencies/sections/{id}/competencies",
            post(create_competency),
        )
        .route(
            "/own-competencies/competencies/{id}",
            put(update_competency).delete(remove_competency),
        )
}

#[derive(Deserialize)]
struct SectionInput {
    title: String,
}

#[derive(Deserialize)]
struct CompetencyInput {
    text: String,
}

async fn find_catalog(db: &impl ConnectionTrait) -> Result<Option<catalog::Model>, ApiError> {
    Ok(catalog::Entity::find()
        .filter(catalog::Column::Key.eq(OWN_KEY))
        .one(db)
        .await?)
}

/// The catalog of own competencies. It is created with the first section.
async fn find_or_create_catalog(db: &impl ConnectionTrait) -> Result<catalog::Model, ApiError> {
    if let Some(catalog) = find_catalog(db).await? {
        return Ok(catalog);
    }
    let now = now();
    Ok(catalog::ActiveModel {
        key: Set(OWN_KEY.to_owned()),
        title: Set(TITLE.to_owned()),
        version: Set("selbst angelegt".to_owned()),
        source: Set("selbst angelegt".to_owned()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// The sections of a catalog in order.
async fn sections_of(
    db: &impl ConnectionTrait,
    catalog_id: i32,
) -> Result<Vec<section::Model>, ApiError> {
    Ok(section::Entity::find()
        .filter(section::Column::CatalogId.eq(catalog_id))
        .order_by_asc(section::Column::Position)
        .all(db)
        .await?)
}

/// Finds an own section. Those of imported catalogs count as not found,
/// because they never change (K8).
async fn find_section(db: &impl ConnectionTrait, id: i32) -> Result<section::Model, ApiError> {
    let catalog = find_catalog(db).await?.ok_or(ApiError::NOT_FOUND)?;
    section::Entity::find_by_id(id)
        .filter(section::Column::CatalogId.eq(catalog.id))
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Finds an own competency, never one of an imported catalog.
async fn find_competency(
    db: &impl ConnectionTrait,
    id: i32,
) -> Result<competency::Model, ApiError> {
    let competency = competency::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    find_section(db, competency.section_id).await?;
    Ok(competency)
}

/// Rejects a title that another own section already has.
async fn ensure_unique(
    db: &impl ConnectionTrait,
    catalog_id: i32,
    title: &str,
    except_id: Option<i32>,
) -> Result<(), ApiError> {
    let taken = sections_of(db, catalog_id)
        .await?
        .iter()
        .any(|other| Some(other.id) != except_id && same_name(&other.title, title));
    if taken {
        return Err(ApiError::conflict(
            "Einen Abschnitt mit diesem Namen gibt es schon.",
        ));
    }
    Ok(())
}

pub fn clean_text(text: &str) -> Result<String, ApiError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::invalid("Der Text fehlt."));
    }
    if text.chars().count() > MAX_TEXT_LENGTH {
        return Err(ApiError::invalid("Der Text ist zu lang."));
    }
    Ok(text.to_owned())
}

/// Adds a section at the end.
pub async fn insert_section(
    db: &impl ConnectionTrait,
    title: &str,
) -> Result<section::Model, ApiError> {
    let title = clean_name(title)?;
    let catalog = find_or_create_catalog(db).await?;
    ensure_unique(db, catalog.id, &title, None).await?;
    let position = sections_of(db, catalog.id)
        .await?
        .last()
        .map_or(1, |section| section.position + 1);
    let now = now();
    Ok(section::ActiveModel {
        catalog_id: Set(catalog.id),
        parent_id: Set(None),
        number: Set(format!("{NUMBER_PREFIX}{position}")),
        title: Set(title),
        position: Set(position),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Adds a competency at the end of an own section.
pub async fn insert_competency(
    db: &impl ConnectionTrait,
    section_id: i32,
    text: &str,
) -> Result<competency::Model, ApiError> {
    let text = clean_text(text)?;
    find_section(db, section_id).await?;
    let last = competency::Entity::find()
        .filter(competency::Column::SectionId.eq(section_id))
        .order_by_desc(competency::Column::Position)
        .one(db)
        .await?;
    let now = now();
    Ok(competency::ActiveModel {
        section_id: Set(section_id),
        position: Set(last.map_or(1, |last| last.position + 1)),
        text: Set(text),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// The own competency with this text in the section with this title. Both
/// are created if missing.
pub async fn find_or_insert(
    db: &impl ConnectionTrait,
    section_title: &str,
    text: &str,
) -> Result<competency::Model, ApiError> {
    let text = clean_text(text)?;
    let sections = match find_catalog(db).await? {
        Some(catalog) => sections_of(db, catalog.id).await?,
        None => Vec::new(),
    };
    let section = match sections
        .into_iter()
        .find(|section| same_name(&section.title, section_title))
    {
        Some(section) => section,
        None => insert_section(db, section_title).await?,
    };
    let found = competency::Entity::find()
        .filter(competency::Column::SectionId.eq(section.id))
        .filter(competency::Column::Text.eq(&text))
        .order_by_asc(competency::Column::Position)
        .one(db)
        .await?;
    match found {
        Some(competency) => Ok(competency),
        None => insert_competency(db, section.id, &text).await,
    }
}

/// The whole tree. Empty before the first section.
async fn load(db: &impl ConnectionTrait) -> Result<CatalogTree, ApiError> {
    match find_catalog(db).await? {
        Some(catalog) => load_tree(db, catalog).await,
        None => Ok(CatalogTree::new(
            None,
            TITLE.to_owned(),
            String::new(),
            String::new(),
            Vec::new(),
        )),
    }
}

async fn show(State(state): State<AppState>) -> Result<Json<CatalogTree>, ApiError> {
    Ok(Json(load(&state.db).await?))
}

async fn create_section(
    State(state): State<AppState>,
    Json(input): Json<SectionInput>,
) -> Result<(StatusCode, Json<CatalogTree>), ApiError> {
    let transaction = state.db.begin().await?;
    insert_section(&transaction, &input.title).await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(tree)))
}

async fn update_section(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<SectionInput>,
) -> Result<Json<CatalogTree>, ApiError> {
    let title = clean_name(&input.title)?;
    let transaction = state.db.begin().await?;
    let section = find_section(&transaction, id).await?;
    ensure_unique(&transaction, section.catalog_id, &title, Some(id)).await?;
    let mut section = section.into_active_model();
    section.title = Set(title);
    section.updated_at = Set(now());
    section.update(&transaction).await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok(Json(tree))
}

/// Deletes a section with its competencies unless one of them is still
/// assigned.
async fn remove_section(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<CatalogTree>, ApiError> {
    let transaction = state.db.begin().await?;
    find_section(&transaction, id).await?;
    let own = competency::Column::SectionId.eq(id);
    ensure_unused(&transaction, own).await?;
    section::Entity::delete_by_id(id).exec(&transaction).await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok(Json(tree))
}

async fn create_competency(
    State(state): State<AppState>,
    Path(section_id): Path<i32>,
    Json(input): Json<CompetencyInput>,
) -> Result<(StatusCode, Json<CatalogTree>), ApiError> {
    let transaction = state.db.begin().await?;
    insert_competency(&transaction, section_id, &input.text).await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(tree)))
}

/// Changes the text, wherever the competency is assigned.
async fn update_competency(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<CompetencyInput>,
) -> Result<Json<CatalogTree>, ApiError> {
    let text = clean_text(&input.text)?;
    let transaction = state.db.begin().await?;
    let mut competency = find_competency(&transaction, id).await?.into_active_model();
    competency.text = Set(text);
    competency.updated_at = Set(now());
    competency.update(&transaction).await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok(Json(tree))
}

/// Deletes a competency unless it is still assigned.
async fn remove_competency(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<CatalogTree>, ApiError> {
    let transaction = state.db.begin().await?;
    find_competency(&transaction, id).await?;
    let own = competency::Column::Id.eq(id);
    ensure_unused(&transaction, own).await?;
    competency::Entity::delete_by_id(id)
        .exec(&transaction)
        .await?;
    let tree = load(&transaction).await?;
    transaction.commit().await?;
    Ok(Json(tree))
}
