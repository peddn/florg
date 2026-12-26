//! Table for absences: students who were missing in a recorded block.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // An absence goes with its record, but keeps its student from being
        // deleted unnoticed.
        manager
            .create_table(
                Table::create()
                    .table(Absence::Table)
                    .col(pk_auto(Absence::Id))
                    .col(integer(Absence::LessonRecordId))
                    .col(integer(Absence::StudentId))
                    .col(timestamp_with_time_zone(Absence::CreatedAt))
                    .col(timestamp_with_time_zone(Absence::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Absence::Table, Absence::LessonRecordId)
                            .to(LessonRecord::Table, LessonRecord::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Absence::Table, Absence::StudentId)
                            .to(Student::Table, Student::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_absence_unique")
                    .table(Absence::Table)
                    .col(Absence::LessonRecordId)
                    .col(Absence::StudentId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_absence_student_id")
                    .table(Absence::Table)
                    .col(Absence::StudentId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Absence::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Absence {
    Table,
    Id,
    LessonRecordId,
    StudentId,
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
