//! End of the first term, and tables for report types and their phrases.

use chrono::{NaiveDate, Utc};
use sea_orm_migration::{prelude::*, schema::*};

use crate::calendar::suggested_first_term_end;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Nullable only in the schema, because a new column cannot be
        // mandatory without a fixed default. The application always sets it.
        manager
            .alter_table(
                Table::alter()
                    .table(SchoolYear::Table)
                    .add_column(date_null(SchoolYear::FirstTermEnd))
                    .to_owned(),
            )
            .await?;
        let db = manager.get_connection();
        let years = db
            .query_all(
                Query::select()
                    .columns([SchoolYear::Id, SchoolYear::StartDate, SchoolYear::EndDate])
                    .from(SchoolYear::Table),
            )
            .await?;
        for year in years {
            let id: i32 = year.try_get("", "id")?;
            let start: NaiveDate = year.try_get("", "start_date")?;
            let end: NaiveDate = year.try_get("", "end_date")?;
            db.execute(
                Query::update()
                    .table(SchoolYear::Table)
                    .value(
                        SchoolYear::FirstTermEnd,
                        suggested_first_term_end(start, end),
                    )
                    .and_where(Expr::col(SchoolYear::Id).eq(id)),
            )
            .await?;
        }

        manager
            .create_table(
                Table::create()
                    .table(ReportType::Table)
                    .col(pk_auto(ReportType::Id))
                    .col(string(ReportType::Name))
                    .col(string(ReportType::Period))
                    .col(integer(ReportType::SentenceCount))
                    .col(integer(ReportType::MinObservations))
                    .col(timestamp_with_time_zone(ReportType::CreatedAt))
                    .col(timestamp_with_time_zone(ReportType::UpdatedAt))
                    .to_owned(),
            )
            .await?;
        let now = Utc::now();
        for (name, period) in [
            ("Zwischenzeugnis", "first_term"),
            ("Jahreszeugnis", "school_year"),
        ] {
            db.execute(
                Query::insert()
                    .into_table(ReportType::Table)
                    .columns([
                        ReportType::Name,
                        ReportType::Period,
                        ReportType::SentenceCount,
                        ReportType::MinObservations,
                        ReportType::CreatedAt,
                        ReportType::UpdatedAt,
                    ])
                    .values_panic([
                        name.into(),
                        period.into(),
                        6.into(),
                        3.into(),
                        now.into(),
                        now.into(),
                    ]),
            )
            .await?;
        }

        manager
            .create_table(
                Table::create()
                    .table(Phrase::Table)
                    .col(pk_auto(Phrase::Id))
                    .col(integer(Phrase::ReportTypeId))
                    .col(integer(Phrase::SectionId))
                    .col(integer(Phrase::Level))
                    .col(text(Phrase::Text))
                    .col(timestamp_with_time_zone(Phrase::CreatedAt))
                    .col(timestamp_with_time_zone(Phrase::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Phrase::Table, Phrase::ReportTypeId)
                            .to(ReportType::Table, ReportType::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Phrase::Table, Phrase::SectionId)
                            .to(Section::Table, Section::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_phrase_report_type_id_section_id_level")
                    .table(Phrase::Table)
                    .col(Phrase::ReportTypeId)
                    .col(Phrase::SectionId)
                    .col(Phrase::Level)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_phrase_section_id")
                    .table(Phrase::Table)
                    .col(Phrase::SectionId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Phrase::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(ReportType::Table).to_owned())
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(SchoolYear::Table)
                    .drop_column(SchoolYear::FirstTermEnd)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum SchoolYear {
    Table,
    Id,
    StartDate,
    EndDate,
    FirstTermEnd,
}

#[derive(DeriveIden)]
enum ReportType {
    Table,
    Id,
    Name,
    Period,
    SentenceCount,
    MinObservations,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Phrase {
    Table,
    Id,
    ReportTypeId,
    SectionId,
    Level,
    Text,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Section {
    Table,
    Id,
}
