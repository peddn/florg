//! Tables for timetables: `timetable`, `timetable_entry`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // As with learning groups, the endpoints check what is still in
        // use. The foreign keys only guard against mistakes.
        manager
            .create_table(
                Table::create()
                    .table(Timetable::Table)
                    .col(pk_auto(Timetable::Id))
                    .col(integer(Timetable::SchoolYearId))
                    .col(string(Timetable::Name))
                    .col(date(Timetable::ValidFrom))
                    .col(integer(Timetable::CycleLength))
                    .col(date_null(Timetable::CycleAnchorDate))
                    .col(timestamp_with_time_zone(Timetable::CreatedAt))
                    .col(timestamp_with_time_zone(Timetable::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Timetable::Table, Timetable::SchoolYearId)
                            .to(SchoolYear::Table, SchoolYear::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_timetable_school_year_valid_from")
                    .table(Timetable::Table)
                    .col(Timetable::SchoolYearId)
                    .col(Timetable::ValidFrom)
                    .unique()
                    .to_owned(),
            )
            .await?;

        // That a place in the grid is taken only once depends on the week
        // of the cycle and is checked by the endpoint.
        manager
            .create_table(
                Table::create()
                    .table(TimetableEntry::Table)
                    .col(pk_auto(TimetableEntry::Id))
                    .col(integer(TimetableEntry::TimetableId))
                    .col(integer(TimetableEntry::LearningGroupId))
                    .col(integer(TimetableEntry::Weekday))
                    .col(integer(TimetableEntry::Period))
                    .col(integer_null(TimetableEntry::CycleWeek))
                    .col(timestamp_with_time_zone(TimetableEntry::CreatedAt))
                    .col(timestamp_with_time_zone(TimetableEntry::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(TimetableEntry::Table, TimetableEntry::TimetableId)
                            .to(Timetable::Table, Timetable::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(TimetableEntry::Table, TimetableEntry::LearningGroupId)
                            .to(LearningGroup::Table, LearningGroup::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_timetable_entry_timetable_id")
                    .table(TimetableEntry::Table)
                    .col(TimetableEntry::TimetableId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_timetable_entry_learning_group_id")
                    .table(TimetableEntry::Table)
                    .col(TimetableEntry::LearningGroupId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(TimetableEntry::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Timetable::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Timetable {
    Table,
    Id,
    SchoolYearId,
    Name,
    ValidFrom,
    CycleLength,
    CycleAnchorDate,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum TimetableEntry {
    Table,
    Id,
    TimetableId,
    LearningGroupId,
    Weekday,
    Period,
    CycleWeek,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum SchoolYear {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum LearningGroup {
    Table,
    Id,
}
