//! Schema migrations (data model, D7).
//!
//! Every schema change is a new module in this directory, registered in
//! `Migrator::migrations` in chronological order. Existing migrations are
//! never edited after they have been merged.

use sea_orm_migration::prelude::*;

mod m20261126_000001_create_auth_tables;
mod m20261126_000002_create_school_year_tables;
mod m20261126_000003_create_subject_and_school_class;
mod m20261126_000004_create_student_and_enrollment;
mod m20261126_000005_create_learning_group_tables;
mod m20261126_000006_allow_returning_group_members;
mod m20261224_000007_create_timetable_tables;
mod m20261224_000008_create_lesson_block;
mod m20261226_000009_create_catalog_tables;
mod m20261226_000010_create_learning_unit_tables;
mod m20261226_000011_create_competency_links;
mod m20261226_000012_create_technique_tables;
mod m20261226_000013_create_lesson_record_tables;
mod m20261226_000014_create_absence;
mod m20261226_000015_create_observation;
mod m20261227_000016_create_note;
mod m20261227_000017_create_phrase_tables;
mod m20261227_000018_create_report_text;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261126_000001_create_auth_tables::Migration),
            Box::new(m20261126_000002_create_school_year_tables::Migration),
            Box::new(m20261126_000003_create_subject_and_school_class::Migration),
            Box::new(m20261126_000004_create_student_and_enrollment::Migration),
            Box::new(m20261126_000005_create_learning_group_tables::Migration),
            Box::new(m20261126_000006_allow_returning_group_members::Migration),
            Box::new(m20261224_000007_create_timetable_tables::Migration),
            Box::new(m20261224_000008_create_lesson_block::Migration),
            Box::new(m20261226_000009_create_catalog_tables::Migration),
            Box::new(m20261226_000010_create_learning_unit_tables::Migration),
            Box::new(m20261226_000011_create_competency_links::Migration),
            Box::new(m20261226_000012_create_technique_tables::Migration),
            Box::new(m20261226_000013_create_lesson_record_tables::Migration),
            Box::new(m20261226_000014_create_absence::Migration),
            Box::new(m20261226_000015_create_observation::Migration),
            Box::new(m20261227_000016_create_note::Migration),
            Box::new(m20261227_000017_create_phrase_tables::Migration),
            Box::new(m20261227_000018_create_report_text::Migration),
        ]
    }
}
