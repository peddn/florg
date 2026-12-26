//! Consecutive lessons of a learning group on one day. The smallest unit
//! for records and observations (concept, glossary).

use sea_orm::entity::prelude::*;
use serde::Serialize;

/// Status of a lesson block (data model, D6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::None)")]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[sea_orm(string_value = "planned")]
    Planned,
    #[sea_orm(string_value = "cancelled")]
    Cancelled,
}

/// Where a lesson block comes from (data model, D6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::None)")]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// From the timetable.
    #[sea_orm(string_value = "generated")]
    Generated,
    /// Split by hand.
    #[sea_orm(string_value = "split")]
    Split,
    /// Created by hand.
    #[sea_orm(string_value = "manual")]
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "lesson_block")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub learning_group_id: i32,
    pub date: Date,
    /// Number of the first lesson.
    pub first_period: i32,
    /// Number of lessons, at least 1.
    pub duration: i32,
    pub status: Status,
    pub cancel_reason: Option<String>,
    pub origin: Origin,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_one = "super::lesson_record::Entity")]
    LessonRecord,
}

impl Related<super::lesson_record::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::LessonRecord.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
