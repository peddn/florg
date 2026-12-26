//! Database connection and schema setup.

use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, SubsecRound, Utc};
use sea_orm::sqlx::sqlite::SqliteConnectOptions;
use sea_orm::{ConnectOptions, Database, DatabaseConnection};
use sea_orm_migration::MigratorTrait;

use crate::migration::Migrator;

/// Opens the database, enables foreign keys and applies pending migrations.
pub async fn connect(database_url: &str) -> Result<DatabaseConnection> {
    // Both settings belong to a connection, so they are options for every
    // connection of the pool. SQLite does not enforce foreign keys unless
    // asked to (data model, D2), and without `secure_delete` deleted data
    // stays readable in the file (concept, P9).
    let mut options = ConnectOptions::new(database_url);
    options.map_sqlx_sqlite_opts(|sqlite| sqlite.foreign_keys(true).pragma("secure_delete", "ON"));
    let db = Database::connect(options)
        .await
        .with_context(|| format!("could not open database {database_url}"))?;

    Migrator::up(&db, None)
        .await
        .context("could not apply migrations")?;

    Ok(db)
}

/// Opens an existing database for reading only. Neither creates the file nor
/// applies migrations, so the database stays as it is (concept, P1).
pub async fn open_read_only(database_url: &str) -> Result<DatabaseConnection> {
    let mut options = ConnectOptions::new(database_url);
    options.map_sqlx_sqlite_opts(|sqlite| sqlite.create_if_missing(false).read_only(true));
    Database::connect(options)
        .await
        .with_context(|| format!("Die Datenbank {database_url} lässt sich nicht öffnen"))
}

/// Like [`open_read_only`], for a file path instead of a connection string.
pub async fn open_file_read_only(file: &Path) -> Result<DatabaseConnection> {
    let path = file.to_owned();
    let mut options = ConnectOptions::new("sqlite::memory:");
    options.map_sqlx_sqlite_opts(move |_| {
        SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(false)
            .read_only(true)
    });
    Database::connect(options)
        .await
        .with_context(|| format!("{} lässt sich nicht öffnen", file.display()))
}

/// The current time as stored in the database: UTC with second precision
/// (data model, D4).
pub fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(0)
}
