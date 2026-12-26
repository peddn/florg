//! A student who was missing in a recorded lesson block (concept W6a). The
//! reason is never stored.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "absence")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub lesson_record_id: i32,
    pub student_id: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::lesson_record::Entity",
        from = "Column::LessonRecordId",
        to = "super::lesson_record::Column::Id"
    )]
    LessonRecord,
}

impl Related<super::lesson_record::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::LessonRecord.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
