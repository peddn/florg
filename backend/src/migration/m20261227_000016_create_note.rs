//! Table for notes about students.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Note::Table)
                    .col(pk_auto(Note::Id))
                    .col(integer(Note::EnrollmentId))
                    .col(integer_null(Note::LessonRecordId))
                    .col(date(Note::Date))
                    .col(text(Note::Text))
                    .col(timestamp_with_time_zone(Note::CreatedAt))
                    .col(timestamp_with_time_zone(Note::UpdatedAt))
                    // Notes are never deleted along with something else
                    // unnoticed.
                    .foreign_key(
                        ForeignKey::create()
                            .from(Note::Table, Note::EnrollmentId)
                            .to(Enrollment::Table, Enrollment::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    // Without its record, a note only loses the block.
                    .foreign_key(
                        ForeignKey::create()
                            .from(Note::Table, Note::LessonRecordId)
                            .to(LessonRecord::Table, LessonRecord::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_note_enrollment_id")
                    .table(Note::Table)
                    .col(Note::EnrollmentId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_note_lesson_record_id")
                    .table(Note::Table)
                    .col(Note::LessonRecordId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Note::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Note {
    Table,
    Id,
    EnrollmentId,
    LessonRecordId,
    Date,
    Text,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Enrollment {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum LessonRecord {
    Table,
    Id,
}
