//! Tables for catalogs: `catalog`, `section`, `competency`.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Catalog::Table)
                    .col(pk_auto(Catalog::Id))
                    .col(string_uniq(Catalog::Key))
                    .col(string(Catalog::Title))
                    .col(string(Catalog::Version))
                    .col(text(Catalog::Source))
                    .col(timestamp_with_time_zone(Catalog::CreatedAt))
                    .col(timestamp_with_time_zone(Catalog::UpdatedAt))
                    .to_owned(),
            )
            .await?;

        // A catalog is deleted as a whole, so the rows below it go with it.
        manager
            .create_table(
                Table::create()
                    .table(Section::Table)
                    .col(pk_auto(Section::Id))
                    .col(integer(Section::CatalogId))
                    .col(integer_null(Section::ParentId))
                    .col(string(Section::Number))
                    .col(string(Section::Title))
                    .col(integer(Section::Position))
                    .col(timestamp_with_time_zone(Section::CreatedAt))
                    .col(timestamp_with_time_zone(Section::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Section::Table, Section::CatalogId)
                            .to(Catalog::Table, Catalog::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Section::Table, Section::ParentId)
                            .to(Section::Table, Section::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_section_catalog_number")
                    .table(Section::Table)
                    .col(Section::CatalogId)
                    .col(Section::Number)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_section_parent_id")
                    .table(Section::Table)
                    .col(Section::ParentId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(Competency::Table)
                    .col(pk_auto(Competency::Id))
                    .col(integer(Competency::SectionId))
                    .col(integer(Competency::Position))
                    .col(text(Competency::Text))
                    .col(timestamp_with_time_zone(Competency::CreatedAt))
                    .col(timestamp_with_time_zone(Competency::UpdatedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .from(Competency::Table, Competency::SectionId)
                            .to(Section::Table, Section::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_competency_section_position")
                    .table(Competency::Table)
                    .col(Competency::SectionId)
                    .col(Competency::Position)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Competency::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Section::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Catalog::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Catalog {
    Table,
    Id,
    Key,
    Title,
    Version,
    Source,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Section {
    Table,
    Id,
    CatalogId,
    ParentId,
    Number,
    Title,
    Position,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Competency {
    Table,
    Id,
    SectionId,
    Position,
    Text,
    CreatedAt,
    UpdatedAt,
}
