//! A sentence for reports: one per report type, section and level (concept,
//! S1 to S4). The text contains placeholders (S7).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "phrase")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub report_type_id: i32,
    pub section_id: i32,
    /// 1 to 5, like the stars.
    pub level: i32,
    pub text: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
