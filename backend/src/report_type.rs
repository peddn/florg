//! Report types (concept, S3; data model, D-Z3 and D-Z6). Their phrases are
//! in `phrase`.

use std::collections::HashMap;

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
    db::now,
    entity::{
        phrase, report_text,
        report_type::{self, Period},
    },
    error::ApiError,
    validate::{clean_name, same_name},
};

/// The report types every instance starts with. The migration creates them;
/// here they are for the example data.
pub const PRESETS: [(&str, Period); 2] = [
    ("Zwischenzeugnis", Period::FirstTerm),
    ("Jahreszeugnis", Period::SchoolYear),
];
const PRESET_SENTENCES: i32 = 6;
const PRESET_MIN_OBSERVATIONS: i32 = 3;

const MAX_SENTENCES: i32 = 20;
const MAX_MIN_OBSERVATIONS: i32 = 50;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/report-types", get(list).post(create))
        .route("/report-types/{id}", put(update).delete(remove))
}

#[derive(Serialize)]
struct ReportType {
    id: i32,
    name: String,
    period: Period,
    sentence_count: i32,
    min_observations: i32,
    /// Phrases that would be deleted with the report type.
    phrase_count: u64,
}

#[derive(Clone, Deserialize)]
pub struct ReportTypeInput {
    pub name: String,
    pub period: Period,
    pub sentence_count: i32,
    pub min_observations: i32,
}

impl ReportType {
    fn new(row: report_type::Model, phrase_count: u64) -> Self {
        Self {
            id: row.id,
            name: row.name,
            period: row.period,
            sentence_count: row.sentence_count,
            min_observations: row.min_observations,
            phrase_count,
        }
    }
}

impl ReportTypeInput {
    pub fn validated(self) -> Result<Self, ApiError> {
        let name = clean_name(&self.name)?;
        if !(1..=MAX_SENTENCES).contains(&self.sentence_count) {
            return Err(ApiError::invalid(
                "Die Zahl der Sätze liegt zwischen 1 und 20.",
            ));
        }
        if !(1..=MAX_MIN_OBSERVATIONS).contains(&self.min_observations) {
            return Err(ApiError::invalid(
                "Die Mindestzahl an Bewertungen liegt zwischen 1 und 50.",
            ));
        }
        Ok(Self { name, ..self })
    }
}

/// All report types in the order they were created.
pub async fn load_all(db: &impl ConnectionTrait) -> Result<Vec<report_type::Model>, ApiError> {
    Ok(report_type::Entity::find()
        .order_by_asc(report_type::Column::Id)
        .all(db)
        .await?)
}

pub async fn find(db: &impl ConnectionTrait, id: i32) -> Result<report_type::Model, ApiError> {
    report_type::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

async fn count_phrases(db: &impl ConnectionTrait, id: i32) -> Result<u64, ApiError> {
    Ok(phrase::Entity::find()
        .filter(phrase::Column::ReportTypeId.eq(id))
        .count(db)
        .await?)
}

/// Rejects a name that another report type already uses.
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
            "Eine Zeugnisart mit diesem Namen gibt es schon.",
        ));
    }
    Ok(())
}

pub async fn insert(
    db: &impl ConnectionTrait,
    input: ReportTypeInput,
) -> Result<report_type::Model, ApiError> {
    let input = input.validated()?;
    ensure_unique(db, &input.name, None).await?;
    let now = now();
    Ok(report_type::ActiveModel {
        name: Set(input.name),
        period: Set(input.period),
        sentence_count: Set(input.sentence_count),
        min_observations: Set(input.min_observations),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Creates the presets that are missing and returns the ids of all by name.
pub async fn ensure_presets(
    db: &impl ConnectionTrait,
) -> Result<HashMap<&'static str, i32>, ApiError> {
    let existing = load_all(db).await?;
    let mut ids = HashMap::new();
    for (name, period) in PRESETS {
        let found = existing.iter().find(|row| same_name(&row.name, name));
        let id = match found {
            Some(row) => row.id,
            None => {
                let input = ReportTypeInput {
                    name: name.to_owned(),
                    period,
                    sentence_count: PRESET_SENTENCES,
                    min_observations: PRESET_MIN_OBSERVATIONS,
                };
                insert(db, input).await?.id
            }
        };
        ids.insert(name, id);
    }
    Ok(ids)
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<ReportType>>, ApiError> {
    let mut list = Vec::new();
    for row in load_all(&state.db).await? {
        let phrase_count = count_phrases(&state.db, row.id).await?;
        list.push(ReportType::new(row, phrase_count));
    }
    Ok(Json(list))
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<ReportTypeInput>,
) -> Result<(StatusCode, Json<ReportType>), ApiError> {
    let row = insert(&state.db, input).await?;
    Ok((StatusCode::CREATED, Json(ReportType::new(row, 0))))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<ReportTypeInput>,
) -> Result<Json<ReportType>, ApiError> {
    let input = input.validated()?;
    let transaction = state.db.begin().await?;
    let mut row = find(&transaction, id).await?.into_active_model();
    ensure_unique(&transaction, &input.name, Some(id)).await?;
    row.name = Set(input.name);
    row.period = Set(input.period);
    row.sentence_count = Set(input.sentence_count);
    row.min_observations = Set(input.min_observations);
    row.updated_at = Set(now());
    let row = row.update(&transaction).await?;
    let phrase_count = count_phrases(&transaction, id).await?;
    transaction.commit().await?;
    Ok(Json(ReportType::new(row, phrase_count)))
}

/// Deletes a report type with its phrases unless a student has a report
/// text of this type (S3).
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    find(&transaction, id).await?;
    let texts = report_text::Entity::find()
        .filter(report_text::Column::ReportTypeId.eq(id))
        .count(&transaction)
        .await?;
    if texts > 0 {
        return Err(ApiError::conflict(
            "Zu dieser Zeugnisart gibt es gespeicherte Zeugnistexte. Sie lässt sich deshalb nicht löschen.",
        ));
    }
    report_type::Entity::delete_by_id(id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
