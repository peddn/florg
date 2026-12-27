//! Catalogs of competencies: import from a file, view and deletion
//! (concept, K1 to K8; data model, D-K1 to D-K6).

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, QueryTrait, Set, TransactionTrait, sea_query::IntoCondition,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    db::now,
    entity::{
        catalog, competency, learning_unit_competency, observation, phrase, section,
        topic_area_competency,
    },
    error::ApiError,
    phrase_file::{self, PhraseFile},
};

/// The catalog that comes with florg (concept, 3.3). It is imported like
/// any other file.
pub const STARTER_CATALOG: &str = include_str!("../data/catalogs/blo-praxis-7-9-technik.json");

/// Curricula that come with florg and are offered for import (K8).
const INCLUDED_CATALOGS: [&str; 3] = [
    STARTER_CATALOG,
    include_str!("../data/catalogs/blo-praxis-7-9-lernbereiche-2-4.json"),
    include_str!("../data/catalogs/blo-praxis-7-9-ernaehrung-soziales.json"),
];

/// Key of the catalog that holds the own competencies (D-K7).
pub const OWN_KEY: &str = "own";

const FORMAT: &str = "florg-catalog";
const FORMAT_VERSION: u32 = 1;

/// Largest accepted file (D-K4).
pub const MAX_BYTES: usize = 1_000_000;
const MAX_NUMBER_LENGTH: usize = 20;
const MAX_TITLE_LENGTH: usize = 300;
pub const MAX_TEXT_LENGTH: usize = 2000;

/// Rows per statement. Databases limit the number of values in one.
const CHUNK: usize = 500;

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/catalogs", get(list))
        .route("/catalogs/trees", get(list_trees))
        .route("/catalogs/included", get(list_included))
        .route("/catalogs/import", post(import))
        .route("/catalogs/{id}", get(show).delete(remove))
}

/// A catalog as it stands in the file (D-K1).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogFile {
    format: String,
    format_version: u32,
    key: String,
    title: String,
    version: String,
    source: String,
    sections: Vec<SectionInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionInput {
    number: String,
    title: String,
    #[serde(default)]
    sections: Vec<SectionInput>,
    #[serde(default)]
    competencies: Vec<String>,
}

#[derive(Serialize)]
struct CatalogSummary {
    id: i32,
    title: String,
    version: String,
    source: String,
    /// Sections that contain competencies.
    section_count: usize,
    competency_count: usize,
    /// Phrases that would be deleted with the catalog.
    phrase_count: usize,
}

/// A curriculum that comes with florg.
#[derive(Serialize)]
struct IncludedCatalog {
    title: String,
    version: String,
    /// Whether the catalog exists already.
    imported: bool,
    /// The content of the file, to be imported like any other.
    json: &'static str,
}

/// A catalog with its whole tree.
#[derive(Serialize)]
pub struct CatalogTree {
    /// `None` in the preview of an import.
    pub id: Option<i32>,
    pub title: String,
    pub version: String,
    source: String,
    section_count: usize,
    competency_count: usize,
    pub sections: Vec<SectionNode>,
}

#[derive(Serialize)]
pub struct SectionNode {
    /// `None` in the preview of an import.
    pub id: Option<i32>,
    pub number: String,
    pub title: String,
    /// Phrases of this section alone, over all report types.
    pub phrase_count: usize,
    pub sections: Vec<SectionNode>,
    pub competencies: Vec<CompetencyNode>,
}

#[derive(Serialize)]
pub struct CompetencyNode {
    /// `None` in the preview of an import.
    pub id: Option<i32>,
    pub text: String,
}

#[derive(Deserialize)]
struct ImportInput {
    /// The content of the file.
    json: String,
    /// Only show what would happen (D-K2).
    dry_run: bool,
    /// Also import the phrases that come with florg for this catalog (S14).
    #[serde(default)]
    with_phrases: bool,
}

#[derive(Serialize)]
struct ImportResult {
    catalog: CatalogTree,
    /// German explanations. With any error nothing is created.
    errors: Vec<String>,
    /// Phrases that come with florg for this catalog.
    included_phrase_count: usize,
    /// Whether the catalog was created.
    imported: bool,
}

impl CatalogTree {
    pub fn new(
        id: Option<i32>,
        title: String,
        version: String,
        source: String,
        sections: Vec<SectionNode>,
    ) -> Self {
        let (section_count, competency_count) = count(&sections);
        Self {
            id,
            title,
            version,
            source,
            section_count,
            competency_count,
            sections,
        }
    }
}

/// Number of sections with competencies, and of competencies.
fn count(sections: &[SectionNode]) -> (usize, usize) {
    sections.iter().fold((0, 0), |(with, total), section| {
        let below = count(&section.sections);
        let own = section.competencies.len();
        (with + below.0 + usize::from(own > 0), total + below.1 + own)
    })
}

/// Number of phrases of the sections and all below.
fn count_phrases(sections: &[SectionNode]) -> usize {
    sections
        .iter()
        .map(|section| section.phrase_count + count_phrases(&section.sections))
        .sum()
}

impl From<SectionInput> for SectionNode {
    fn from(section: SectionInput) -> Self {
        Self {
            id: None,
            number: section.number,
            title: section.title,
            phrase_count: 0,
            sections: section.sections.into_iter().map(Into::into).collect(),
            competencies: section
                .competencies
                .into_iter()
                .map(|text| CompetencyNode { id: None, text })
                .collect(),
        }
    }
}

impl From<CatalogFile> for CatalogTree {
    fn from(file: CatalogFile) -> Self {
        let sections = file.sections.into_iter().map(Into::into).collect();
        Self::new(None, file.title, file.version, file.source, sections)
    }
}

/// Reads a file. Errors here mean that it is no catalog at all; the content
/// is checked by [`CatalogFile::errors`].
fn parse(json: &str) -> Result<CatalogFile, ApiError> {
    if json.len() > MAX_BYTES {
        return Err(ApiError::invalid("Die Datei ist zu groß."));
    }
    // Some editors put a byte order mark in front.
    let json = json.trim_start_matches('\u{feff}');
    let mut file: CatalogFile = serde_json::from_str(json).map_err(|_| {
        ApiError::invalid("Die Datei ist kein Katalog im Format von florg oder ist beschädigt.")
    })?;
    if file.format != FORMAT {
        return Err(ApiError::invalid(
            "Die Datei ist kein Katalog im Format von florg oder ist beschädigt.",
        ));
    }
    if file.format_version != FORMAT_VERSION {
        return Err(ApiError::invalid(
            "Diese Version des Dateiformats kennt florg nicht.",
        ));
    }
    file.trim();
    Ok(file)
}

fn trim(text: &mut String) {
    *text = text.trim().to_owned();
}

/// Adds an error if a text is empty or too long.
fn check_text(errors: &mut Vec<String>, what: &str, text: &str, max: usize) {
    if text.is_empty() {
        errors.push(format!("{what} fehlt."));
    } else if text.chars().count() > max {
        errors.push(format!("{what} ist länger als {max} Zeichen."));
    }
}

impl CatalogFile {
    fn trim(&mut self) {
        for text in [
            &mut self.key,
            &mut self.title,
            &mut self.version,
            &mut self.source,
        ] {
            trim(text);
        }
        self.sections.iter_mut().for_each(SectionInput::trim);
    }

    /// Everything that breaks a rule of the data model (D-K3), except for
    /// what depends on the database.
    fn errors(&self) -> Vec<String> {
        let mut errors = Vec::new();
        check_text(&mut errors, "Die Kennung (key)", &self.key, 100);
        if self.key == OWN_KEY {
            errors.push(format!(
                "Die Kennung „{OWN_KEY}“ ist für eigene Kompetenzen reserviert."
            ));
        }
        check_text(&mut errors, "Der Titel", &self.title, MAX_TITLE_LENGTH);
        check_text(&mut errors, "Die Fassung", &self.version, MAX_TITLE_LENGTH);
        check_text(&mut errors, "Die Quelle", &self.source, MAX_TEXT_LENGTH);
        if self.sections.is_empty() {
            errors.push("Der Katalog hat keine Abschnitte.".to_owned());
        }
        let mut numbers = HashSet::new();
        for section in &self.sections {
            section.check(&mut errors, &mut numbers);
        }
        errors
    }
}

impl SectionInput {
    fn trim(&mut self) {
        trim(&mut self.number);
        trim(&mut self.title);
        self.competencies.iter_mut().for_each(trim);
        self.sections.iter_mut().for_each(Self::trim);
    }

    fn check<'a>(&'a self, errors: &mut Vec<String>, numbers: &mut HashSet<&'a str>) {
        let name = if self.number.is_empty() {
            format!("Abschnitt „{}“", self.title)
        } else {
            format!("Abschnitt {}", self.number)
        };
        check_text(
            errors,
            &format!("{name}: Die Nummer"),
            &self.number,
            MAX_NUMBER_LENGTH,
        );
        check_text(
            errors,
            &format!("{name}: Der Titel"),
            &self.title,
            MAX_TITLE_LENGTH,
        );
        if !self.number.is_empty() && !numbers.insert(&self.number) {
            errors.push(format!("{name}: Die Nummer kommt mehrfach vor."));
        }
        if self.sections.is_empty() && self.competencies.is_empty() {
            errors.push(format!(
                "{name}: Er hat weder Unterabschnitte noch Kompetenzen."
            ));
        }
        for (index, text) in self.competencies.iter().enumerate() {
            check_text(
                errors,
                &format!("{name}: Der Text der Kompetenz {}", index + 1),
                text,
                MAX_TEXT_LENGTH,
            );
        }
        for section in &self.sections {
            section.check(errors, numbers);
        }
    }
}

/// All errors of a file, including a catalog that already exists.
async fn check(db: &impl ConnectionTrait, file: &CatalogFile) -> Result<Vec<String>, ApiError> {
    let mut errors = file.errors();
    let exists = catalog::Entity::find()
        .filter(catalog::Column::Key.eq(&file.key))
        .one(db)
        .await?;
    if let Some(existing) = exists {
        errors.push(format!(
            "Diesen Katalog gibt es schon: „{}“, {}.",
            existing.title, existing.version
        ));
    }
    Ok(errors)
}

/// Creates a checked catalog and returns its id.
async fn insert(db: &impl ConnectionTrait, file: &CatalogFile) -> Result<i32, ApiError> {
    let now = now();
    let catalog = catalog::ActiveModel {
        key: Set(file.key.clone()),
        title: Set(file.title.clone()),
        version: Set(file.version.clone()),
        source: Set(file.source.clone()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let mut competencies = Vec::new();
    // Sections still to be created, with the id of their parent.
    let mut open: Vec<(Option<i32>, &[SectionInput])> = vec![(None, &file.sections)];
    while let Some((parent_id, sections)) = open.pop() {
        for (position, input) in (1..).zip(sections) {
            let section = section::ActiveModel {
                catalog_id: Set(catalog.id),
                parent_id: Set(parent_id),
                number: Set(input.number.clone()),
                title: Set(input.title.clone()),
                position: Set(position),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(db)
            .await?;
            competencies.extend((1..).zip(&input.competencies).map(|(position, text)| {
                competency::ActiveModel {
                    section_id: Set(section.id),
                    position: Set(position),
                    text: Set(text.clone()),
                    created_at: Set(now),
                    updated_at: Set(now),
                    ..Default::default()
                }
            }));
            open.push((Some(section.id), &input.sections));
        }
    }
    for rows in competencies.chunks(CHUNK) {
        competency::Entity::insert_many(rows.to_vec())
            .exec(db)
            .await?;
    }
    Ok(catalog.id)
}

/// Imports a catalog that is known to be valid, such as the starter
/// catalog.
pub async fn import_valid(db: &impl ConnectionTrait, json: &str) -> Result<i32, ApiError> {
    let file = parse(json)?;
    if !check(db, &file).await?.is_empty() {
        return Err(ApiError::invalid("Der Katalog ist fehlerhaft."));
    }
    insert(db, &file).await
}

/// Finds an imported catalog. The own competencies have endpoints of their
/// own.
async fn find(db: &impl ConnectionTrait, id: i32) -> Result<catalog::Model, ApiError> {
    catalog::Entity::find_by_id(id)
        .filter(catalog::Column::Key.ne(OWN_KEY))
        .one(db)
        .await?
        .ok_or(ApiError::NOT_FOUND)
}

/// Builds the nodes below `parent_id` and takes their rows out of the maps.
fn build(
    parent_id: Option<i32>,
    sections: &mut HashMap<Option<i32>, Vec<section::Model>>,
    competencies: &mut HashMap<i32, Vec<CompetencyNode>>,
    phrases: &HashMap<i32, usize>,
) -> Vec<SectionNode> {
    sections
        .remove(&parent_id)
        .unwrap_or_default()
        .into_iter()
        .map(|section| SectionNode {
            sections: build(Some(section.id), sections, competencies, phrases),
            competencies: competencies.remove(&section.id).unwrap_or_default(),
            phrase_count: phrases.get(&section.id).copied().unwrap_or_default(),
            id: Some(section.id),
            number: section.number,
            title: section.title,
        })
        .collect()
}

pub async fn load_tree(
    db: &impl ConnectionTrait,
    catalog: catalog::Model,
) -> Result<CatalogTree, ApiError> {
    let rows = section::Entity::find()
        .filter(section::Column::CatalogId.eq(catalog.id))
        .order_by_asc(section::Column::Position)
        .all(db)
        .await?;
    let mut competencies: HashMap<i32, Vec<CompetencyNode>> = HashMap::new();
    for row in competency::Entity::find()
        .filter(competency::Column::SectionId.is_in(rows.iter().map(|row| row.id)))
        .order_by_asc(competency::Column::Position)
        .all(db)
        .await?
    {
        competencies
            .entry(row.section_id)
            .or_default()
            .push(CompetencyNode {
                id: Some(row.id),
                text: row.text,
            });
    }
    let mut phrases: HashMap<i32, usize> = HashMap::new();
    let phrase_sections: Vec<i32> = phrase::Entity::find()
        .select_only()
        .column(phrase::Column::SectionId)
        .filter(phrase::Column::SectionId.is_in(rows.iter().map(|row| row.id)))
        .into_tuple()
        .all(db)
        .await?;
    for section_id in phrase_sections {
        *phrases.entry(section_id).or_default() += 1;
    }
    let mut sections: HashMap<Option<i32>, Vec<section::Model>> = HashMap::new();
    for row in rows {
        sections.entry(row.parent_id).or_default().push(row);
    }
    let tree = build(None, &mut sections, &mut competencies, &phrases);
    Ok(CatalogTree::new(
        Some(catalog.id),
        catalog.title,
        catalog.version,
        catalog.source,
        tree,
    ))
}

/// All catalogs with their trees, by title, then version. The own
/// competencies come last.
pub async fn load_trees(
    db: &impl ConnectionTrait,
    with_own: bool,
) -> Result<Vec<CatalogTree>, ApiError> {
    let mut catalogs = catalog::Entity::find().all(db).await?;
    catalogs.retain(|catalog| with_own || catalog.key != OWN_KEY);
    catalogs.sort_by_key(|catalog| {
        (
            catalog.key == OWN_KEY,
            catalog.title.to_lowercase(),
            catalog.version.to_lowercase(),
        )
    });
    let mut trees = Vec::new();
    for catalog in catalogs {
        trees.push(load_tree(db, catalog).await?);
    }
    Ok(trees)
}

/// A competency with the section it belongs to.
#[derive(Clone, Serialize)]
pub struct ListedCompetency {
    pub id: i32,
    #[serde(skip)]
    pub section_id: i32,
    /// Number of its section, e.g. "1.5.2".
    pub number: String,
    pub section_title: String,
    pub text: String,
}

/// All competencies of all catalogs, in their order.
pub async fn listed_competencies(
    db: &impl ConnectionTrait,
) -> Result<Vec<ListedCompetency>, ApiError> {
    fn collect(sections: Vec<SectionNode>, list: &mut Vec<ListedCompetency>) {
        for section in sections {
            for competency in section.competencies {
                list.push(ListedCompetency {
                    id: competency.id.unwrap_or_default(),
                    section_id: section.id.unwrap_or_default(),
                    number: section.number.clone(),
                    section_title: section.title.clone(),
                    text: competency.text,
                });
            }
            collect(section.sections, list);
        }
    }
    let mut list = Vec::new();
    for tree in load_trees(db, true).await? {
        collect(tree.sections, &mut list);
    }
    Ok(list)
}

/// Lists the imported catalogs.
async fn list(State(state): State<AppState>) -> Result<Json<Vec<CatalogSummary>>, ApiError> {
    let trees = load_trees(&state.db, false).await?;
    let summaries = trees.into_iter().map(|tree| CatalogSummary {
        id: tree.id.unwrap_or_default(),
        title: tree.title,
        version: tree.version,
        source: tree.source,
        section_count: tree.section_count,
        competency_count: tree.competency_count,
        phrase_count: count_phrases(&tree.sections),
    });
    Ok(Json(summaries.collect()))
}

/// Lists the curricula that come with florg.
async fn list_included(
    State(state): State<AppState>,
) -> Result<Json<Vec<IncludedCatalog>>, ApiError> {
    let keys: HashSet<String> = catalog::Entity::find()
        .all(&state.db)
        .await?
        .into_iter()
        .map(|catalog| catalog.key)
        .collect();
    let mut included = Vec::new();
    for json in INCLUDED_CATALOGS {
        let file = parse(json)?;
        included.push(IncludedCatalog {
            imported: keys.contains(&file.key),
            title: file.title,
            version: file.version,
            json,
        });
    }
    Ok(Json(included))
}

/// Lists everything there is to choose from when competencies are assigned
/// (J4, K10).
async fn list_trees(State(state): State<AppState>) -> Result<Json<Vec<CatalogTree>>, ApiError> {
    Ok(Json(load_trees(&state.db, true).await?))
}

/// Competencies to assign, sorted and each only once. Rejects ids that do
/// not exist.
pub async fn checked_competencies(
    db: &impl ConnectionTrait,
    ids: Vec<i32>,
) -> Result<BTreeSet<i32>, ApiError> {
    let ids: BTreeSet<i32> = ids.into_iter().collect();
    let found = competency::Entity::find()
        .filter(competency::Column::Id.is_in(ids.iter().copied()))
        .count(db)
        .await?;
    if found != ids.len() as u64 {
        return Err(ApiError::invalid(
            "Eine der Kompetenzen gibt es nicht mehr. Lade die Seite neu.",
        ));
    }
    Ok(ids)
}

/// Rejects a deletion while one of the competencies in question is still
/// assigned or rated (D-K6, D-K9).
pub async fn ensure_unused(
    db: &impl ConnectionTrait,
    competencies: impl IntoCondition,
) -> Result<(), ApiError> {
    let competencies = competency::Entity::find()
        .select_only()
        .column(competency::Column::Id)
        .filter(competencies)
        .into_query();
    let in_units = learning_unit_competency::Entity::find()
        .filter(learning_unit_competency::Column::CompetencyId.in_subquery(competencies.clone()))
        .count(db)
        .await?;
    if in_units > 0 {
        return Err(ApiError::conflict(
            "Löschen ist nicht möglich: Mindestens eine Lerneinheit nutzt das noch.",
        ));
    }
    let in_areas = topic_area_competency::Entity::find()
        .filter(topic_area_competency::Column::CompetencyId.in_subquery(competencies.clone()))
        .count(db)
        .await?;
    if in_areas > 0 {
        return Err(ApiError::conflict(
            "Löschen ist nicht möglich: Mindestens ein Themenbereich nutzt das noch.",
        ));
    }
    let rated = observation::Entity::find()
        .filter(observation::Column::CompetencyId.in_subquery(competencies))
        .count(db)
        .await?;
    if rated > 0 {
        return Err(ApiError::conflict(
            "Löschen ist nicht möglich: Mindestens eine Bewertung nutzt das noch.",
        ));
    }
    Ok(())
}

async fn show(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<CatalogTree>, ApiError> {
    let catalog = find(&state.db, id).await?;
    Ok(Json(load_tree(&state.db, catalog).await?))
}

/// Shows what a file contains and creates the catalog unless it is a dry
/// run or has an error.
async fn import(
    State(state): State<AppState>,
    Json(input): Json<ImportInput>,
) -> Result<Json<ImportResult>, ApiError> {
    let file = parse(&input.json)?;
    let transaction = state.db.begin().await?;
    let errors = check(&transaction, &file).await?;
    let phrases = phrase_file::included_for(&file.key)?;
    let included_phrase_count = phrases.as_ref().map_or(0, PhraseFile::phrase_count);
    if input.dry_run || !errors.is_empty() {
        return Ok(Json(ImportResult {
            catalog: file.into(),
            errors,
            included_phrase_count,
            imported: false,
        }));
    }
    let id = insert(&transaction, &file).await?;
    if input.with_phrases
        && let Some(phrases) = phrases
    {
        phrase_file::import_valid(&transaction, &phrases).await?;
    }
    let catalog = find(&transaction, id).await?;
    let catalog = load_tree(&transaction, catalog).await?;
    transaction.commit().await?;
    Ok(Json(ImportResult {
        catalog,
        errors,
        included_phrase_count,
        imported: true,
    }))
}

/// Deletes a catalog with its sections and competencies unless one of them
/// is still assigned.
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let transaction = state.db.begin().await?;
    find(&transaction, id).await?;
    let sections = section::Entity::find()
        .select_only()
        .column(section::Column::Id)
        .filter(section::Column::CatalogId.eq(id))
        .into_query();
    let below = competency::Column::SectionId.in_subquery(sections);
    ensure_unused(&transaction, below).await?;
    catalog::Entity::delete_by_id(id).exec(&transaction).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn valid() -> Value {
        json!({
            "format": "florg-catalog", "format_version": 1,
            "key": "test", "title": "Test", "version": "1", "source": "Quelle",
            "sections": [{ "number": "1", "title": "Eins", "competencies": ["sägen."] }]
        })
    }

    fn errors(file: Value) -> Vec<String> {
        parse(&file.to_string()).unwrap().errors()
    }

    /// Number and size of every section that has competencies itself.
    fn sizes(sections: &[SectionNode], found: &mut Vec<(String, usize)>) {
        for section in sections {
            if !section.competencies.is_empty() {
                found.push((section.number.clone(), section.competencies.len()));
            }
            sizes(&section.sections, found);
        }
    }

    #[test]
    fn starter_catalog_matches_the_concept() {
        let file = parse(STARTER_CATALOG).unwrap();
        assert_eq!(file.errors(), Vec::<String>::new());
        let tree = CatalogTree::from(file);

        let mut found = Vec::new();
        sizes(&tree.sections, &mut found);
        // The table in the concept, 3.3.
        let expected = [
            ("1.2.1", 6),
            ("1.2.2", 5),
            ("1.2.3", 4),
            ("1.3.1", 4),
            ("1.3.2", 6),
            ("1.3.3", 6),
            ("1.5.1", 5),
            ("1.5.2", 3),
            ("1.5.3", 4),
            ("5.1", 9),
            ("5.2", 3),
            ("5.3", 2),
            ("5.4", 3),
        ]
        .map(|(number, size)| (number.to_owned(), size));
        assert_eq!(found, expected);
        assert_eq!((tree.section_count, tree.competency_count), (13, 60));
    }

    #[test]
    fn included_catalogs_are_valid_and_do_not_overlap() {
        let mut keys = Vec::new();
        let mut numbers = Vec::new();
        let mut counts = Vec::new();
        for json in INCLUDED_CATALOGS {
            let file = parse(json).unwrap();
            assert_eq!(file.errors(), Vec::<String>::new());
            keys.push(file.key.clone());
            let tree = CatalogTree::from(file);
            counts.push((tree.section_count, tree.competency_count));
            let mut found = Vec::new();
            sizes(&tree.sections, &mut found);
            numbers.extend(found.into_iter().map(|(number, _)| number));
        }
        // The tables in the concept, 3.3 and 3.4.
        assert_eq!(counts, [(13, 60), (30, 143), (3, 16)]);
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), INCLUDED_CATALOGS.len());
        // All of them are parts of the same curriculum.
        let total = numbers.len();
        numbers.sort();
        numbers.dedup();
        assert_eq!(numbers.len(), total);
        // Developmental competencies are left out (K6).
        for number in ["1.1", "2.1", "3.1", "4.1"] {
            assert!(
                !numbers
                    .iter()
                    .any(|found| { found == number || found.starts_with(&format!("{number}.")) })
            );
        }
    }

    #[test]
    fn files_of_another_kind_are_rejected() {
        for (field, value) in [
            ("format", json!("other")),
            ("format_version", json!(2)),
            ("title", Value::Null),
            ("extra", json!("unknown field")),
        ] {
            let mut file = valid();
            file[field] = value;
            assert!(parse(&file.to_string()).is_err(), "{field}");
        }
        assert!(parse("Vorname;Nachname").is_err());
        assert!(parse(&" ".repeat(MAX_BYTES + 1)).is_err());
        assert!(parse(&format!("\u{feff}{}", valid())).is_ok());
    }

    #[test]
    fn every_broken_rule_is_named() {
        assert_eq!(errors(valid()), Vec::<String>::new());

        let mut file = valid();
        file["source"] = json!("  ");
        file["sections"] = json!([
            { "number": "1", "title": "Eins", "competencies": ["sägen.", " "] },
            { "number": "2", "title": "Zwei", "sections": [
                { "number": "1", "title": "Doppelt", "competencies": ["bohren."] },
                { "number": "2.1", "title": "" }
            ] }
        ]);
        assert_eq!(
            errors(file),
            [
                "Die Quelle fehlt.",
                "Abschnitt 1: Der Text der Kompetenz 2 fehlt.",
                "Abschnitt 1: Die Nummer kommt mehrfach vor.",
                "Abschnitt 2.1: Der Titel fehlt.",
                "Abschnitt 2.1: Er hat weder Unterabschnitte noch Kompetenzen.",
            ]
        );

        let mut file = valid();
        file["sections"] = json!([]);
        assert_eq!(errors(file), ["Der Katalog hat keine Abschnitte."]);
    }
}
