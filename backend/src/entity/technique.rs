//! What is done in class, such as sawing. Shared by all learning groups and
//! school years, and never graded (concept, J9).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "technique")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// E.g. "Sägen".
    pub name: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
