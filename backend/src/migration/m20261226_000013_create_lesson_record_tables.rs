//! Tables for lesson records: `lesson_record`, `lesson_record_technique`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // A record protects its block and its learning unit from being
        // deleted (W8).
        manager
            .create_table(
                Table::create()
                    .table(LessonRecord::Table)
                    .col(pk_auto(LessonRecord::Id))
                    .col(integer_uniq(LessonRecord::LessonBlockId))
                    .col(integer_null(LessonRecord::LearningUnitId))
                    .col(string_null(LessonRecord::Remark))
                    .col(timestamp_with_time_zone(LessonRecord::CreatedAt))
                    .col(timestamp_with_time_zone(LessonRecord::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(LessonRecord::Table, LessonRecord::LessonBlockId)
                            .to(LessonBlock::Table, LessonBlock::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(LessonRecord::Table, LessonRecord::LearningUnitId)
                            .to(LearningUnit::Table, LearningUnit::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_lesson_record_learning_unit_id")
                    .table(LessonRecord::Table)
                    .col(LessonRecord::LearningUnitId)
                    .to_owned(),
            )
            .await?;
        // An assignment goes with its record, but keeps its technique from
        // being deleted (D-J10).
        manager
            .create_table(
                Table::create()
                    .table(LessonRecordTechnique::Table)
                    .col(pk_auto(LessonRecordTechnique::Id))
                    .col(integer(LessonRecordTechnique::LessonRecordId))
                    .col(integer(LessonRecordTechnique::TechniqueId))
                    .col(timestamp_with_time_zone(LessonRecordTechnique::CreatedAt))
                    .col(timestamp_with_time_zone(LessonRecordTechnique::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LessonRecordTechnique::Table,
                                LessonRecordTechnique::LessonRecordId,
                            )
                            .to(LessonRecord::Table, LessonRecord::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(
                                LessonRecordTechnique::Table,
                                LessonRecordTechnique::TechniqueId,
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
                    .name("idx_lesson_record_technique_unique")
                    .table(LessonRecordTechnique::Table)
                    .col(LessonRecordTechnique::LessonRecordId)
                    .col(LessonRecordTechnique::TechniqueId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_lesson_record_technique_technique_id")
                    .table(LessonRecordTechnique::Table)
                    .col(LessonRecordTechnique::TechniqueId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LessonRecordTechnique::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(LessonRecord::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum LessonRecord {
    Table,
    Id,
    LessonBlockId,
    LearningUnitId,
    Remark,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LessonRecordTechnique {
    Table,
    Id,
    LessonRecordId,
    TechniqueId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LessonBlock {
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
}
