//! An imported curriculum in one version.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "catalog")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// Fixed identifier from the file. Part of the id of every competency
    /// (concept, K3).
    pub key: String,
    pub title: String,
    /// E.g. "gültig ab Schuljahr 2026/27".
    pub version: String,
    /// Where the texts come from.
    pub source: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
