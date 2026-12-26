//! Tables for the annual plan: `topic_area`, `learning_unit`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(TopicArea::Table)
                    .col(pk_auto(TopicArea::Id))
                    .col(string(TopicArea::Name))
                    .col(timestamp_with_time_zone(TopicArea::CreatedAt))
                    .col(timestamp_with_time_zone(TopicArea::UpdatedAt))
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(LearningUnit::Table)
                    .col(pk_auto(LearningUnit::Id))
                    .col(integer(LearningUnit::LearningGroupId))
                    .col(integer(LearningUnit::TopicAreaId))
                    .col(string(LearningUnit::Name))
                    .col(string(LearningUnit::Kind))
                    .col(integer(LearningUnit::LessonQuota))
                    .col(text_null(LearningUnit::Description))
                    .col(integer(LearningUnit::Position))
                    .col(timestamp_with_time_zone(LearningUnit::CreatedAt))
                    .col(timestamp_with_time_zone(LearningUnit::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(LearningUnit::Table, LearningUnit::LearningGroupId)
                            .to(LearningGroup::Table, LearningGroup::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(LearningUnit::Table, LearningUnit::TopicAreaId)
                            .to(TopicArea::Table, TopicArea::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        // Not unique: two units swap their positions one after the other.
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_group_position")
                    .table(LearningUnit::Table)
                    .col(LearningUnit::LearningGroupId)
                    .col(LearningUnit::Position)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_topic_area_id")
                    .table(LearningUnit::Table)
                    .col(LearningUnit::TopicAreaId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LearningUnit::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(TopicArea::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum TopicArea {
    Table,
    Id,
    Name,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LearningUnit {
    Table,
    Id,
    LearningGroupId,
    TopicAreaId,
    Name,
    Kind,
    LessonQuota,
    Description,
    Position,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LearningGroup {
    Table,
    Id,
}
