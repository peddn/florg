//! Command line: the server and the operating commands (rule L12).

use std::{num::NonZeroUsize, path::PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use sea_orm::{ActiveModelTrait, DatabaseConnection, IntoActiveModel, Set};

use crate::{
    auth, backup,
    config::Config,
    db, demo_data,
    entity::account,
    mail::{self, Delivery, Mailer},
};

#[derive(Parser)]
#[command(name = "florg", version, about = "Fachlehrer Organizer")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Startet den Server. Das ist auch die Vorgabe ohne Befehl.
    Serve,
    /// Verwaltet das Konto der Instanz.
    #[command(subcommand)]
    Account(AccountCommand),
    /// Prüft den Mailversand.
    #[command(subcommand)]
    Mail(MailCommand),
    /// Füllt eine leere Datenbank mit Beispieldaten. Für Entwicklung und Test.
    DemoData(DemoData),
    /// Schreibt im laufenden Betrieb eine geprüfte Kopie der Datenbank.
    Backup(Backup),
}

#[derive(Subcommand)]
pub enum AccountCommand {
    /// Legt das Konto an oder ändert dessen Adresse.
    Set(AccountSet),
}

#[derive(Args)]
pub struct AccountSet {
    /// Adresse, an die Anmeldelinks gehen.
    #[arg(long)]
    pub email: String,
    /// Name für Ausgaben.
    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Args)]
pub struct DemoData {
    /// Löscht vorher alle Fachdaten. Konto und Sitzungen bleiben erhalten.
    /// Gesperrt, solange der Mailversand eingerichtet ist.
    #[arg(long)]
    pub reset: bool,
}

#[derive(Args)]
pub struct Backup {
    /// Verzeichnis für die Sicherungen. Fehlt es, wird es angelegt.
    #[arg(long)]
    pub dir: PathBuf,
    /// So viele Sicherungen bleiben erhalten, die neue eingeschlossen.
    #[arg(long, default_value = "30")]
    pub keep: NonZeroUsize,
}

#[derive(Subcommand)]
pub enum MailCommand {
    /// Verschickt eine Testmail an die Adresse des Kontos.
    Test,
    /// Meldet dem Konto eine fehlgeschlagene Datensicherung. Für den Zeitplan
    /// des Servers.
    BackupFailed,
}

/// Creates the account or changes its address. Changing the address ends
/// all sessions and withdraws open login links.
pub async fn account_set(db: &DatabaseConnection, args: AccountSet) -> Result<()> {
    let email = args.email.trim().to_owned();
    if email.parse::<lettre::Address>().is_err() {
        bail!("\"{email}\" ist keine gültige E-Mail-Adresse.");
    }
    let now = db::now();

    match auth::find_account(db).await? {
        None => {
            account::ActiveModel {
                email: Set(email.clone()),
                display_name: Set(args.name),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(db)
            .await?;
            println!("Konto angelegt. Anmeldelinks gehen an {email}.");
        }
        Some(existing) => {
            let account_id = existing.id;
            let email_changed = existing.email != email;
            let mut account = existing.into_active_model();
            account.email = Set(email.clone());
            if args.name.is_some() {
                account.display_name = Set(args.name);
            }
            account.updated_at = Set(now);
            account.update(db).await?;

            if email_changed {
                auth::revoke_all(db, account_id).await?;
                println!(
                    "Adresse geändert. Anmeldelinks gehen jetzt an {email}. \
                     Alle Sitzungen wurden beendet."
                );
            } else {
                println!("Konto aktualisiert. Die Adresse {email} ist unverändert.");
            }
        }
    }
    Ok(())
}

/// Sends a test mail to the address of the account.
pub async fn mail_test(db: &DatabaseConnection, mailer: &Mailer) -> Result<()> {
    let (subject, body) = mail::test_mail();
    let email = mail_to_account(db, mailer, subject, &body)
        .await
        .context("Die Testmail konnte nicht verschickt werden")?;
    println!("Testmail an {email} verschickt.");
    Ok(())
}

/// Tells the account that a backup has failed (concept, P3b).
pub async fn mail_backup_failed(
    db: &DatabaseConnection,
    mailer: &Mailer,
    public_url: &str,
) -> Result<()> {
    let (subject, body) = mail::backup_failed_mail(public_url);
    let email = mail_to_account(db, mailer, subject, &body)
        .await
        .context("Die Fehlermail konnte nicht verschickt werden")?;
    println!("Fehlermail an {email} verschickt.");
    Ok(())
}

/// Sends a mail to the address of the account and returns the address.
async fn mail_to_account(
    db: &DatabaseConnection,
    mailer: &Mailer,
    subject: &str,
    body: &str,
) -> Result<String> {
    if mailer.delivery() == Delivery::Log {
        bail!(
            "Der Mailversand ist nicht eingerichtet. Setze die SMTP-Werte \
             (siehe backend/.env.example)."
        );
    }
    let account = auth::find_account(db).await?.context(
        "Es ist noch kein Konto angelegt. Lege es mit \"florg account set --email …\" an.",
    )?;
    mailer.send(&account.email, subject, body).await?;
    Ok(account.email)
}

/// Writes a copy of the database (concept, P1 and P2). Takes the connection
/// string because an open connection would already have applied migrations.
pub async fn backup(config: &Config, args: Backup) -> Result<()> {
    let keep = args.keep.get();
    let summary = backup::run(&config.database_url, &args.dir, keep, db::now()).await?;
    println!("Sicherung geschrieben: {}", summary.file.display());
    println!(
        "Vorhandene Sicherungen: {}, abgelaufene gelöscht: {}.",
        summary.kept, summary.deleted
    );
    Ok(())
}

/// Fills the database with example data (concept, E1 to E4).
pub async fn demo_data(db: &DatabaseConnection, config: &Config, args: DemoData) -> Result<()> {
    let today = chrono::Local::now().date_naive();
    let summary = demo_data::run(db, config.smtp.is_some(), args.reset, today).await?;

    if let Some(deleted) = summary.deleted {
        println!("Gelöscht: {deleted}.");
    }
    println!(
        "Beispieldaten für das Schuljahr {} angelegt: {}.",
        summary.school_year, summary.created
    );
    Ok(())
}
