//! A competency that new learning units of a topic area start with
//! (concept, J4).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "topic_area_competency")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub topic_area_id: i32,
    pub competency_id: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
