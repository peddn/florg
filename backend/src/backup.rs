//! Backup of the database (concept, P1 and P2).
//!
//! The copy is written with SQLite's `VACUUM INTO`, for which SeaORM offers
//! nothing. This is the only handwritten SQL outside of migrations and
//! connection setup.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, NaiveDateTime, TimeDelta, Utc};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};

use crate::db;

/// File name of a finished copy, in UTC so that names sort by time.
const NAME_FORMAT: &str = "florg-%Y%m%d-%H%M%SZ.db";
/// File name of a copy that is being written or was never finished.
const PARTIAL_FORMAT: &str = "florg-%Y%m%d-%H%M%SZ.db.partial";

/// What a run has done.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    /// The new copy.
    pub file: PathBuf,
    /// Number of copies in the directory after the run.
    pub kept: usize,
    /// Number of expired copies deleted by the run.
    pub deleted: usize,
}

/// Writes a verified copy of the database to `dir` and deletes all but the
/// newest `keep` copies. If anything fails before the new copy is complete,
/// the existing copies stay untouched.
pub async fn run(
    database_url: &str,
    dir: &Path,
    keep: usize,
    now: DateTime<Utc>,
) -> Result<Summary> {
    let source = db::open_read_only(database_url).await?;
    create_private_dir(dir)
        .with_context(|| format!("Das Verzeichnis {} lässt sich nicht anlegen", dir.display()))?;

    let file = dir.join(now.format(NAME_FORMAT).to_string());
    let partial = dir.join(now.format(PARTIAL_FORMAT).to_string());
    if file.exists() {
        bail!("Die Sicherung {} gibt es schon.", file.display());
    }
    // `VACUUM INTO` accepts an empty file and keeps its permissions, so the
    // copy is private from its first byte on.
    create_private_file(&partial)
        .with_context(|| format!("{} lässt sich nicht anlegen", partial.display()))?;

    let written = write_copy(&source, &partial, &file).await;
    source.close().await.ok();
    if let Err(error) = written {
        fs::remove_file(&partial).ok();
        return Err(error);
    }

    let (kept, deleted) = delete_expired(dir, keep, now).with_context(|| {
        format!(
            "Die Sicherung {} ist geschrieben, aber alte Sicherungen ließen sich nicht löschen",
            file.display()
        )
    })?;
    Ok(Summary {
        file,
        kept,
        deleted,
    })
}

/// Fills `partial`, verifies it and gives it its final name.
async fn write_copy(source: &DatabaseConnection, partial: &Path, file: &Path) -> Result<()> {
    let target = partial
        .to_str()
        .context("Der Pfad des Verzeichnisses enthält ungültige Zeichen")?;
    source
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "VACUUM INTO ?",
            [target.into()],
        ))
        .await
        .context("Die Datenbank ließ sich nicht kopieren")?;

    verify(partial).await?;

    // The copy must be on disk before older ones are deleted.
    fs::File::open(partial)
        .and_then(|copy| copy.sync_all())
        .and_then(|()| fs::rename(partial, file))
        .and_then(|()| sync_parent(file))
        .with_context(|| format!("{} ließ sich nicht abschließen", file.display()))
}

/// Checks the copy with SQLite's own integrity check.
async fn verify(copy: &Path) -> Result<()> {
    let db = db::open_file_read_only(copy).await?;
    let result = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA integrity_check",
        ))
        .await;
    db.close().await.ok();

    let messages = result
        .and_then(|rows| {
            rows.iter()
                .map(|row| row.try_get_by_index::<String>(0))
                .collect::<Result<Vec<_>, _>>()
        })
        .context("Die Kopie ließ sich nicht prüfen")?;
    if messages != ["ok"] {
        bail!("Die Kopie ist beschädigt: {}", messages.join("; "));
    }
    Ok(())
}

/// Deletes all but the newest `keep` copies, and what interrupted runs left
/// behind. Files with any other name are not touched. Returns the number of
/// copies kept and deleted.
fn delete_expired(dir: &Path, keep: usize, now: DateTime<Utc>) -> std::io::Result<(usize, usize)> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(time) = parse_name(name, NAME_FORMAT) {
            copies.push((time, entry.path()));
        } else if let Some(time) = parse_name(name, PARTIAL_FORMAT) {
            // A younger one may belong to a run that is still going on.
            if now.naive_utc() - time > TimeDelta::hours(1) {
                fs::remove_file(entry.path())?;
            }
        }
    }

    copies.sort();
    let expired = copies.len().saturating_sub(keep);
    for (_, path) in &copies[..expired] {
        fs::remove_file(path)?;
    }
    Ok((copies.len() - expired, expired))
}

/// The time in a file name, if florg itself would write exactly this name.
fn parse_name(name: &str, format: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(name, format)
        .ok()
        .filter(|time| time.format(format).to_string() == name)
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn create_private_file(path: &Path) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

/// Makes a rename durable. Only Unix can sync a directory.
fn sync_parent(file: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(parent) = file.parent() {
        fs::File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_own_names_are_recognised() {
        assert!(parse_name("florg-20261225-023000Z.db", NAME_FORMAT).is_some());
        assert!(parse_name("florg-20261225-023000Z.db.partial", PARTIAL_FORMAT).is_some());
        for name in [
            "florg.db",
            "florg-20261225-023000Z.db.partial",
            "florg-20261225-023000Z.db-journal",
            "florg-20261225-023000Z-alt.db",
            "florg-20261325-023000Z.db",
            "florg-2026125-023000Z.db",
            "alt-florg-20261225-023000Z.db",
        ] {
            assert_eq!(parse_name(name, NAME_FORMAT), None, "{name}");
        }
    }
}
