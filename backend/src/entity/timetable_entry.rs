//! One lesson in the weekly grid of a timetable.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "timetable_entry")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub timetable_id: i32,
    pub learning_group_id: i32,
    /// 1 = Monday to 5 = Friday.
    pub weekday: i32,
    /// Number of the lesson on that day.
    pub period: i32,
    /// `None` = every week, 1 = only week A, 2 = only week B.
    pub cycle_week: Option<i32>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
