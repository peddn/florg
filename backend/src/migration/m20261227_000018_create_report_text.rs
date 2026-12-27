//! Table for the finished report texts of students.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Report texts are never deleted along with something else
        // unnoticed.
        manager
            .create_table(
                Table::create()
                    .table(ReportText::Table)
                    .col(pk_auto(ReportText::Id))
                    .col(integer(ReportText::EnrollmentId))
                    .col(integer(ReportText::SubjectId))
                    .col(integer(ReportText::ReportTypeId))
                    .col(text(ReportText::Text))
                    .col(timestamp_with_time_zone(ReportText::CreatedAt))
                    .col(timestamp_with_time_zone(ReportText::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(ReportText::Table, ReportText::EnrollmentId)
                            .to(Enrollment::Table, Enrollment::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(ReportText::Table, ReportText::SubjectId)
                            .to(Subject::Table, Subject::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(ReportText::Table, ReportText::ReportTypeId)
                            .to(ReportType::Table, ReportType::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_report_text_enrollment_id_subject_id_report_type_id")
                    .table(ReportText::Table)
                    .col(ReportText::EnrollmentId)
                    .col(ReportText::SubjectId)
                    .col(ReportText::ReportTypeId)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(ReportText::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum ReportText {
    Table,
    Id,
    EnrollmentId,
    SubjectId,
    ReportTypeId,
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
enum Subject {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum ReportType {
    Table,
    Id,
}
