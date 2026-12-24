//! A weekly plan of all learning groups. It is valid from its first day
//! until the next timetable of the school year starts.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "timetable")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub school_year_id: i32,
    pub name: String,
    /// First day of validity, unique within the school year.
    pub valid_from: Date,
    /// 1 = every week is the same, 2 = weeks A and B alternate.
    pub cycle_length: i32,
    /// Monday of a school week that is a week A. Only set if
    /// `cycle_length` is 2.
    pub cycle_anchor_date: Option<Date>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
