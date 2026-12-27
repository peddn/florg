//! Phrases for reports (concept, S1 to S7a; data model, D-Z1 to D-Z5).

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post, put},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{SectionNode, load_trees},
    db::now,
    entity::{phrase, section, student::FormOfAddress},
    error::ApiError,
    placeholder, report_type,
};

/// Levels of a section, like the stars (S2).
pub const LEVELS: usize = 5;
const MAX_LENGTH: usize = 500;

/// First names in the preview.
const PREVIEW_NAMES: [(FormOfAddress, &str); 3] = [
    (FormOfAddress::He, "Umut"),
    (FormOfAddress::She, "Yasmin"),
    (FormOfAddress::NameOnly, "Kim"),
];

/// The phrases of a section, one place per level from 1 to 5. Empty places
/// have no phrase.
pub type Texts = [Option<String>; LEVELS];

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/phrases/preview", get(preview))
        .route("/report-types/{id}/phrases", get(list))
        .route("/report-types/{id}/phrases/copy", post(copy))
        .route(
            "/report-types/{id}/sections/{section_id}/phrases",
            put(update),
        )
}

/// A catalog with the sections that can have phrases (D-Z4).
#[derive(Serialize)]
struct CatalogPhrases {
    id: Option<i32>,
    title: String,
    version: String,
    sections: Vec<SectionPhrases>,
}

#[derive(Serialize)]
struct SectionPhrases {
    id: i32,
    number: String,
    title: String,
    texts: Texts,
}

#[derive(Deserialize)]
struct PhrasesInput {
    texts: Texts,
}

#[derive(Deserialize)]
struct CopyInput {
    /// The report type whose phrases are taken over.
    from_id: i32,
}

#[derive(Serialize)]
struct CopyResult {
    copied_count: usize,
}

#[derive(Deserialize)]
struct PreviewQuery {
    text: String,
}

/// How a phrase reads for one form of address.
#[derive(Serialize)]
struct PreviewLine {
    form_of_address: FormOfAddress,
    /// As the first sentence of a report text.
    first: String,
    /// As a later sentence.
    later: String,
}

#[derive(Serialize)]
struct Preview {
    lines: Vec<PreviewLine>,
    /// A German explanation if the placeholders are faulty. The preview is
    /// asked for while typing, so this is no failed request.
    error: Option<String>,
}

/// Trims a phrase and checks its length and placeholders. An empty one
/// counts as none.
pub fn clean(level: usize, text: Option<String>) -> Result<Option<String>, ApiError> {
    let text = text.unwrap_or_default().trim().to_owned();
    if text.is_empty() {
        return Ok(None);
    }
    // The page names the levels by their stars.
    let stars = match level {
        1 => "1 Stern".to_owned(),
        _ => format!("{level} Sterne"),
    };
    if text.chars().count() > MAX_LENGTH {
        return Err(ApiError::invalid_with(format!(
            "{stars}: Der Satz ist länger als {MAX_LENGTH} Zeichen."
        )));
    }
    if let Err(error) = placeholder::parse(&text) {
        return Err(ApiError::invalid_with(format!("{stars}: {error}")));
    }
    Ok(Some(text))
}

/// Replaces the phrases of a section for one report type and returns them.
pub async fn replace(
    db: &impl ConnectionTrait,
    report_type_id: i32,
    section_id: i32,
    texts: Texts,
) -> Result<Texts, ApiError> {
    let mut cleaned = Texts::default();
    for (index, text) in texts.into_iter().enumerate() {
        cleaned[index] = clean(index + 1, text)?;
    }
    phrase::Entity::delete_many()
        .filter(phrase::Column::ReportTypeId.eq(report_type_id))
        .filter(phrase::Column::SectionId.eq(section_id))
        .exec(db)
        .await?;
    let now = now();
    for (level, text) in (1..).zip(&cleaned) {
        let Some(text) = text else { continue };
        phrase::ActiveModel {
            report_type_id: Set(report_type_id),
            section_id: Set(section_id),
            level: Set(level),
            text: Set(text.clone()),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(db)
        .await?;
    }
    Ok(cleaned)
}

/// The phrases of a report type by section. Sections without any are missing.
pub async fn load(
    db: &impl ConnectionTrait,
    report_type_id: i32,
) -> Result<HashMap<i32, Texts>, ApiError> {
    let mut texts: HashMap<i32, Texts> = HashMap::new();
    for row in phrase::Entity::find()
        .filter(phrase::Column::ReportTypeId.eq(report_type_id))
        .all(db)
        .await?
    {
        let places = texts.entry(row.section_id).or_default();
        if let Some(place) = places.get_mut(row.level as usize - 1) {
            *place = Some(row.text);
        }
    }
    Ok(texts)
}

/// Collects the sections that have competencies or phrases, in order.
fn collect(
    nodes: Vec<SectionNode>,
    texts: &mut HashMap<i32, Texts>,
    list: &mut Vec<SectionPhrases>,
) {
    for node in nodes {
        let id = node.id.unwrap_or_default();
        if !node.competencies.is_empty() || node.phrase_count > 0 {
            list.push(SectionPhrases {
                id,
                number: node.number,
                title: node.title,
                texts: texts.remove(&id).unwrap_or_default(),
            });
        }
        collect(node.sections, texts, list);
    }
}

/// Lists all sections with their phrases for one report type.
async fn list(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Vec<CatalogPhrases>>, ApiError> {
    report_type::find(&state.db, id).await?;
    let mut texts = load(&state.db, id).await?;
    let mut catalogs = Vec::new();
    for tree in load_trees(&state.db, true).await? {
        let mut sections = Vec::new();
        collect(tree.sections, &mut texts, &mut sections);
        if !sections.is_empty() {
            catalogs.push(CatalogPhrases {
                id: tree.id,
                title: tree.title,
                version: tree.version,
                sections,
            });
        }
    }
    Ok(Json(catalogs))
}

/// Saves the five phrases of a section together (D-Z2).
async fn update(
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i32, i32)>,
    Json(input): Json<PhrasesInput>,
) -> Result<Json<Texts>, ApiError> {
    let transaction = state.db.begin().await?;
    report_type::find(&transaction, id).await?;
    section::Entity::find_by_id(section_id)
        .one(&transaction)
        .await?
        .ok_or(ApiError::NOT_FOUND)?;
    let texts = replace(&transaction, id, section_id, input.texts).await?;
    transaction.commit().await?;
    Ok(Json(texts))
}

/// Takes over the phrases of another report type. Only empty places are
/// filled (S5).
async fn copy(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<CopyInput>,
) -> Result<Json<CopyResult>, ApiError> {
    if id == input.from_id {
        return Err(ApiError::invalid("Wähle eine andere Zeugnisart."));
    }
    let transaction = state.db.begin().await?;
    report_type::find(&transaction, id).await?;
    report_type::find(&transaction, input.from_id).await?;
    let mut existing = load(&transaction, id).await?;
    let mut copied_count = 0;
    for (section_id, source) in load(&transaction, input.from_id).await? {
        let mut texts = existing.remove(&section_id).unwrap_or_default();
        let before = copied_count;
        for (place, text) in texts.iter_mut().zip(source) {
            if place.is_none() && text.is_some() {
                *place = text;
                copied_count += 1;
            }
        }
        if copied_count > before {
            replace(&transaction, id, section_id, texts).await?;
        }
    }
    transaction.commit().await?;
    Ok(Json(CopyResult { copied_count }))
}

/// Shows how a phrase reads for each form of address (S7a).
async fn preview(Query(query): Query<PreviewQuery>) -> Json<Preview> {
    let preview = match placeholder::parse(query.text.trim()) {
        Err(error) => Preview {
            lines: Vec::new(),
            error: Some(error),
        },
        Ok(template) => Preview {
            lines: PREVIEW_NAMES
                .into_iter()
                .map(|(form, name)| PreviewLine {
                    form_of_address: form,
                    first: template.render(name, form, &mut false),
                    later: template.render(name, form, &mut true),
                })
                .collect(),
            error: None,
        },
    };
    Json(preview)
}
