//! The stars of a student for a competency in a recorded lesson block
//! (concept B1 to B6).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "observation")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub lesson_record_id: i32,
    pub student_id: i32,
    pub competency_id: i32,
    /// 1 to 5.
    pub stars: i32,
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
