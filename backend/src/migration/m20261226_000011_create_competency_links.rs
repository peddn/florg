//! Tables that assign competencies: `topic_area_competency`,
//! `learning_unit_competency`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // An assignment goes with its owner, but keeps its competency from
        // being deleted (D-K6).
        manager
            .create_table(
                Table::create()
                    .table(TopicAreaCompetency::Table)
                    .col(pk_auto(TopicAreaCompetency::Id))
                    .col(integer(TopicAreaCompetency::TopicAreaId))
                    .col(integer(TopicAreaCompetency::CompetencyId))
                    .col(timestamp_with_time_zone(TopicAreaCompetency::CreatedAt))
                    .col(timestamp_with_time_zone(TopicAreaCompetency::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(TopicAreaCompetency::Table, TopicAreaCompetency::TopicAreaId)
                            .to(TopicArea::Table, TopicArea::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                TopicAreaCompetency::Table,
                                TopicAreaCompetency::CompetencyId,
                            )
                            .to(Competency::Table, Competency::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_topic_area_competency_unique")
                    .table(TopicAreaCompetency::Table)
                    .col(TopicAreaCompetency::TopicAreaId)
                    .col(TopicAreaCompetency::CompetencyId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_topic_area_competency_competency_id")
                    .table(TopicAreaCompetency::Table)
                    .col(TopicAreaCompetency::CompetencyId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(LearningUnitCompetency::Table)
                    .col(pk_auto(LearningUnitCompetency::Id))
                    .col(integer(LearningUnitCompetency::LearningUnitId))
                    .col(integer(LearningUnitCompetency::CompetencyId))
                    .col(timestamp_with_time_zone(LearningUnitCompetency::CreatedAt))
                    .col(timestamp_with_time_zone(LearningUnitCompetency::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LearningUnitCompetency::Table,
                                LearningUnitCompetency::LearningUnitId,
                            )
                            .to(LearningUnit::Table, LearningUnit::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LearningUnitCompetency::Table,
                                LearningUnitCompetency::CompetencyId,
                            )
                            .to(Competency::Table, Competency::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_competency_unique")
                    .table(LearningUnitCompetency::Table)
                    .col(LearningUnitCompetency::LearningUnitId)
                    .col(LearningUnitCompetency::CompetencyId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_competency_competency_id")
                    .table(LearningUnitCompetency::Table)
                    .col(LearningUnitCompetency::CompetencyId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(LearningUnitCompetency::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(TopicAreaCompetency::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum TopicAreaCompetency {
    Table,
    Id,
    TopicAreaId,
    CompetencyId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LearningUnitCompetency {
    Table,
    Id,
    LearningUnitId,
    CompetencyId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum TopicArea {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum LearningUnit {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Competency {
    Table,
    Id,
}
