//! Phrases as a file: export, preview and import (concept, S14; data model,
//! D-Z7 to D-Z12). The file has no ids of the database, so it fits any
//! installation.

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use sea_orm::{ConnectionTrait, EntityTrait, TransactionTrait};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    catalog::{MAX_BYTES, OWN_KEY, SectionNode, load_trees},
    entity::{catalog, report_type::Period, section},
    error::ApiError,
    own_competency,
    phrase::{LEVELS, Texts, clean, load, replace},
    report_type::{self, ReportTypeInput},
    validate::{clean_name, same_name},
};

const FORMAT: &str = "florg-phrases";
const FORMAT_VERSION: u32 = 1;

/// Phrases that come with florg, one file per curriculum (D-Z12).
const INCLUDED: [&str; 1] = [include_str!("../data/phrases/blo-praxis-7-9-technik.json")];

/// Routes of this module. All of them need a session.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/phrases/export", post(export))
        .route("/phrases/import", post(import))
        .route("/phrases/included", get(list_included))
}

/// The file (D-Z7).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhraseFile {
    format: String,
    format_version: u32,
    /// The curricula the phrases belong to, to name a missing one.
    catalogs: Vec<CatalogEntry>,
    report_types: Vec<TypeEntry>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogEntry {
    key: String,
    title: String,
    version: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TypeEntry {
    name: String,
    period: Period,
    sentence_count: i32,
    min_observations: i32,
    sections: Vec<SectionEntry>,
    own_sections: Vec<OwnSectionEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionEntry {
    /// Key of the catalog.
    catalog: String,
    /// Number of the section.
    section: String,
    phrases: Texts,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnSectionEntry {
    title: String,
    phrases: Texts,
}

#[derive(Deserialize)]
struct ExportInput {
    report_type_ids: BTreeSet<i32>,
}

#[derive(Deserialize)]
struct ImportInput {
    /// The content of the file.
    json: String,
    /// Only show what would happen.
    dry_run: bool,
    /// Indexes of the conflicts in which the phrase of the file wins.
    #[serde(default)]
    replace: BTreeSet<usize>,
}

/// What an import does or would do.
#[derive(Default, Serialize)]
pub struct ImportResult {
    /// German explanations. With any error nothing is imported.
    errors: Vec<String>,
    /// Phrases for empty places.
    new_count: usize,
    /// Phrases without a section here, because of `missing_catalogs` and
    /// `missing_sections`.
    skipped_count: usize,
    /// Phrases that exist already with the same text.
    same_count: usize,
    /// Phrases that differ from the existing ones.
    conflicts: Vec<Conflict>,
    /// Names of report types that are created.
    new_report_types: Vec<String>,
    /// Titles of own sections that are created.
    new_own_sections: Vec<String>,
    /// Curricula that are not imported here. Their phrases are left out.
    missing_catalogs: Vec<MissingCatalog>,
    /// Numbers of sections that an existing curriculum does not have.
    missing_sections: Vec<String>,
    imported: bool,
}

#[derive(Serialize)]
struct Conflict {
    /// Place of the phrase in the file, counting all of them from 0.
    index: usize,
    report_type: String,
    /// E.g. "1.5.2 Arbeiten".
    section: String,
    level: usize,
    current: String,
    new: String,
}

#[derive(PartialEq, Serialize)]
struct MissingCatalog {
    title: String,
    version: String,
}

/// Phrases that come with florg.
#[derive(Serialize)]
struct IncludedPhrases {
    /// Title of the curriculum.
    title: String,
    version: String,
    phrase_count: usize,
    /// Whether the curriculum is imported.
    catalog_exists: bool,
    /// The content of the file, to be imported like any other.
    json: &'static str,
}

/// Reads a file. Errors here mean that it has no phrases at all; the content
/// is checked by [`PhraseFile::errors`].
fn parse(json: &str) -> Result<PhraseFile, ApiError> {
    const UNREADABLE: ApiError = ApiError::invalid(
        "Die Datei enthält keine Zeugnissätze im Format von florg oder ist beschädigt.",
    );
    if json.len() > MAX_BYTES {
        return Err(ApiError::invalid("Die Datei ist zu groß."));
    }
    // Some editors put a byte order mark in front.
    let json = json.trim_start_matches('\u{feff}');
    let file: PhraseFile = serde_json::from_str(json).map_err(|_| UNREADABLE)?;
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

fn count(texts: &Texts) -> usize {
    texts.iter().flatten().count()
}

impl PhraseFile {
    pub fn phrase_count(&self) -> usize {
        self.report_types
            .iter()
            .map(|entry| {
                let sections = entry.sections.iter().map(|section| &section.phrases);
                let own = entry.own_sections.iter().map(|section| &section.phrases);
                sections.chain(own).map(count).sum::<usize>()
            })
            .sum()
    }

    /// Everything that breaks a rule of the data model (D-Z10).
    fn errors(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.phrase_count() == 0 {
            errors.push("Die Datei enthält keine Zeugnissätze.".to_owned());
        }
        let mut names = HashSet::new();
        for entry in &self.report_types {
            let name = entry.name.trim();
            if !names.insert(name.to_lowercase()) {
                errors.push(format!("Zeugnisart „{name}“ kommt mehrfach vor."));
            }
            for error in entry.errors(&self.catalogs) {
                errors.push(format!("Zeugnisart „{name}“: {error}"));
            }
        }
        errors
    }
}

impl TypeEntry {
    fn settings(&self) -> ReportTypeInput {
        ReportTypeInput {
            name: self.name.clone(),
            period: self.period,
            sentence_count: self.sentence_count,
            min_observations: self.min_observations,
        }
    }

    fn errors(&self, catalogs: &[CatalogEntry]) -> Vec<String> {
        fn check_phrases(errors: &mut Vec<String>, name: &str, phrases: &Texts) {
            for (index, text) in phrases.iter().enumerate() {
                if let Err(error) = clean(index + 1, text.clone()) {
                    errors.push(format!("Abschnitt {name}, {error}"));
                }
            }
        }
        let mut errors = Vec::new();
        if let Err(error) = self.settings().validated() {
            errors.push(error.to_string());
        }
        let mut places = HashSet::new();
        for entry in &self.sections {
            let name = &entry.section;
            if !places.insert((entry.catalog.as_str(), name.as_str())) {
                errors.push(format!("Abschnitt {name} kommt mehrfach vor."));
            }
            if !catalogs.iter().any(|catalog| catalog.key == entry.catalog) {
                errors.push(format!(
                    "Der Lehrplan zu Abschnitt {name} fehlt in der Datei."
                ));
            }
            check_phrases(&mut errors, name, &entry.phrases);
        }
        let mut titles = HashSet::new();
        for entry in &self.own_sections {
            let title = entry.title.trim();
            if let Err(error) = clean_name(title) {
                errors.push(format!("Eigener Abschnitt: {error}"));
            }
            if !titles.insert(title.to_lowercase()) {
                errors.push(format!("Abschnitt „{title}“ kommt mehrfach vor."));
            }
            check_phrases(&mut errors, &format!("„{title}“"), &entry.phrases);
        }
        errors
    }
}

/// The sections that exist, to recognise those of a file.
struct Known {
    catalogs: HashSet<String>,
    /// Id and title by key of the catalog and number.
    curriculum: HashMap<(String, String), (i32, String)>,
    own: Vec<section::Model>,
}

impl Known {
    async fn load(db: &impl ConnectionTrait) -> Result<Self, ApiError> {
        let keys: HashMap<i32, String> = catalog::Entity::find()
            .all(db)
            .await?
            .into_iter()
            .map(|catalog| (catalog.id, catalog.key))
            .collect();
        let mut curriculum = HashMap::new();
        let mut own = Vec::new();
        for section in section::Entity::find().all(db).await? {
            let key = &keys[&section.catalog_id];
            if key == OWN_KEY {
                own.push(section);
            } else {
                curriculum.insert((key.clone(), section.number), (section.id, section.title));
            }
        }
        Ok(Self {
            catalogs: keys.into_values().collect(),
            curriculum,
            own,
        })
    }
}

/// Where phrases of the file go.
#[derive(Clone)]
enum Place {
    Existing(i32),
    /// An own section that is created with this title.
    NewOwn(String),
}

/// The phrases of a section after the import.
struct Change {
    /// Place of the report type in the file.
    type_index: usize,
    place: Place,
    texts: Texts,
}

/// Finds the section of a curriculum. If there is none, notes the reason.
fn find_place(
    entry: &SectionEntry,
    file: &PhraseFile,
    known: &Known,
    result: &mut ImportResult,
) -> Option<(Place, String)> {
    let number = &entry.section;
    let key = (entry.catalog.clone(), number.clone());
    if let Some((id, title)) = known.curriculum.get(&key) {
        return Some((Place::Existing(*id), format!("{number} {title}")));
    }
    if known.catalogs.contains(&entry.catalog) {
        if !result.missing_sections.contains(number) {
            result.missing_sections.push(number.clone());
        }
    } else if let Some(catalog) = file.catalogs.iter().find(|c| c.key == entry.catalog) {
        let missing = MissingCatalog {
            title: catalog.title.clone(),
            version: catalog.version.clone(),
        };
        if !result.missing_catalogs.contains(&missing) {
            result.missing_catalogs.push(missing);
        }
    }
    None
}

/// Compares a valid file with the existing phrases. `replaced` holds the
/// indexes of the conflicts in which the phrase of the file wins.
async fn plan(
    db: &impl ConnectionTrait,
    file: &PhraseFile,
    replaced: &BTreeSet<usize>,
) -> Result<(ImportResult, Vec<Change>), ApiError> {
    let known = Known::load(db).await?;
    let report_types = report_type::load_all(db).await?;
    let mut result = ImportResult::default();
    let mut changes = Vec::new();
    let mut index = 0;
    for (type_index, entry) in file.report_types.iter().enumerate() {
        let report_type = report_types
            .iter()
            .find(|row| same_name(&row.name, &entry.name));
        let mut existing = match report_type {
            Some(row) => load(db, row.id).await?,
            None => HashMap::new(),
        };

        let mut targets = Vec::new();
        for section in &entry.sections {
            let place = find_place(section, file, &known, &mut result);
            targets.push((place, &section.phrases));
        }
        for section in &entry.own_sections {
            let title = section.title.trim();
            let found = known.own.iter().find(|row| same_name(&row.title, title));
            let place = match found {
                Some(row) => (
                    Place::Existing(row.id),
                    format!("{} {}", row.number, row.title),
                ),
                None => (Place::NewOwn(title.to_owned()), title.to_owned()),
            };
            targets.push((Some(place), &section.phrases));
        }

        let mut type_changes = false;
        for (target, phrases) in targets {
            let Some((place, label)) = target else {
                index += LEVELS;
                result.skipped_count += count(phrases);
                continue;
            };
            let mut texts = match &place {
                Place::Existing(id) => existing.remove(id).unwrap_or_default(),
                Place::NewOwn(_) => Texts::default(),
            };
            let mut changed = false;
            for (level, (current, new)) in (1..).zip(texts.iter_mut().zip(phrases)) {
                let conflict_index = index;
                index += 1;
                let Some(new) = clean(level, new.clone())? else {
                    continue;
                };
                match current {
                    None => result.new_count += 1,
                    Some(text) if *text == new => {
                        result.same_count += 1;
                        continue;
                    }
                    Some(text) => {
                        result.conflicts.push(Conflict {
                            index: conflict_index,
                            report_type: entry.name.trim().to_owned(),
                            section: label.clone(),
                            level,
                            current: text.clone(),
                            new: new.clone(),
                        });
                        if !replaced.contains(&conflict_index) {
                            continue;
                        }
                    }
                }
                *current = Some(new);
                changed = true;
            }
            if !changed {
                continue;
            }
            type_changes = true;
            if let Place::NewOwn(title) = &place
                && !result
                    .new_own_sections
                    .iter()
                    .any(|other| same_name(other, title))
            {
                result.new_own_sections.push(title.clone());
            }
            changes.push(Change {
                type_index,
                place,
                texts,
            });
        }
        if type_changes && report_type.is_none() {
            result.new_report_types.push(entry.name.trim().to_owned());
        }
    }
    Ok((result, changes))
}

/// Writes the changes and creates missing report types and own sections.
async fn apply(
    db: &impl ConnectionTrait,
    file: &PhraseFile,
    changes: Vec<Change>,
) -> Result<(), ApiError> {
    let mut type_ids: HashMap<String, i32> = report_type::load_all(db)
        .await?
        .into_iter()
        .map(|row| (row.name.to_lowercase(), row.id))
        .collect();
    // Report types of one file can share a new own section.
    let mut own_ids: HashMap<String, i32> = HashMap::new();
    for change in changes {
        let entry = &file.report_types[change.type_index];
        let name = entry.name.trim().to_lowercase();
        let type_id = match type_ids.get(&name) {
            Some(id) => *id,
            None => {
                let id = report_type::insert(db, entry.settings()).await?.id;
                type_ids.insert(name, id);
                id
            }
        };
        let section_id = match change.place {
            Place::Existing(id) => id,
            Place::NewOwn(title) => match own_ids.get(&title.to_lowercase()) {
                Some(id) => *id,
                None => {
                    let id = own_competency::insert_section(db, &title).await?.id;
                    own_ids.insert(title.to_lowercase(), id);
                    id
                }
            },
        };
        replace(db, type_id, section_id, change.texts).await?;
    }
    Ok(())
}

/// The phrases that come with florg for a curriculum, if any.
pub fn included_for(catalog_key: &str) -> Result<Option<PhraseFile>, ApiError> {
    for json in INCLUDED {
        let file = parse(json)?;
        if file.catalogs.iter().any(|c| c.key == catalog_key) {
            return Ok(Some(file));
        }
    }
    Ok(None)
}

/// Imports a file that is known to be valid, such as one that comes with
/// florg. Existing phrases stay.
pub async fn import_valid(db: &impl ConnectionTrait, file: &PhraseFile) -> Result<(), ApiError> {
    let (_, changes) = plan(db, file, &BTreeSet::new()).await?;
    apply(db, file, changes).await
}

/// Imports all phrases that come with florg, for the example data.
pub async fn import_included(db: &impl ConnectionTrait) -> Result<(), ApiError> {
    for json in INCLUDED {
        import_valid(db, &parse(json)?).await?;
    }
    Ok(())
}

/// Shows what an import would do and imports the phrases unless it is a dry
/// run or has an error.
async fn import(
    State(state): State<AppState>,
    Json(input): Json<ImportInput>,
) -> Result<Json<ImportResult>, ApiError> {
    let file = parse(&input.json)?;
    let errors = file.errors();
    if !errors.is_empty() {
        return Ok(Json(ImportResult {
            errors,
            ..Default::default()
        }));
    }
    let transaction = state.db.begin().await?;
    let (mut result, changes) = plan(&transaction, &file, &input.replace).await?;
    if !input.dry_run {
        apply(&transaction, &file, changes).await?;
        transaction.commit().await?;
        result.imported = true;
    }
    Ok(Json(result))
}

/// Lists the phrases that come with florg.
async fn list_included(
    State(state): State<AppState>,
) -> Result<Json<Vec<IncludedPhrases>>, ApiError> {
    let known = Known::load(&state.db).await?;
    let mut included = Vec::new();
    for json in INCLUDED {
        let file = parse(json)?;
        for catalog in &file.catalogs {
            included.push(IncludedPhrases {
                title: catalog.title.clone(),
                version: catalog.version.clone(),
                phrase_count: file.phrase_count(),
                catalog_exists: known.catalogs.contains(&catalog.key),
                json,
            });
        }
    }
    Ok(Json(included))
}

/// Numbers and titles of sections by id, in the order of the catalog.
fn flatten(nodes: Vec<SectionNode>, list: &mut Vec<(i32, String, String)>) {
    for node in nodes {
        list.push((node.id.unwrap_or_default(), node.number, node.title));
        flatten(node.sections, list);
    }
}

/// Puts the phrases of the chosen report types into a file.
async fn export(
    State(state): State<AppState>,
    Json(input): Json<ExportInput>,
) -> Result<Json<PhraseFile>, ApiError> {
    let keys: HashMap<i32, String> = catalog::Entity::find()
        .all(&state.db)
        .await?
        .into_iter()
        .map(|catalog| (catalog.id, catalog.key))
        .collect();
    let mut catalogs = Vec::new();
    for tree in load_trees(&state.db, true).await? {
        let entry = CatalogEntry {
            key: keys[&tree.id.unwrap_or_default()].clone(),
            title: tree.title,
            version: tree.version,
        };
        let mut sections = Vec::new();
        flatten(tree.sections, &mut sections);
        catalogs.push((entry, sections));
    }

    let mut file = PhraseFile {
        format: FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        catalogs: Vec::new(),
        report_types: Vec::new(),
    };
    let mut used = HashSet::new();
    for id in input.report_type_ids {
        let row = report_type::find(&state.db, id).await?;
        let mut texts = load(&state.db, id).await?;
        let mut entry = TypeEntry {
            name: row.name,
            period: row.period,
            sentence_count: row.sentence_count,
            min_observations: row.min_observations,
            sections: Vec::new(),
            own_sections: Vec::new(),
        };
        for (catalog, sections) in &catalogs {
            for (id, number, title) in sections {
                let Some(phrases) = texts.remove(id) else {
                    continue;
                };
                if catalog.key == OWN_KEY {
                    entry.own_sections.push(OwnSectionEntry {
                        title: title.clone(),
                        phrases,
                    });
                } else {
                    used.insert(catalog.key.clone());
                    entry.sections.push(SectionEntry {
                        catalog: catalog.key.clone(),
                        section: number.clone(),
                        phrases,
                    });
                }
            }
        }
        file.report_types.push(entry);
    }
    if file.phrase_count() == 0 {
        return Err(ApiError::invalid(
            "Zu den gewählten Zeugnisarten gibt es keine Zeugnissätze.",
        ));
    }
    file.catalogs = catalogs
        .into_iter()
        .map(|(catalog, _)| catalog)
        .filter(|catalog| used.contains(&catalog.key))
        .collect();
    Ok(Json(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entity::student::FormOfAddress, placeholder};

    #[test]
    fn included_phrases_are_complete() {
        for json in INCLUDED {
            let file = parse(json).unwrap();
            assert_eq!(file.errors(), Vec::<String>::new());
            let names: Vec<_> = file.report_types.iter().map(|entry| &entry.name).collect();
            assert_eq!(names, ["Zwischenzeugnis", "Jahreszeugnis"]);
            for entry in &file.report_types {
                assert_eq!(entry.sections.len(), 13);
            }
            assert_eq!(file.phrase_count(), 130);
            for text in file
                .report_types
                .iter()
                .flat_map(|entry| &entry.sections)
                .flat_map(|section| section.phrases.iter().flatten())
            {
                assert!(text.starts_with("{Name} ") && text.ends_with('.'), "{text}");
                let template = placeholder::parse(text).unwrap();
                // "Nur Vorname" needs a third form everywhere.
                let sentence = template.render("Kim", FormOfAddress::NameOnly, &mut false);
                assert!(!sentence.contains(['[', '{']), "{sentence}");
            }
        }
    }

    #[test]
    fn every_broken_rule_is_named() {
        let phrases = serde_json::json!(["{Vorname} hilft.", null, null, null, null]);
        let section = serde_json::json!({ "catalog": "x", "section": "1", "phrases": phrases });
        let own =
            serde_json::json!({ "title": "Ordnung", "phrases": [null, null, null, null, null] });
        let entry = serde_json::json!({
            "name": "Probe", "period": "school_year", "sentence_count": 0, "min_observations": 3,
            "sections": [section, section], "own_sections": [own, own],
        });
        let file = serde_json::json!({
            "format": FORMAT, "format_version": 1, "catalogs": [], "report_types": [entry, entry],
        });
        let errors = parse(&file.to_string()).unwrap().errors().join("\n");
        for part in [
            "„Probe“ kommt mehrfach",
            "zwischen 1 und 20",
            "Abschnitt 1 kommt mehrfach",
            "Der Lehrplan zu Abschnitt 1 fehlt",
            "Abschnitt „Ordnung“ kommt mehrfach",
            "Abschnitt 1, 1 Stern",
        ] {
            assert!(errors.contains(part), "{part}: {errors}");
        }
    }

    #[test]
    fn other_files_are_rejected() {
        for json in [
            "Vorname;Nachname",
            r#"{"format":"florg-catalog","format_version":1,"catalogs":[],"report_types":[]}"#,
            r#"{"format":"florg-phrases","format_version":2,"catalogs":[],"report_types":[]}"#,
            r#"{"format":"florg-phrases","format_version":1,"catalogs":[],"report_types":[],"x":1}"#,
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }
}
