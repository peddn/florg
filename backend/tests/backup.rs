//! The backup command (concept, P1, P2 and P3b).

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use chrono::{DateTime, Duration, Utc};
use common::{Browser, EMAIL, TestApp};
use florg::{backup, cli, db, entity::subject, mail::Mailer};
use sea_orm::{ActiveModelTrait, ConnectionTrait, Database, DatabaseConnection, EntityTrait, Set};

/// Directory for the copies, removed at the end of the test.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "florg-test-backup-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::remove_dir_all(&path).ok();
        Self(path)
    }

    /// Sorted names of all files.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn url(file: &Path) -> String {
    format!("sqlite://{}?mode=rwc", file.display())
}

fn at(day: i64) -> DateTime<Utc> {
    "2026-12-01T02:30:00Z".parse::<DateTime<Utc>>().unwrap() + Duration::days(day)
}

async fn add_subject(db: &DatabaseConnection, name: &str) {
    subject::ActiveModel {
        name: Set(name.to_owned()),
        short_name: Set(name.to_owned()),
        created_at: Set(at(0)),
        updated_at: Set(at(0)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
}

async fn subject_names(db: &DatabaseConnection) -> Vec<String> {
    let subjects = subject::Entity::find().all(db).await.unwrap();
    subjects.into_iter().map(|subject| subject.name).collect()
}

#[tokio::test]
async fn copy_of_a_running_instance_can_be_restored() {
    let app = TestApp::with_account().await;
    let dir = TempDir::new();
    add_subject(&app.db, "Technik").await;

    // The application keeps its connection open meanwhile.
    let summary = backup::run(&url(&app.db_file), &dir.0, 30, at(0))
        .await
        .unwrap();
    assert_eq!(summary.file, dir.0.join("florg-20261201-023000Z.db"));
    assert_eq!((summary.kept, summary.deleted), (1, 0));
    assert_eq!(dir.names(), ["florg-20261201-023000Z.db"]);
    add_subject(&app.db, "Werken").await;

    // Used as the database of an instance, the copy has the old state.
    let restored = db::connect(&url(&summary.file)).await.unwrap();
    assert_eq!(subject_names(&restored).await, ["Technik"]);
    assert_eq!(subject_names(&app.db).await, ["Technik", "Werken"]);
}

#[cfg(unix)]
#[tokio::test]
async fn copy_and_new_directory_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let app = TestApp::new().await;
    let dir = TempDir::new();

    let summary = backup::run(&url(&app.db_file), &dir.0, 30, at(0))
        .await
        .unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&summary.file), 0o600);
    assert_eq!(mode(&dir.0), 0o700);
}

#[tokio::test]
async fn database_keeps_its_content_and_old_schema() {
    let dir = TempDir::new();
    fs::create_dir_all(&dir.0).unwrap();
    // A database without any migration, like one before an update.
    let file = dir.0.join("old.db");
    let old = Database::connect(url(&file)).await.unwrap();
    old.execute_unprepared("CREATE TABLE marker (id INTEGER)")
        .await
        .unwrap();
    old.close().await.unwrap();
    let before = fs::read(&file).unwrap();

    let copies = TempDir::new();
    let summary = backup::run(&url(&file), &copies.0, 30, at(0))
        .await
        .unwrap();
    assert_eq!(fs::read(&file).unwrap(), before);

    let copy = Database::connect(url(&summary.file)).await.unwrap();
    copy.execute_unprepared("SELECT id FROM marker")
        .await
        .unwrap();
    assert!(subject::Entity::find().all(&copy).await.is_err());
}

#[tokio::test]
async fn only_the_newest_own_copies_are_kept() {
    let app = TestApp::new().await;
    let dir = TempDir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let foreign = [
        "florg-20200101-000000Z-behalten.db",
        "florg.db",
        "notiz.txt",
    ];
    for name in foreign {
        fs::write(dir.0.join(name), "x").unwrap();
    }
    // Left behind by an interrupted run, and one that may still be running.
    fs::write(dir.0.join("florg-20261130-023000Z.db.partial"), "x").unwrap();
    fs::write(dir.0.join("florg-20261205-022900Z.db.partial"), "x").unwrap();

    let mut deleted = Vec::new();
    for day in 0..5 {
        let summary = backup::run(&url(&app.db_file), &dir.0, 3, at(day))
            .await
            .unwrap();
        deleted.push(summary.deleted);
    }
    assert_eq!(deleted, [0, 0, 0, 1, 1]);
    assert_eq!(
        dir.names(),
        [
            foreign[0],
            "florg-20261203-023000Z.db",
            "florg-20261204-023000Z.db",
            "florg-20261205-022900Z.db.partial",
            "florg-20261205-023000Z.db",
            foreign[1],
            foreign[2],
        ]
    );
}

#[tokio::test]
async fn failed_run_keeps_the_existing_copies() {
    let app = TestApp::new().await;
    let dir = TempDir::new();
    backup::run(&url(&app.db_file), &dir.0, 1, at(0))
        .await
        .unwrap();
    let existing = dir.names();

    // A missing database is an error and is not created.
    let missing = dir.0.join("missing.db");
    assert!(backup::run(&url(&missing), &dir.0, 1, at(1)).await.is_err());
    // So is a damaged one.
    let damaged = TempDir::new();
    fs::create_dir_all(&damaged.0).unwrap();
    let file = damaged.0.join("damaged.db");
    let mut bytes = fs::read(&app.db_file).unwrap();
    let middle = bytes.len() / 2;
    bytes[4096..middle].fill(0xff);
    fs::write(&file, bytes).unwrap();
    assert!(backup::run(&url(&file), &dir.0, 1, at(1)).await.is_err());
    // A second run within the same second does not replace the first copy.
    assert!(
        backup::run(&url(&app.db_file), &dir.0, 1, at(0))
            .await
            .is_err()
    );

    assert_eq!(dir.names(), existing);
}

#[tokio::test]
async fn failure_is_mailed_to_the_account() {
    let app = TestApp::with_account().await;
    let mailer = Mailer::Capture(app.mails.clone());
    // As in the command: the database is only open for reading.
    let db = db::open_read_only(&url(&app.db_file)).await.unwrap();
    cli::mail_backup_failed(&db, &mailer, common::PUBLIC_URL)
        .await
        .unwrap();
    {
        let mails = app.mails.lock().unwrap();
        assert_eq!(mails.len(), 1);
        assert_eq!(mails[0].to, EMAIL);
        assert!(mails[0].body.contains(common::PUBLIC_URL));
    }

    // Without a mail server the command fails instead of only logging.
    assert!(
        cli::mail_backup_failed(&db, &Mailer::Log, common::PUBLIC_URL)
            .await
            .is_err()
    );
    // Signing in still works, the connection for the mail changed nothing.
    app.request_link(&mut Browser::default()).await;
}
