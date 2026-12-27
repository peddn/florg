//! A kind of report, such as the one at the end of the school year. Valid
//! for all school years (concept, S3).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// The part of a school year whose observations count.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, DeriveActiveEnum, Serialize, Deserialize,
)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::None)")]
#[serde(rename_all = "snake_case")]
pub enum Period {
    #[sea_orm(string_value = "first_term")]
    FirstTerm,
    #[sea_orm(string_value = "school_year")]
    SchoolYear,
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "report_type")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// E.g. "Jahreszeugnis".
    pub name: String,
    pub period: Period,
    /// How many sentences a report text should have.
    pub sentence_count: i32,
    /// Sections with fewer observations are not suggested (S9).
    pub min_observations: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
