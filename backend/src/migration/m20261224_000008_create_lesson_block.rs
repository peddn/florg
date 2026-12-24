//! Table for lesson blocks: `lesson_block`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(LessonBlock::Table)
                    .col(pk_auto(LessonBlock::Id))
                    .col(integer(LessonBlock::LearningGroupId))
                    .col(date(LessonBlock::Date))
                    .col(integer(LessonBlock::FirstPeriod))
                    .col(integer(LessonBlock::Duration))
                    .col(string(LessonBlock::Status))
                    .col(string_null(LessonBlock::CancelReason))
                    .col(string(LessonBlock::Origin))
                    .col(timestamp_with_time_zone(LessonBlock::CreatedAt))
                    .col(timestamp_with_time_zone(LessonBlock::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(LessonBlock::Table, LessonBlock::LearningGroupId)
                            .to(LearningGroup::Table, LearningGroup::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_lesson_block_group_date_period")
                    .table(LessonBlock::Table)
                    .col(LessonBlock::LearningGroupId)
                    .col(LessonBlock::Date)
                    .col(LessonBlock::FirstPeriod)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LessonBlock::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum LessonBlock {
    Table,
    Id,
    LearningGroupId,
    Date,
    FirstPeriod,
    Duration,
    Status,
    CancelReason,
    Origin,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LearningGroup {
    Table,
    Id,
}
