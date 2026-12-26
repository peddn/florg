//! The teacher's own division of a year, e.g. by material. Shared by all
//! learning groups and school years (concept, J2).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "topic_area")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// E.g. "Holz".
    pub name: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
