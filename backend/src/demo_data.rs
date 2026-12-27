//! Example data for development and tests (concept, E1 to E4).
//!
//! The data is the same on every run: names come from fixed lists, without
//! any randomness. Everything is created through the same functions the
//! endpoints use, so example data cannot break a rule of the data model.
//!
//! Every pull request that introduces new kinds of data extends `fill` and
//! `clear` here.

use anyhow::{Context, Result, bail};
use std::collections::HashMap;

use chrono::{Duration, NaiveDate};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    TransactionTrait,
};

use crate::{
    calendar::{self, SchoolYearTemplate},
    catalog::{STARTER_CATALOG, import_valid},
    distribution::plans_of,
    entity::{
        absence, catalog, competency, enrollment, group_membership, learning_group,
        learning_unit::{self, Kind},
        lesson_block, lesson_record, note, observation, phrase, report_text, report_type,
        school_class, school_free_period, school_year, section, student,
        student::FormOfAddress,
        subject, technique, timetable, timetable_entry, topic_area,
    },
    learning_group::{add_period, insert as insert_group, insert_members, members_on, set_period},
    learning_unit::{UnitInput, competencies_of, insert as insert_unit},
    lesson_block::{cancel_block, insert_manual, reconcile, split_block},
    lesson_record::{RecordInput, absences_of, save as save_record},
    note::{add as add_note, add_to_block},
    observation::{Stars, save as save_rating},
    own_competency::{insert_competency, insert_section},
    phrase::replace as replace_phrases,
    phrase_file,
    report_text::save_suggestion,
    report_type::ensure_presets,
    school_class::insert as insert_class,
    school_year::insert_with_free_periods,
    student::insert_student,
    subject::insert as insert_subject,
    technique::insert as insert_technique,
    timetable::{EntryInput, TimetableInput, insert as insert_timetable, replace_entries},
    topic_area::insert as insert_topic_area,
};

const SUBJECTS: [(&str, &str); 4] = [
    ("Technik", "Te"),
    ("Werken und Gestalten", "WG"),
    ("Ernährung und Soziales", "ES"),
    ("Berufs- und Lebensorientierung – Praxis", "BLO-P"),
];

/// Classes with their number of students.
const CLASSES: [(&str, usize); 8] = [
    ("5a", 16),
    ("6a", 17),
    ("7a", 18),
    ("7b", 19),
    ("8a", 17),
    ("8b", 18),
    ("9a", 16),
    ("9b", 17),
];

/// Own sections with their competencies (K7). The second one of
/// "Arbeitshaltung" is not assigned, so it can be deleted.
const OWN_COMPETENCIES: [(&str, &[&str]); 2] = [
    (
        "Arbeitshaltung",
        &[
            "räumen ihren Arbeitsplatz selbständig auf.",
            "beginnen zügig mit der Arbeit.",
        ],
    ),
    (
        "Umgang mit Material",
        &["suchen nach Resten, bevor sie neues Material anschneiden."],
    ),
];

/// Own phrases in section "E1", from level 1 to 5 (S1). Two are missing, so
/// that gaps can be seen.
const OWN_PHRASES: [(&str, [Option<&str>; 5]); 2] = [
    (
        "Zwischenzeugnis",
        [
            None,
            Some("{Name} muss oft daran erinnert werden, {seinen/ihren} Arbeitsplatz aufzuräumen."),
            Some("{Name} räumt {seinen/ihren/den} Arbeitsplatz zuverlässig auf."),
            Some("{Name} beginnt zügig und hält {seinen/ihren/den} Arbeitsplatz in Ordnung."),
            None,
        ],
    ),
    (
        "Jahreszeugnis",
        [
            None,
            Some(
                "{Name} musste oft daran erinnert werden, {seinen/ihren} Arbeitsplatz aufzuräumen.",
            ),
            Some("{Name} räumte {seinen/ihren/den} Arbeitsplatz zuverlässig auf."),
            Some("{Name} begann zügig und hielt {seinen/ihren/den} Arbeitsplatz in Ordnung."),
            None,
        ],
    ),
];

/// A competency as section number and position. Own sections are numbered
/// "E1" and "E2".
type CompetencyRef = (&'static str, i32);

/// Techniques (J9). "Nieten" is not assigned, so it can be deleted.
const TECHNIQUES: [&str; 9] = [
    "Anreißen",
    "Biegen",
    "Bohren",
    "Feilen",
    "Löten",
    "Nieten",
    "Sägen",
    "Schleifen",
    "Warmumformen",
];

/// Name, competencies and techniques of a topic area.
type TopicAreaSpec = (
    &'static str,
    &'static [CompetencyRef],
    &'static [&'static str],
);

/// Topic areas with what new learning units start with (J4, J9).
const TOPIC_AREAS: [TopicAreaSpec; 4] = [
    (
        "Holz",
        &[
            ("1.2.1", 4),
            ("1.2.3", 2),
            ("1.3.2", 4),
            ("1.5.1", 1),
            ("1.5.2", 1),
            ("E2", 1),
        ],
        &["Anreißen", "Sägen", "Schleifen"],
    ),
    (
        "Metall",
        &[("1.2.1", 5), ("1.5.1", 4), ("1.5.2", 1), ("1.5.2", 2)],
        &["Anreißen", "Bohren", "Feilen"],
    ),
    (
        "Kunststoff",
        &[("1.2.3", 4), ("1.3.2", 3), ("1.5.2", 1)],
        &["Sägen", "Warmumformen"],
    ),
    (
        "Elektro",
        &[("1.5.1", 2), ("1.5.2", 3), ("5.1", 5)],
        &["Löten"],
    ),
];

/// Competencies that learning units have besides those of their topic area.
const EXTRA_COMPETENCIES: [(&str, &[CompetencyRef]); 3] = [
    ("Sicher arbeiten in der Werkstatt", &[("E1", 1)]),
    ("Schlüsselbrett", &[("1.3.1", 2), ("1.5.1", 3)]),
    ("Taschenlampe", &[("1.5.3", 1), ("5.2", 3)]),
];

/// Techniques that learning units have besides those of their topic area.
const EXTRA_TECHNIQUES: [(&str, &[&str]); 2] = [
    ("Schlüsselbrett", &["Bohren"]),
    ("Flaschenöffner", &["Biegen"]),
];

/// Learning group, topic area, kind, name, lessons and description.
type UnitSpec = (
    &'static str,
    &'static str,
    Kind,
    &'static str,
    i32,
    Option<&'static str>,
);

/// The learning units in the order of the annual plans. "7a Technik" has
/// lessons left, "7b Technik" has planned too many.
const UNITS: [UnitSpec; 10] = [
    (
        "7a Technik",
        "Holz",
        Kind::FocusTopic,
        "Sicher arbeiten in der Werkstatt",
        8,
        Some("Werkraumordnung, Schutzausrüstung, Handwerkzeuge"),
    ),
    (
        "7a Technik",
        "Holz",
        Kind::Workpiece,
        "Schlüsselbrett",
        24,
        Some("Aus Massivholz, mit fünf Haken"),
    ),
    (
        "7a Technik",
        "Metall",
        Kind::Course,
        "Ständerbohrmaschine",
        6,
        None,
    ),
    (
        "7a Technik",
        "Metall",
        Kind::Workpiece,
        "Flaschenöffner",
        20,
        Some("Aus Flachstahl"),
    ),
    (
        "7a Technik",
        "Kunststoff",
        Kind::Workpiece,
        "Handyhalter",
        18,
        Some("Aus Acrylglas"),
    ),
    (
        "7a Technik",
        "Elektro",
        Kind::FocusTopic,
        "Einfacher Stromkreis",
        12,
        None,
    ),
    (
        "7a Technik",
        "Elektro",
        Kind::Workpiece,
        "Taschenlampe",
        20,
        None,
    ),
    (
        "7b Technik",
        "Holz",
        Kind::Workpiece,
        "Nistkasten",
        36,
        None,
    ),
    (
        "7b Technik",
        "Metall",
        Kind::Workpiece,
        "Flaschenöffner",
        24,
        None,
    ),
    (
        "7b Technik",
        "Elektro",
        Kind::Workpiece,
        "Taschenlampe",
        20,
        None,
    ),
];

/// Which part of a class belongs to a learning group.
#[derive(Clone, Copy)]
enum Part {
    All,
    /// The first half in list order, rounded up.
    FirstHalf,
    SecondHalf,
}

/// Name of a learning group, short name of its subject, and the classes it
/// draws its students from.
type GroupSpec = (&'static str, &'static str, &'static [(&'static str, Part)]);

/// The learning groups. Some span two classes, split in halves.
const GROUPS: [GroupSpec; 8] = [
    ("5a Werken", "WG", &[("5a", Part::All)]),
    ("6a Werken", "WG", &[("6a", Part::All)]),
    ("7a Technik", "Te", &[("7a", Part::All)]),
    ("7b Technik", "Te", &[("7b", Part::All)]),
    (
        "8a/b Technik Gruppe 1",
        "Te",
        &[("8a", Part::FirstHalf), ("8b", Part::FirstHalf)],
    ),
    (
        "8a/b Technik Gruppe 2",
        "Te",
        &[("8a", Part::SecondHalf), ("8b", Part::SecondHalf)],
    ),
    (
        "9a/b Ernährung und Soziales",
        "ES",
        &[("9a", Part::FirstHalf), ("9b", Part::FirstHalf)],
    ),
    (
        "9a/b BLO-P",
        "BLO-P",
        &[("9a", Part::SecondHalf), ("9b", Part::SecondHalf)],
    ),
];

/// One student changes from the first to the second of these groups and
/// later back, as an example of changes during the school year: the last
/// day in the first group and the first day back, counted in days after the
/// first school day.
const GROUP_CHANGE: (&str, &str, i64, i64) =
    ("8a/b Technik Gruppe 1", "8a/b Technik Gruppe 2", 154, 223);

/// Lessons of one learning group on one day: weekday (1 = Monday), first
/// and last period, week of the cycle, name of the group.
type LessonSpec = (i32, i32, i32, Option<i32>, &'static str);

const WEEK_A: Option<i32> = Some(1);
const WEEK_B: Option<i32> = Some(2);

/// The lessons both timetables share.
const LESSONS: [LessonSpec; 13] = [
    (1, 3, 4, None, "5a Werken"),
    (1, 5, 6, None, "6a Werken"),
    (2, 1, 2, None, "7b Technik"),
    (2, 3, 5, WEEK_A, "8a/b Technik Gruppe 1"),
    (2, 3, 5, WEEK_B, "8a/b Technik Gruppe 2"),
    (3, 1, 4, None, "9a/b Ernährung und Soziales"),
    (3, 5, 6, None, "9a/b BLO-P"),
    (4, 1, 2, WEEK_A, "8a/b Technik Gruppe 1"),
    (4, 1, 2, WEEK_B, "8a/b Technik Gruppe 2"),
    (4, 3, 4, None, "7a Technik"),
    (4, 8, 9, None, "9a/b BLO-P"),
    (5, 3, 4, WEEK_A, "5a Werken"),
    (5, 3, 4, WEEK_B, "6a Werken"),
];

/// Name of a timetable, its first day counted in days after the first
/// school day, and the lessons only this timetable has. The second one
/// starts on a Monday and moves a double lesson of "7a Technik".
const TIMETABLES: [(&str, i64, LessonSpec); 2] = [
    ("ab September", 0, (1, 1, 2, None, "7a Technik")),
    ("2. Halbjahr", 153, (5, 5, 6, None, "7a Technik")),
];

/// Place of a block in its learning group, counted from 0 without cancelled
/// ones, the learning unit held in it, the techniques used and the remark.
type RecordSpec = (
    usize,
    Option<&'static str>,
    &'static [&'static str],
    Option<&'static str>,
);

/// Records that say more than "as planned", all of one group (W4, W6).
const SPECIAL_RECORDS: (&str, [RecordSpec; 4]) = (
    "7a Technik",
    [
        (
            4,
            Some("Schlüsselbrett"),
            &["Anreißen", "Sägen"],
            Some("Vertretung, Zuschnitt fertig"),
        ),
        (
            7,
            Some("Ständerbohrmaschine"),
            &["Bohren"],
            Some("Vorgezogen, das Holz war noch nicht da"),
        ),
        (9, None, &[], Some("Werkraum aufgeräumt")),
        (10, Some("Schlüsselbrett"), &["Schleifen"], None),
    ],
);

/// Every n-th past block has a missing student, every second one of them two.
const ABSENCE_EVERY: usize = 4;

/// Of n records with a learning unit, the last one has no rating (B1a).
const UNRATED_EVERY: usize = 3;

/// Number of past blocks without a record.
const OPEN_RECORDS: usize = 4;

/// Students that have not been assigned to a class yet.
const STUDENTS_WITHOUT_CLASS: usize = 2;

/// Every n-th student is addressed by first name only (concept S7).
const NAME_ONLY_EVERY: usize = 12;

const FIRST_NAMES: [(&str, FormOfAddress); 40] = [
    ("Anna", FormOfAddress::She),
    ("Ben", FormOfAddress::He),
    ("Clara", FormOfAddress::She),
    ("David", FormOfAddress::He),
    ("Elif", FormOfAddress::She),
    ("Finn", FormOfAddress::He),
    ("Greta", FormOfAddress::She),
    ("Hasan", FormOfAddress::He),
    ("Ida", FormOfAddress::She),
    ("Jonas", FormOfAddress::He),
    ("Katharina", FormOfAddress::She),
    ("Leon", FormOfAddress::He),
    ("Mia", FormOfAddress::She),
    ("Noah", FormOfAddress::He),
    ("Olivia", FormOfAddress::She),
    ("Paul", FormOfAddress::He),
    ("Rosa", FormOfAddress::She),
    ("Samuel", FormOfAddress::He),
    ("Theresa", FormOfAddress::She),
    ("Umut", FormOfAddress::He),
    ("Valentina", FormOfAddress::She),
    ("Wladimir", FormOfAddress::He),
    ("Yasmin", FormOfAddress::She),
    ("Zoran", FormOfAddress::He),
    ("Amelie", FormOfAddress::She),
    ("Bastian", FormOfAddress::He),
    ("Chiara", FormOfAddress::She),
    ("Emil", FormOfAddress::He),
    ("Franziska", FormOfAddress::She),
    ("Georg", FormOfAddress::He),
    ("Hanna", FormOfAddress::She),
    ("Ivan", FormOfAddress::He),
    ("Johanna", FormOfAddress::She),
    ("Kilian", FormOfAddress::He),
    ("Leyla", FormOfAddress::She),
    ("Maximilian", FormOfAddress::He),
    ("Nele", FormOfAddress::She),
    ("Oskar", FormOfAddress::He),
    ("Sophie", FormOfAddress::She),
    ("Tobias", FormOfAddress::He),
];

const LAST_NAMES: [&str; 47] = [
    "Aigner",
    "Bauer",
    "Celik",
    "Dietrich",
    "Eder",
    "Fischer",
    "Gruber",
    "Huber",
    "Ivanov",
    "Jäger",
    "Kaya",
    "Lang",
    "Maier",
    "Novak",
    "Obermeier",
    "Petrov",
    "Reiter",
    "Schmid",
    "Thoma",
    "Unger",
    "Vogel",
    "Wagner",
    "Yilmaz",
    "Ziegler",
    "Auer",
    "Brandl",
    "Demir",
    "Egger",
    "Friedl",
    "Graf",
    "Hofmann",
    "Kraus",
    "Lechner",
    "Moser",
    "Neumann",
    "Pichler",
    "Rieger",
    "Schuster",
    "Steiner",
    "Wimmer",
    "Zimmermann",
    "Kovac",
    "Hartl",
    "Seidl",
    "Arslan",
    "Berger",
    "Lindner",
];

/// How many rows of each kind exist or were touched.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub school_years: u64,
    pub free_periods: u64,
    pub subjects: u64,
    pub school_classes: u64,
    pub catalogs: u64,
    pub competencies: u64,
    pub students: u64,
    pub learning_groups: u64,
    pub group_memberships: u64,
    pub timetables: u64,
    pub timetable_entries: u64,
    pub lesson_blocks: u64,
    pub topic_areas: u64,
    pub techniques: u64,
    pub learning_units: u64,
    pub lesson_records: u64,
    pub absences: u64,
    pub observations: u64,
    pub notes: u64,
    pub report_types: u64,
    pub phrases: u64,
    pub report_texts: u64,
}

impl Counts {
    /// Report types do not count, because the migration creates some (D-Z6).
    fn is_empty(&self) -> bool {
        *self
            == Self {
                report_types: self.report_types,
                ..Self::default()
            }
    }
}

impl std::fmt::Display for Counts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} Schuljahre, {} unterrichtsfreie Zeiten, {} Fächer, {} Klassen, \
             {} Kataloge mit {} Kompetenzen, {} Schüler, \
             {} Lerngruppen mit {} Mitgliedschaften, {} Stundenpläne mit {} Einträgen, \
             {} Unterrichtsblöcke, {} Themenbereiche, {} Arbeitstechniken, {} Lerneinheiten, \
             {} Nachweise mit {} Fehlzeiten und {} Beobachtungen, {} Notizen, \
             {} Zeugnisarten mit {} Sätzen, {} Zeugnistexte",
            self.school_years,
            self.free_periods,
            self.subjects,
            self.school_classes,
            self.catalogs,
            self.competencies,
            self.students,
            self.learning_groups,
            self.group_memberships,
            self.timetables,
            self.timetable_entries,
            self.lesson_blocks,
            self.topic_areas,
            self.techniques,
            self.learning_units,
            self.lesson_records,
            self.absences,
            self.observations,
            self.notes,
            self.report_types,
            self.phrases,
            self.report_texts
        )
    }
}

/// What a run of the command did.
#[derive(Debug)]
pub struct Summary {
    /// Name of the school year the example data belongs to.
    pub school_year: String,
    /// What `--reset` deleted before filling. `None` without a reset.
    pub deleted: Option<Counts>,
    pub created: Counts,
}

async fn count(db: &impl ConnectionTrait) -> Result<Counts> {
    Ok(Counts {
        school_years: school_year::Entity::find().count(db).await?,
        free_periods: school_free_period::Entity::find().count(db).await?,
        subjects: subject::Entity::find().count(db).await?,
        school_classes: school_class::Entity::find().count(db).await?,
        catalogs: catalog::Entity::find().count(db).await?,
        competencies: competency::Entity::find().count(db).await?,
        students: student::Entity::find().count(db).await?,
        learning_groups: learning_group::Entity::find().count(db).await?,
        group_memberships: group_membership::Entity::find().count(db).await?,
        timetables: timetable::Entity::find().count(db).await?,
        timetable_entries: timetable_entry::Entity::find().count(db).await?,
        lesson_blocks: lesson_block::Entity::find().count(db).await?,
        topic_areas: topic_area::Entity::find().count(db).await?,
        techniques: technique::Entity::find().count(db).await?,
        learning_units: learning_unit::Entity::find().count(db).await?,
        lesson_records: lesson_record::Entity::find().count(db).await?,
        absences: absence::Entity::find().count(db).await?,
        observations: observation::Entity::find().count(db).await?,
        notes: note::Entity::find().count(db).await?,
        report_types: report_type::Entity::find().count(db).await?,
        phrases: phrase::Entity::find().count(db).await?,
        report_texts: report_text::Entity::find().count(db).await?,
    })
}

/// Deletes all domain data. Account, sessions and login tokens stay (E3).
async fn clear(db: &impl ConnectionTrait) -> Result<()> {
    // Dependent rows first. Assigned competencies and techniques go with
    // their learning unit, topic area or record, absences with their record.
    note::Entity::delete_many().exec(db).await?;
    report_text::Entity::delete_many().exec(db).await?;
    phrase::Entity::delete_many().exec(db).await?;
    report_type::Entity::delete_many().exec(db).await?;
    observation::Entity::delete_many().exec(db).await?;
    lesson_record::Entity::delete_many().exec(db).await?;
    learning_unit::Entity::delete_many().exec(db).await?;
    topic_area::Entity::delete_many().exec(db).await?;
    technique::Entity::delete_many().exec(db).await?;
    lesson_block::Entity::delete_many().exec(db).await?;
    timetable_entry::Entity::delete_many().exec(db).await?;
    timetable::Entity::delete_many().exec(db).await?;
    group_membership::Entity::delete_many().exec(db).await?;
    learning_group::Entity::delete_many().exec(db).await?;
    enrollment::Entity::delete_many().exec(db).await?;
    student::Entity::delete_many().exec(db).await?;
    school_free_period::Entity::delete_many().exec(db).await?;
    school_year::Entity::delete_many().exec(db).await?;
    school_class::Entity::delete_many().exec(db).await?;
    subject::Entity::delete_many().exec(db).await?;
    // Sections and competencies go with their catalog.
    catalog::Entity::delete_many().exec(db).await?;
    Ok(())
}

/// The school year that contains `today`, or the next one during the summer
/// holidays, taken from the holiday data file (E1). Falls back to its last
/// school year.
fn current_school_year(today: NaiveDate) -> &'static SchoolYearTemplate {
    let years = &calendar::holiday_data().school_years;
    years
        .iter()
        .find(|year| year.last_school_day >= today)
        .or(years.last())
        .expect("the holiday data file contains school years")
}

/// First name, last name and form of address of the n-th example student.
/// The step widths share no factor with the list lengths, so names repeat
/// as late as possible and never within the example data.
fn example_student(index: usize) -> (&'static str, &'static str, FormOfAddress) {
    let (first_name, form_of_address) = FIRST_NAMES[(index * 7) % FIRST_NAMES.len()];
    let last_name = LAST_NAMES[(index * 5) % LAST_NAMES.len()];
    let form_of_address = if index % NAME_ONLY_EVERY == NAME_ONLY_EVERY - 1 {
        FormOfAddress::NameOnly
    } else {
        form_of_address
    };
    (first_name, last_name, form_of_address)
}

/// The ids of all competencies by section number and position. The example
/// data has one curriculum and the own competencies, so this is unique.
async fn competency_ids_by_ref(db: &impl ConnectionTrait) -> Result<HashMap<(String, i32), i32>> {
    let numbers: HashMap<i32, String> = section::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .map(|section| (section.id, section.number))
        .collect();
    let competencies = competency::Entity::find().all(db).await?;
    Ok(competencies
        .into_iter()
        .map(|row| ((numbers[&row.section_id].clone(), row.position), row.id))
        .collect())
}

/// The only block of a learning group on a day.
async fn block_on(
    db: &impl ConnectionTrait,
    group_id: i32,
    date: NaiveDate,
) -> Result<lesson_block::Model> {
    lesson_block::Entity::find()
        .filter(lesson_block::Column::LearningGroupId.eq(group_id))
        .filter(lesson_block::Column::Date.eq(date))
        .one(db)
        .await?
        .context("the example timetable has a lesson on this day")
}

/// The students missing in the n-th past block.
async fn missing_students(
    db: &impl ConnectionTrait,
    block: &lesson_block::Model,
    index: usize,
) -> Result<Vec<i32>> {
    if !index.is_multiple_of(ABSENCE_EVERY) {
        return Ok(Vec::new());
    }
    let turn = index / ABSENCE_EVERY;
    let members = members_on(db, block.learning_group_id, block.date).await?;
    Ok(members
        .iter()
        .cycle()
        .skip(turn * 5 % members.len().max(1))
        .take((1 + turn % 2).min(members.len()))
        .map(|student| student.id)
        .collect())
}

/// Records of the past blocks, as planned except for `SPECIAL_RECORDS`. The
/// latest ones stay open (W3b).
async fn insert_records(
    db: &impl ConnectionTrait,
    group_ids: &HashMap<&str, i32>,
    techniques: &HashMap<&str, i32>,
    today: NaiveDate,
) -> Result<()> {
    let plans = plans_of(db, group_ids.values().copied().collect()).await?;
    // These change what is planned for the blocks after them, so they come
    // first.
    let (group, records) = SPECIAL_RECORDS;
    let plan = &plans[&group_ids[group]];
    for (index, unit, used, remark) in records {
        let Some(block) = plan.blocks.get(index).filter(|block| block.date < today) else {
            continue;
        };
        let input = RecordInput {
            learning_unit_id: unit.map(|name| {
                let unit = plan.units.iter().find(|unit| unit.name == name);
                unit.expect("the learning unit was just added").id
            }),
            remark: remark.map(str::to_owned),
            technique_ids: used.iter().map(|name| techniques[name]).collect(),
            ..Default::default()
        };
        save_record(db, block, input, today).await?;
    }

    let plans = plans_of(db, group_ids.values().copied().collect()).await?;
    let mut past: Vec<_> = plans
        .values()
        .flat_map(|plan| plan.blocks_with_units())
        .filter(|(block, _)| block.date < today)
        .collect();
    past.sort_by_key(|(block, _)| (block.date, block.first_period, block.id));
    past.truncate(past.len().saturating_sub(OPEN_RECORDS));
    for (index, (block, unit)) in past.into_iter().enumerate() {
        if plans[&block.learning_group_id]
            .records
            .contains_key(&block.id)
        {
            continue;
        }
        let input = RecordInput {
            learning_unit_id: unit.map(|unit| unit.id),
            absent_student_ids: missing_students(db, block, index).await?,
            ..Default::default()
        };
        save_record(db, block, input, today).await?;
    }
    Ok(())
}

/// The stars of a student in a rating. Most stay at 3 (B5); the others lean
/// to the same side for the same student, so that strengths become visible.
fn example_stars(student: usize, competency: usize, block: usize) -> i32 {
    match (student * 5 + competency * 3 + block) % 7 {
        0 if student.is_multiple_of(3) => 5,
        0 | 1 if !student.is_multiple_of(4) => 4,
        2 if student % 4 == 1 => 1,
        2 if student.is_multiple_of(4) => 2,
        _ => 3,
    }
}

/// Every how many deviations from 3 stars one has a note.
const NOTED_EVERY: usize = 5;

/// An example text for a note that explains the stars.
fn example_note(stars: i32, index: usize) -> &'static str {
    let texts = match stars {
        5 => [
            "Hat das Werkstück ohne Hilfe fertiggestellt und danach anderen den Arbeitsschritt erklärt.",
            "Hat einen Fehler in der Zeichnung selbst gefunden und verbessert.",
        ],
        4 => [
            "Hat sehr genau gearbeitet und die Maße am Ende selbst geprüft.",
            "War früh fertig und hat den Arbeitsplatz ohne Aufforderung aufgeräumt.",
        ],
        2 => [
            "Hat die Reihenfolge der Arbeitsschritte erst nach mehrmaligem Nachfragen eingehalten.",
            "War unkonzentriert und musste ein Teil neu anfangen.",
        ],
        _ => [
            "Hat trotz Ermahnung ohne Schutzbrille gearbeitet. Sicherheitsregeln noch einmal besprochen.",
            "Hatte kein Material dabei und hat kaum mitgearbeitet.",
        ],
    };
    texts[index % texts.len()]
}

/// Notes without a block for the first students of a class.
const FREE_NOTES_CLASS: &str = "7a";
const FREE_NOTES: [&str; 2] = [
    "Telefonat mit den Eltern: Praktikum in einer Schreinerei ist geplant.",
    "Möchte im zweiten Halbjahr am Wettbewerb teilnehmen.",
];

/// The group whose first students have a report text, and how many of them.
const REPORT_TEXT_GROUP: &str = "7a Technik";
const REPORT_TEXTS: usize = 2;

/// Ratings of the recorded blocks with a learning unit, with a few notes.
/// The first two competencies of the unit take turns with the following
/// ones.
async fn insert_ratings(db: &impl ConnectionTrait, group_ids: &HashMap<&str, i32>) -> Result<()> {
    let plans = plans_of(db, group_ids.values().copied().collect()).await?;
    let mut deviations = 0;
    for (group, _, _) in GROUPS {
        let plan = &plans[&group_ids[group]];
        let competencies = competencies_of(db, &plan.units).await?;
        let recorded = plan
            .blocks
            .iter()
            .filter_map(|block| Some((block, plan.records.get(&block.id)?)))
            .filter_map(|(block, record)| Some((block, record.id, record.learning_unit_id?)));
        for (index, (block, record_id, unit_id)) in recorded.enumerate() {
            if index % UNRATED_EVERY == UNRATED_EVERY - 1 {
                continue;
            }
            let absent = absences_of(db, vec![record_id]).await?;
            let absent = absent.get(&record_id).map_or(&[][..], Vec::as_slice);
            let members = members_on(db, block.learning_group_id, block.date).await?;
            let ids = competencies.get(&unit_id).map_or(&[][..], Vec::as_slice);
            let focus = ids.iter().cycle().skip(index / 4).take(ids.len().min(2));
            let mut observations = Vec::new();
            for (place, &competency_id) in focus.enumerate() {
                for (student, row) in members.iter().enumerate() {
                    if !absent.contains(&row.id) {
                        observations.push(Stars {
                            student_id: row.id,
                            competency_id,
                            stars: example_stars(student, place, index),
                        });
                    }
                }
            }
            let deviating: Vec<Stars> = observations
                .iter()
                .copied()
                .filter(|row| row.stars != 3)
                .collect();
            save_rating(db, block, observations).await?;
            for row in deviating {
                deviations += 1;
                if deviations % NOTED_EVERY == 0 {
                    let text = example_note(row.stars, deviations / NOTED_EVERY);
                    add_to_block(db, block, row.student_id, text).await?;
                }
            }
        }
    }
    Ok(())
}

async fn fill(db: &impl ConnectionTrait, today: NaiveDate) -> Result<String> {
    let template = current_school_year(today);
    let year = insert_with_free_periods(
        db,
        template.name.clone(),
        template.first_school_day,
        template.last_school_day,
        calendar::suggested_first_term_end(template.first_school_day, template.last_school_day),
    )
    .await?;

    let mut subject_ids = HashMap::new();
    for (name, short_name) in SUBJECTS {
        let subject = insert_subject(db, name, short_name).await?;
        subject_ids.insert(short_name, subject.id);
    }

    import_valid(db, STARTER_CATALOG).await?;
    for (title, texts) in OWN_COMPETENCIES {
        let section = insert_section(db, title).await?;
        for text in texts {
            insert_competency(db, section.id, text).await?;
        }
    }

    let section_ids: HashMap<String, i32> = section::Entity::find()
        .all(db)
        .await?
        .into_iter()
        .map(|section| (section.number, section.id))
        .collect();
    let report_types = ensure_presets(db).await?;
    phrase_file::import_included(db).await?;
    for (name, texts) in OWN_PHRASES {
        let texts = texts.map(|text| text.map(str::to_owned));
        replace_phrases(db, report_types[name], section_ids["E1"], texts).await?;
    }

    // Students of each class in the order they were created.
    let mut students_of: HashMap<&str, Vec<i32>> = HashMap::new();
    let mut index = 0;
    for (class_name, size) in CLASSES {
        let class = insert_class(db, class_name).await?;
        for _ in 0..size {
            let (first_name, last_name, form_of_address) = example_student(index);
            let student_id = insert_student(
                db,
                year.id,
                first_name.to_owned(),
                Some(last_name.to_owned()),
                form_of_address,
                Some(class.id),
            )
            .await?;
            students_of.entry(class_name).or_default().push(student_id);
            index += 1;
        }
    }
    for _ in 0..STUDENTS_WITHOUT_CLASS {
        let (first_name, last_name, form_of_address) = example_student(index);
        insert_student(
            db,
            year.id,
            first_name.to_owned(),
            Some(last_name.to_owned()),
            form_of_address,
            None,
        )
        .await?;
        index += 1;
    }

    let mut groups = HashMap::new();
    for (name, subject, sources) in GROUPS {
        let group = insert_group(db, year.id, name, subject_ids[subject]).await?;
        let mut members = Vec::new();
        for (class_name, part) in sources {
            let students = &students_of[class_name];
            let half = students.len().div_ceil(2);
            members.extend_from_slice(match part {
                Part::All => students,
                Part::FirstHalf => &students[..half],
                Part::SecondHalf => &students[half..],
            });
        }
        insert_members(db, &group, &members).await?;
        groups.insert(name, (group, members));
    }

    // The first member of one group changes to another and later returns.
    let (from, to, left_after, back_after) = GROUP_CHANGE;
    let (from_group, from_members) = &groups[from];
    let (to_group, _) = &groups[to];
    let student_id = from_members[0];
    let left_on = year.start_date + Duration::days(left_after);
    let back_on = year.start_date + Duration::days(back_after);
    let first_period = group_membership::Entity::find()
        .filter(group_membership::Column::LearningGroupId.eq(from_group.id))
        .filter(group_membership::Column::StudentId.eq(student_id))
        .one(db)
        .await?
        .expect("the student was just added");
    set_period(db, first_period.id, None, Some(left_on)).await?;
    add_period(
        db,
        to_group,
        student_id,
        Some(left_on + Duration::days(1)),
        Some(back_on - Duration::days(1)),
    )
    .await?;
    add_period(db, from_group, student_id, Some(back_on), None).await?;

    // Both timetables count from the first school week as week A.
    for (name, starts_after, extra) in TIMETABLES {
        let input = TimetableInput {
            name: name.to_owned(),
            valid_from: year.start_date + Duration::days(starts_after),
            cycle_length: 2,
            cycle_anchor_date: Some(year.start_date),
        };
        let timetable = insert_timetable(db, year.id, input).await?;
        let entries: Vec<_> = LESSONS
            .into_iter()
            .chain([extra])
            .flat_map(|(weekday, first, last, cycle_week, group)| {
                let learning_group_id = groups[group].0.id;
                (first..=last).map(move |period| EntryInput {
                    learning_group_id,
                    weekday,
                    period,
                    cycle_week,
                })
            })
            .collect();
        replace_entries(db, &timetable, &entries).await?;
    }
    reconcile(db, year.id).await?;

    // In the second week, the second lesson of a double lesson is
    // cancelled, and another double lesson moves from Tuesday to Friday.
    let monday = year.start_date + Duration::days(6);
    let double = block_on(db, groups["7a Technik"].0.id, monday).await?;
    let second = split_block(db, double, 1).await?;
    cancel_block(db, second, Some("Schulversammlung")).await?;
    let moved = block_on(db, groups["7b Technik"].0.id, monday + Duration::days(1)).await?;
    let group_id = moved.learning_group_id;
    cancel_block(db, moved, Some("Wandertag")).await?;
    insert_manual(db, group_id, monday + Duration::days(4), 1, 2).await?;

    let competencies = competency_ids_by_ref(db).await?;
    let ids_of = |refs: &[CompetencyRef]| -> Vec<i32> {
        refs.iter()
            .map(|&(section, position)| competencies[&(section.to_owned(), position)])
            .collect()
    };
    let extra = HashMap::from(EXTRA_COMPETENCIES);
    let mut techniques = HashMap::new();
    for name in TECHNIQUES {
        techniques.insert(name, insert_technique(db, name).await?.id);
    }
    let techniques_of =
        |names: &[&str]| -> Vec<i32> { names.iter().map(|name| techniques[name]).collect() };
    let extra_techniques = HashMap::from(EXTRA_TECHNIQUES);
    let group_ids: HashMap<_, _> = groups
        .iter()
        .map(|(name, (group, _))| (*name, group.id))
        .collect();
    let mut areas = HashMap::new();
    for (name, refs, presets) in TOPIC_AREAS {
        let area = insert_topic_area(db, name, ids_of(refs), techniques_of(presets)).await?;
        areas.insert(name, (area.id, refs, presets));
    }
    for (group, area, kind, name, lesson_quota, description) in UNITS {
        let (topic_area_id, refs, presets) = areas[area];
        let mut competency_ids = ids_of(refs);
        competency_ids.extend(ids_of(extra.get(name).copied().unwrap_or_default()));
        let mut technique_ids = techniques_of(presets);
        technique_ids.extend(techniques_of(
            extra_techniques.get(name).copied().unwrap_or_default(),
        ));
        let input = UnitInput {
            name: name.to_owned(),
            topic_area_id,
            kind,
            lesson_quota,
            description: description.map(str::to_owned),
            competency_ids,
            technique_ids,
        };
        insert_unit(db, groups[group].0.id, input).await?;
    }

    insert_records(db, &group_ids, &techniques, today).await?;
    insert_ratings(db, &group_ids).await?;
    let date = today.min(year.start_date + Duration::days(20));
    for (&student_id, text) in students_of[FREE_NOTES_CLASS].iter().zip(FREE_NOTES) {
        add_note(db, student_id, date, text, today).await?;
    }
    // The first two students of a group already have their text.
    let group_id = group_ids[REPORT_TEXT_GROUP];
    let members = members_on(db, group_id, year.start_date).await?;
    for student in members.iter().take(REPORT_TEXTS) {
        save_suggestion(db, group_id, report_types["Jahreszeugnis"], student.id).await?;
    }

    Ok(year.name)
}

/// Fills the database with example data.
///
/// A database that already holds domain data is left alone unless `reset`
/// is set, and a reset is refused while mail delivery is configured, which
/// marks an instance in operation (E3, E4). Either everything happens or
/// nothing.
pub async fn run(
    db: &DatabaseConnection,
    mail_configured: bool,
    reset: bool,
    today: NaiveDate,
) -> Result<Summary> {
    let transaction = db.begin().await?;
    let existing = count(&transaction).await?;

    let deleted = if existing.is_empty() {
        None
    } else if !reset {
        bail!(
            "Die Datenbank enthält schon Daten ({existing}). Beispieldaten kommen nur in eine \
             leere Datenbank. Mit \"--reset\" werden die vorhandenen Fachdaten vorher gelöscht."
        );
    } else if mail_configured {
        bail!(
            "\"--reset\" löscht alle Fachdaten und ist gesperrt, solange der Mailversand \
             eingerichtet ist (SMTP-Werte gesetzt). Das schützt eine Instanz im Betrieb."
        );
    } else {
        clear(&transaction).await?;
        Some(existing)
    };

    let school_year = fill(&transaction, today).await?;
    let created = count(&transaction).await?;
    transaction.commit().await?;

    Ok(Summary {
        school_year,
        deleted,
        created,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn example_data_belongs_to_the_current_school_year() {
        let name = |today| current_school_year(today).name.as_str();
        assert_eq!(name(date(2026, 11, 26)), "2026/27");
        // The last and the first day of a school year belong to it.
        assert_eq!(name(date(2027, 7, 30)), "2026/27");
        assert_eq!(name(date(2027, 9, 14)), "2027/28");
        // In the summer holidays the next one is used.
        assert_eq!(name(date(2027, 8, 20)), "2027/28");
        // Beyond the data file the last school year is used.
        assert_eq!(name(date(2031, 1, 1)), "2029/30");
    }

    #[test]
    fn example_students_are_all_different() {
        let total: usize =
            CLASSES.iter().map(|(_, size)| size).sum::<usize>() + STUDENTS_WITHOUT_CLASS;
        assert_eq!(total, 140);

        let names: HashSet<_> = (0..total)
            .map(|index| {
                let (first_name, last_name, _) = example_student(index);
                (first_name, last_name)
            })
            .collect();
        assert_eq!(names.len(), total);
    }

    #[test]
    fn example_students_use_every_form_of_address() {
        let forms: Vec<_> = (0..140).map(|index| example_student(index).2).collect();
        let count = |form| forms.iter().filter(|value| **value == form).count();
        assert_eq!(count(FormOfAddress::NameOnly), 11);
        assert!(count(FormOfAddress::He) > 50);
        assert!(count(FormOfAddress::She) > 50);
    }
}
