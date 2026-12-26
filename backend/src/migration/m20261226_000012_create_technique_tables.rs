//! Tables for techniques: `technique`, `topic_area_technique`,
//! `learning_unit_technique`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Technique::Table)
                    .col(pk_auto(Technique::Id))
                    .col(string(Technique::Name))
                    .col(timestamp_with_time_zone(Technique::CreatedAt))
                    .col(timestamp_with_time_zone(Technique::UpdatedAt))
                    .to_owned(),
            )
            .await?;
        // An assignment goes with its owner, but keeps its technique from
        // being deleted (D-J10).
        manager
            .create_table(
                Table::create()
                    .table(TopicAreaTechnique::Table)
                    .col(pk_auto(TopicAreaTechnique::Id))
                    .col(integer(TopicAreaTechnique::TopicAreaId))
                    .col(integer(TopicAreaTechnique::TechniqueId))
                    .col(timestamp_with_time_zone(TopicAreaTechnique::CreatedAt))
                    .col(timestamp_with_time_zone(TopicAreaTechnique::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(TopicAreaTechnique::Table, TopicAreaTechnique::TopicAreaId)
                            .to(TopicArea::Table, TopicArea::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(TopicAreaTechnique::Table, TopicAreaTechnique::TechniqueId)
                            .to(Technique::Table, Technique::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_topic_area_technique_unique")
                    .table(TopicAreaTechnique::Table)
                    .col(TopicAreaTechnique::TopicAreaId)
                    .col(TopicAreaTechnique::TechniqueId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_topic_area_technique_technique_id")
                    .table(TopicAreaTechnique::Table)
                    .col(TopicAreaTechnique::TechniqueId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(LearningUnitTechnique::Table)
                    .col(pk_auto(LearningUnitTechnique::Id))
                    .col(integer(LearningUnitTechnique::LearningUnitId))
                    .col(integer(LearningUnitTechnique::TechniqueId))
                    .col(timestamp_with_time_zone(LearningUnitTechnique::CreatedAt))
                    .col(timestamp_with_time_zone(LearningUnitTechnique::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LearningUnitTechnique::Table,
                                LearningUnitTechnique::LearningUnitId,
                            )
                            .to(LearningUnit::Table, LearningUnit::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LearningUnitTechnique::Table,
                                LearningUnitTechnique::TechniqueId,
                            )
                            .to(Technique::Table, Technique::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_technique_unique")
                    .table(LearningUnitTechnique::Table)
                    .col(LearningUnitTechnique::LearningUnitId)
                    .col(LearningUnitTechnique::TechniqueId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_learning_unit_technique_technique_id")
                    .table(LearningUnitTechnique::Table)
                    .col(LearningUnitTechnique::TechniqueId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LearningUnitTechnique::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(TopicAreaTechnique::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Technique::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum TopicAreaTechnique {
    Table,
    Id,
    TopicAreaId,
    TechniqueId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LearningUnitTechnique {
    Table,
    Id,
    LearningUnitId,
    TechniqueId,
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
enum Technique {
    Table,
    Id,
    Name,
    CreatedAt,
    UpdatedAt,
}
