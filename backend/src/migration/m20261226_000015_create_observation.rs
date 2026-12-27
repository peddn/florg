//! Table for observations: stars of a student for a competency in a
//! recorded block.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Observations are never deleted along with something else
        // unnoticed, not even with their record.
        manager
            .create_table(
                Table::create()
                    .table(Observation::Table)
                    .col(pk_auto(Observation::Id))
                    .col(integer(Observation::LessonRecordId))
                    .col(integer(Observation::StudentId))
                    .col(integer(Observation::CompetencyId))
                    .col(integer(Observation::Stars))
                    .col(timestamp_with_time_zone(Observation::CreatedAt))
                    .col(timestamp_with_time_zone(Observation::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Observation::Table, Observation::LessonRecordId)
                            .to(LessonRecord::Table, LessonRecord::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Observation::Table, Observation::StudentId)
                            .to(Student::Table, Student::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Observation::Table, Observation::CompetencyId)
                            .to(Competency::Table, Competency::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_observation_unique")
                    .table(Observation::Table)
                    .col(Observation::LessonRecordId)
                    .col(Observation::StudentId)
                    .col(Observation::CompetencyId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_observation_student_id")
                    .table(Observation::Table)
                    .col(Observation::StudentId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_observation_competency_id")
                    .table(Observation::Table)
                    .col(Observation::CompetencyId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Observation::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Observation {
    Table,
    Id,
    LessonRecordId,
    StudentId,
    CompetencyId,
    Stars,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LessonRecord {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Student {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Competency {
    Table,
    Id,
}
