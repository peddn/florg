//! A technique that was used in a recorded lesson block
//! (concept, W6).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "lesson_record_technique")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub lesson_record_id: i32,
    pub technique_id: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
