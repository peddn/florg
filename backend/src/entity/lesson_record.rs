//! The record of a lesson block that took place (concept W3 to W6). A block
//! counts as held if and only if it has one (data model, D-N3).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "lesson_record")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(unique)]
    pub lesson_block_id: i32,
    /// `None` means "Ohne Lerneinheit" (W4).
    pub learning_unit_id: Option<i32>,
    pub remark: Option<String>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::lesson_block::Entity",
        from = "Column::LessonBlockId",
        to = "super::lesson_block::Column::Id"
    )]
    LessonBlock,
}

impl Related<super::lesson_block::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::LessonBlock.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
