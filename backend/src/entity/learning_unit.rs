//! A part of the annual plan of a learning group (concept, J1, J3).

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Kind of a learning unit (data model, D6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::None)")]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[sea_orm(string_value = "workpiece")]
    Workpiece,
    #[sea_orm(string_value = "course")]
    Course,
    #[sea_orm(string_value = "focus_topic")]
    FocusTopic,
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "learning_unit")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub learning_group_id: i32,
    pub topic_area_id: i32,
    /// E.g. "Schlüsselbrett".
    pub name: String,
    pub kind: Kind,
    /// Planned lessons, at least 1.
    pub lesson_quota: i32,
    pub description: Option<String>,
    /// Order in the annual plan. May have gaps.
    pub position: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
