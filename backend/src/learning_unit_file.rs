//! Learning units as a file: export, preview and import (concept, J7; data
//! model, D-J5 to D-J9). The file has no ids of the database, so it fits
//! any installation.

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::post,
};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{MAX_BYTES, OWN_KEY},
    entity::{catalog, competency, learning_unit::Kind, section, technique, topic_area},
    error::ApiError,
    learning_group::find_group,
    learning_unit::{
        Plan, UnitInput, chosen_units, clean_fields, competencies_of, insert, load_plan,
        techniques_of,
    },
    own_competency, technique as techniques, topic_area as areas,
    validate::{clean_name, same_name},
};

const FORMAT: &str = "florg-learning-units";
const FORMAT_VERSION: u32 = 1;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/learning-units/export", post(export))
        .route("/learning-groups/{id}/learning-units/import", post(import))
}

/// The file (D-J5).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitFile {
    format: String,
    format_version: u32,
    /// The curricula the competencies come from, to name a missing one.
    catalogs: Vec<CatalogEntry>,
    learning_units: Vec<UnitEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogEntry {
    key: String,
    title: String,
    version: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitEntry {
    name: String,
    /// Name of the topic area.
    topic_area: String,
    kind: Kind,
    lesson_quota: i32,
    description: Option<String>,
    /// Names of the techniques. Missing in files from before they existed.
    #[serde(default)]
    techniques: Vec<String>,
    competencies: Vec<CurriculumEntry>,
    own_competencies: Vec<OwnEntry>,
}

/// A competency of a curriculum by its fixed id (K3) and its text.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CurriculumEntry {
    /// Key of the catalog.
    catalog: String,
    /// Number of the section.
    section: String,
    position: i32,
    text: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnEntry {
    /// Title of the section.
    section: String,
    text: String,
}

#[derive(Deserialize)]
struct ExportInput {
    unit_ids: BTreeSet<i32>,
}

#[derive(Deserialize)]
struct ImportInput {
    /// The content of the file.
    json: String,
    /// Only show what would happen.
    dry_run: bool,
    /// Places of the chosen learning units in the file, from 0. Not needed
    /// for a dry run.
    #[serde(default)]
    chosen: BTreeSet<usize>,
}

#[derive(Serialize)]
struct ImportResult {
    units: Vec<UnitPreview>,
    /// German explanations. With any error nothing is created.
    errors: Vec<String>,
    /// The plan after the import. `None` if nothing was imported.
    plan: Option<Plan>,
}

/// What an import of one learning unit would do.
#[derive(Serialize)]
struct UnitPreview {
    name: String,
    topic_area_name: String,
    /// Whether the topic area would be created.
    new_topic_area: bool,
    kind: Kind,
    lesson_quota: i32,
    /// Competencies the learning unit would have, own ones included.
    competency_count: usize,
    /// Techniques that would be created.
    new_techniques: Vec<String>,
    /// Own competencies that would be created.
    new_own_competencies: Vec<OwnEntry>,
    /// Competencies that cannot be assigned.
    missing: Vec<MissingCompetency>,
}

#[derive(Serialize)]
struct MissingCompetency {
    catalog_title: String,
    catalog_version: String,
    /// Whether the catalog exists, but not with this competency.
    catalog_exists: bool,
    text: String,
}

/// Place of a competency in a curriculum: key of the catalog, number of the
/// section and position (K3).
type Place = (String, String, i32);

/// A competency with its catalog and section.
struct Located {
    competency: competency::Model,
    section: section::Model,
    catalog_key: String,
}

/// All competencies of the given catalogs.
async fn locate(
    db: &impl ConnectionTrait,
    catalogs: &[catalog::Model],
) -> Result<Vec<Located>, ApiError> {
    let keys: HashMap<i32, &str> = catalogs
        .iter()
        .map(|catalog| (catalog.id, catalog.key.as_str()))
        .collect();
    let in_catalogs =
        section::Entity::find().filter(section::Column::CatalogId.is_in(keys.keys().copied()));
    let section_ids = in_catalogs
        .clone()
        .select_only()
        .column(section::Column::Id)
        .into_query();
    let sections: HashMap<i32, section::Model> = in_catalogs
        .all(db)
        .await?
        .into_iter()
        .map(|section| (section.id, section))
        .collect();
    let competencies = competency::Entity::find()
        .filter(competency::Column::SectionId.in_subquery(section_ids))
        .order_by_asc(competency::Column::Id)
        .all(db)
        .await?;
    Ok(competencies
        .into_iter()
        .filter_map(|competency| {
            let section = sections.get(&competency.section_id)?.clone();
            let catalog_key = (*keys.get(&section.catalog_id)?).to_owned();
            Some(Located {
                competency,
                section,
                catalog_key,
            })
        })
        .collect())
}

/// Writes the chosen learning units in the order of their plan.
async fn export(
    State(state): State<AppState>,
    Json(input): Json<ExportInput>,
) -> Result<Json<UnitFile>, ApiError> {
    let db = &state.db;
    let units = chosen_units(db, &input.unit_ids).await?;
    let assigned = competencies_of(db, &units).await?;
    let assigned_techniques = techniques_of(db, &units).await?;
    let all_techniques = techniques::load_all(db).await?;
    let areas: HashMap<i32, String> = topic_area::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .map(|area| (area.id, area.name))
        .collect();
    let catalogs = catalog::Entity::find().all(db).await?;
    let located: HashMap<i32, Located> = locate(db, &catalogs)
        .await?
        .into_iter()
        .map(|found| (found.competency.id, found))
        .collect();

    let mut used = HashSet::new();
    let mut learning_units = Vec::new();
    for unit in units {
        let mut competencies = Vec::new();
        let mut own_competencies = Vec::new();
        for id in assigned.get(&unit.id).into_iter().flatten() {
            let Some(found) = located.get(id) else {
                continue;
            };
            let text = found.competency.text.clone();
            if found.catalog_key == OWN_KEY {
                own_competencies.push(OwnEntry {
                    section: found.section.title.clone(),
                    text,
                });
            } else {
                used.insert(found.catalog_key.as_str());
                competencies.push(CurriculumEntry {
                    catalog: found.catalog_key.clone(),
                    section: found.section.number.clone(),
                    position: found.competency.position,
                    text,
                });
            }
        }
        let technique_ids = assigned_techniques
            .get(&unit.id)
            .cloned()
            .unwrap_or_default();
        learning_units.push(UnitEntry {
            name: unit.name,
            topic_area: areas.get(&unit.topic_area_id).cloned().unwrap_or_default(),
            kind: unit.kind,
            lesson_quota: unit.lesson_quota,
            description: unit.description,
            techniques: all_techniques
                .iter()
                .filter(|technique| technique_ids.contains(&technique.id))
                .map(|technique| technique.name.clone())
                .collect(),
            competencies,
            own_competencies,
        });
    }
    let catalogs = catalogs
        .iter()
        .filter(|catalog| used.contains(catalog.key.as_str()))
        .map(|catalog| CatalogEntry {
            key: catalog.key.clone(),
            title: catalog.title.clone(),
            version: catalog.version.clone(),
        })
        .collect();
    Ok(Json(UnitFile {
        format: FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        catalogs,
        learning_units,
    }))
}

/// Reads a file. Errors here mean that it has no learning units at all; the
/// content is checked by [`UnitFile::errors`].
fn parse(json: &str) -> Result<UnitFile, ApiError> {
    const UNREADABLE: ApiError = ApiError::invalid(
        "Die Datei enthält keine Lerneinheiten im Format von florg oder ist beschädigt.",
    );
    if json.len() > MAX_BYTES {
        return Err(ApiError::invalid("Die Datei ist zu groß."));
    }
    // Some editors put a byte order mark in front.
    let json = json.trim_start_matches('\u{feff}');
    let file: UnitFile = serde_json::from_str(json).map_err(|_| UNREADABLE)?;
    if file.format != FORMAT {
        return Err(UNREADABLE);
    }
    if file.format_version != FORMAT_VERSION {
        return Err(ApiError::invalid(
            "Diese Version des Dateiformats kennt florg nicht.",
        ));
    }
    Ok(file)
}

impl UnitFile {
    /// Everything that breaks a rule of the data model.
    fn errors(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.learning_units.is_empty() {
            errors.push("Die Datei enthält keine Lerneinheiten.".to_owned());
        }
        for (index, unit) in self.learning_units.iter().enumerate() {
            for error in unit.errors(&self.catalogs) {
                errors.push(format!(
                    "Lerneinheit {} („{}“): {error}",
                    index + 1,
                    unit.name.trim()
                ));
            }
        }
        errors
    }
}

impl UnitEntry {
    fn errors(&self, catalogs: &[CatalogEntry]) -> Vec<String> {
        let mut errors = Vec::new();
        if let Err(error) = clean_fields(&self.name, self.lesson_quota, self.description.as_deref())
        {
            errors.push(error.to_string());
        }
        if let Err(error) = clean_name(&self.topic_area) {
            errors.push(format!("Themenbereich: {error}"));
        }
        for name in &self.techniques {
            if let Err(error) = clean_name(name) {
                errors.push(format!("Arbeitstechnik: {error}"));
            }
        }
        for own in &self.own_competencies {
            if let Err(error) = clean_name(&own.section) {
                errors.push(format!("Abschnitt einer eigenen Kompetenz: {error}"));
            }
            if let Err(error) = own_competency::clean_text(&own.text) {
                errors.push(format!("Eigene Kompetenz: {error}"));
            }
        }
        let unnamed = self
            .competencies
            .iter()
            .any(|entry| !catalogs.iter().any(|catalog| catalog.key == entry.catalog));
        if unnamed {
            errors.push("Der Lehrplan einer Kompetenz fehlt in der Datei.".to_owned());
        }
        errors
    }
}

/// What exists already, to recognise the content of a file.
struct Known {
    topic_areas: Vec<topic_area::Model>,
    techniques: Vec<technique::Model>,
    /// Keys of the imported catalogs.
    catalogs: HashSet<String>,
    /// Ids and texts of the competencies of these catalogs.
    curriculum: HashMap<Place, (i32, String)>,
    /// Ids of the own competencies.
    own: Vec<(OwnEntry, i32)>,
}

/// A learning unit of a file, matched with what exists.
struct Matched {
    topic_area_id: Option<i32>,
    technique_ids: Vec<i32>,
    new_techniques: Vec<String>,
    competency_ids: Vec<i32>,
    new_own: Vec<OwnEntry>,
    missing: Vec<MissingCompetency>,
}

impl Known {
    async fn load(db: &impl ConnectionTrait) -> Result<Self, ApiError> {
        let catalogs = catalog::Entity::find().all(db).await?;
        let mut curriculum = HashMap::new();
        let mut own = Vec::new();
        for found in locate(db, &catalogs).await? {
            let Located {
                competency,
                section,
                catalog_key,
            } = found;
            if catalog_key == OWN_KEY {
                let entry = OwnEntry {
                    section: section.title,
                    text: competency.text,
                };
                own.push((entry, competency.id));
            } else {
                curriculum.insert(
                    (catalog_key, section.number, competency.position),
                    (competency.id, competency.text),
                );
            }
        }
        Ok(Self {
            topic_areas: areas::load_all(db).await?,
            techniques: techniques::load_all(db).await?,
            catalogs: catalogs
                .into_iter()
                .map(|catalog| catalog.key)
                .filter(|key| key != OWN_KEY)
                .collect(),
            curriculum,
            own,
        })
    }

    fn own_id(&self, entry: &OwnEntry) -> Option<i32> {
        self.own
            .iter()
            .find(|(own, _)| {
                same_name(&own.section, &entry.section) && own.text == entry.text.trim()
            })
            .map(|(_, id)| *id)
    }

    fn match_unit(&self, unit: &UnitEntry, catalogs: &[CatalogEntry]) -> Matched {
        let mut competency_ids = BTreeSet::new();
        let mut new_own = Vec::new();
        let mut missing = Vec::new();
        for entry in &unit.competencies {
            let place = (entry.catalog.clone(), entry.section.clone(), entry.position);
            match self.curriculum.get(&place) {
                Some((id, text)) if text == entry.text.trim() => {
                    competency_ids.insert(*id);
                }
                _ => {
                    let catalog = catalogs.iter().find(|catalog| catalog.key == entry.catalog);
                    missing.push(MissingCompetency {
                        catalog_title: catalog.map_or_else(String::new, |c| c.title.clone()),
                        catalog_version: catalog.map_or_else(String::new, |c| c.version.clone()),
                        catalog_exists: self.catalogs.contains(&entry.catalog),
                        text: entry.text.clone(),
                    });
                }
            }
        }
        for entry in &unit.own_competencies {
            match self.own_id(entry) {
                Some(id) => {
                    competency_ids.insert(id);
                }
                None if !new_own.contains(entry) => new_own.push(entry.clone()),
                None => {}
            }
        }
        let mut technique_ids = Vec::new();
        let mut new_techniques: Vec<String> = Vec::new();
        for name in &unit.techniques {
            let known = self
                .techniques
                .iter()
                .find(|technique| same_name(&technique.name, name));
            if let Some(technique) = known {
                technique_ids.push(technique.id);
            } else if !new_techniques.iter().any(|other| same_name(other, name)) {
                new_techniques.push(name.trim().to_owned());
            }
        }
        Matched {
            technique_ids,
            new_techniques,
            topic_area_id: self
                .topic_areas
                .iter()
                .find(|area| same_name(&area.name, &unit.topic_area))
                .map(|area| area.id),
            competency_ids: competency_ids.into_iter().collect(),
            new_own,
            missing,
        }
    }
}

/// Adds a learning unit of a file at the end of the plan and creates its
/// topic area, techniques and own competencies where they are missing.
async fn insert_entry(
    db: &impl ConnectionTrait,
    group_id: i32,
    unit: &UnitEntry,
    matched: Matched,
) -> Result<(), ApiError> {
    let topic_area_id = match matched.topic_area_id {
        Some(id) => id,
        None => areas::find_or_insert(db, &unit.topic_area).await?.id,
    };
    let mut competency_ids = matched.competency_ids;
    for own in &matched.new_own {
        let created = own_competency::find_or_insert(db, &own.section, &own.text).await?;
        competency_ids.push(created.id);
    }
    let mut technique_ids = matched.technique_ids;
    for name in &matched.new_techniques {
        technique_ids.push(techniques::find_or_insert(db, name).await?.id);
    }
    let input = UnitInput {
        name: unit.name.clone(),
        topic_area_id,
        kind: unit.kind,
        lesson_quota: unit.lesson_quota,
        description: unit.description.clone(),
        competency_ids,
        technique_ids,
    };
    insert(db, group_id, input).await?;
    Ok(())
}

/// Shows what a file contains and adds the chosen learning units to the
/// plan unless it is a dry run or the file has an error.
async fn import(
    State(state): State<AppState>,
    Path(group_id): Path<i32>,
    Json(input): Json<ImportInput>,
) -> Result<Json<ImportResult>, ApiError> {
    let file = parse(&input.json)?;
    let transaction = state.db.begin().await?;
    find_group(&transaction, group_id).await?;
    let known = Known::load(&transaction).await?;
    let errors = file.errors();
    let matched: Vec<_> = file
        .learning_units
        .iter()
        .map(|unit| (unit, known.match_unit(unit, &file.catalogs)))
        .collect();

    if input.dry_run || !errors.is_empty() {
        let units = matched.into_iter().map(|(unit, matched)| UnitPreview {
            name: unit.name.trim().to_owned(),
            topic_area_name: unit.topic_area.trim().to_owned(),
            new_topic_area: matched.topic_area_id.is_none(),
            kind: unit.kind,
            lesson_quota: unit.lesson_quota,
            competency_count: matched.competency_ids.len() + matched.new_own.len(),
            new_techniques: matched.new_techniques,
            new_own_competencies: matched.new_own,
            missing: matched.missing,
        });
        return Ok(Json(ImportResult {
            units: units.collect(),
            errors,
            plan: None,
        }));
    }

    let count = matched.len();
    if input.chosen.is_empty() || input.chosen.iter().any(|&index| index >= count) {
        return Err(ApiError::invalid("Wähle mindestens eine Lerneinheit aus."));
    }
    for (index, (unit, matched)) in matched.into_iter().enumerate() {
        if input.chosen.contains(&index) {
            insert_entry(&transaction, group_id, unit, matched).await?;
        }
    }
    let plan = load_plan(&transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(ImportResult {
        units: Vec::new(),
        errors,
        plan: Some(plan),
    }))
}
