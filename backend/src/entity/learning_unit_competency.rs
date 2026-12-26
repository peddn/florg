//! A competency that a learning unit aims at
//! (concept, J4, K10).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "learning_unit_competency")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub learning_unit_id: i32,
    pub competency_id: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
