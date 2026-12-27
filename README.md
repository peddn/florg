# florg

florg ("Fachlehrer Organizer") unterstützt bayerische Fachlehrer bei Jahresplanung, Wochenplanung, Unterrichtsnachweis, Schülerbeobachtung, Zeugnisbemerkungen, Noten und Materialkosten.

Das Projekt ist im Aufbau. Bisher gibt es das Grundgerüst, die Anmeldung, Schuljahre mit Ferien und Feiertagen, die Listen der Fächer und Klassen, die Kataloge mit Kompetenzen aus mitgelieferten Lehrplänen, Dateien und eigenen, die Schüler je Schuljahr mit CSV-Import und Übernahme aus einem anderen Schuljahr, die Lerngruppen mit ihren Mitgliedern, den Stundenplan mit Unterrichtsblöcken und Stundenbudget sowie den Jahresplan je Lerngruppe mit Themenbereichen, Lerneinheiten, deren Terminen, Kompetenzen und Arbeitstechniken. Startseite ist die Wochenansicht mit allen Lerngruppen. Dort entstehen auch der Unterrichtsnachweis und die Bewertung der Schüler mit Sternen und Notizen zu ihnen. Zu jedem Schüler gibt es eine Übersicht aller Daten zum Drucken und Kopieren. Für die Zeugnisse lassen sich Zeugnisarten und Satzbausteine pflegen, als Datei austauschen und zu mitgelieferten Lehrplänen gleich mit importieren. Daraus und aus den Sternen schlägt florg je Schüler einen Zeugnistext vor, der sich bearbeiten und speichern lässt. Die Texte einer Lerngruppe lassen sich zusammen drucken und kopieren. Lerneinheiten lassen sich aus einer anderen Lerngruppe übernehmen und als Datei austauschen.

- Konzept und Regeln: [`docs/konzept.md`](docs/konzept.md)
- Datenmodell: [`docs/datenmodell.md`](docs/datenmodell.md)

## Aufbau

| Verzeichnis | Inhalt |
| --- | --- |
| `backend/` | Rust: axum, SeaORM, SQLite |
| `frontend/` | Vue 3 (JavaScript): Vite, Pinia, Vue Router, Tailwind CSS |
| `docs/` | Konzept und Datenmodell |

## Voraussetzungen

- Rust (stable) mit `cargo`
- Node.js 22 oder neuer mit `npm`

Unter Arch Linux: `sudo pacman -S rust nodejs npm`

## Entwicklung

Backend und Frontend laufen in zwei Terminals.

Terminal 1, Backend auf http://127.0.0.1:3000:

```sh
cd backend
cargo run
```

Beim ersten Start entsteht die Datenbank `backend/florg.db`.

Terminal 2, Frontend auf http://localhost:5173:

```sh
cd frontend
npm ci
npm run dev
```

`npm ci` installiert genau die Versionen aus `package-lock.json` und ändert die Datei nicht. Nach jedem `git pull` mit neuen Abhängigkeiten genügt ein erneutes `npm ci`.

Öffne http://localhost:5173. Anfragen an `/api` leitet der Entwicklungsserver an das Backend weiter.

### Konto anlegen und anmelden

Jede Instanz hat genau ein Konto. Lege es einmal an:

```sh
cd backend
cargo run -- account set --email du@example.org
```

Ohne eingerichteten Mailversand verschickt florg keine Mail. Der Anmeldelink steht dann im Terminal des Backends:

1. Gib auf der Anmeldeseite die Adresse des Kontos ein und tippe auf "Anmeldelink anfordern".
2. Kopiere den Link aus dem Terminal des Backends in denselben Browser.
3. Bestätige mit "Jetzt anmelden".

Der Link gilt 15 Minuten, nur einmal und nur in dem Browser, der ihn angefordert hat.

Die Anmeldeseite antwortet immer gleich, auch bei falscher Adresse. Kommt kein Link, steht der Grund im Terminal des Backends.

## Wie im Betrieb starten

Im Betrieb liefert das Backend das gebaute Frontend selbst aus. Es läuft also nur ein Programm.

```sh
cd frontend
npm ci
npm run build
cd ../backend
cargo run --release
```

Öffne http://127.0.0.1:3000. Damit die Anmeldelinks auf diese Adresse zeigen, setze vorher in `backend/.env` den Wert `FLORG_PUBLIC_URL=http://127.0.0.1:3000`.

Auf einem Server gehört ein Reverse-Proxy mit HTTPS vor florg. `FLORG_PUBLIC_URL` ist dann die HTTPS-Adresse.

## Befehle

Das Backend kennt neben dem Serverstart diese Befehle. In der Entwicklung stehen sie hinter `cargo run --`.

| Befehl | Wirkung |
| --- | --- |
| `florg` | Startet den Server |
| `florg account set --email <Adresse>` | Legt das Konto an oder ändert dessen Adresse. Eine Änderung beendet alle Sitzungen |
| `florg mail test` | Verschickt eine Testmail an die Adresse des Kontos |
| `florg mail backup-failed` | Meldet dem Konto per Mail eine fehlgeschlagene Sicherung. Den Aufruf übernimmt der Zeitplan des Servers |
| `florg backup --dir <Verzeichnis>` | Schreibt im laufenden Betrieb eine geprüfte Kopie der Datenbank. Mit `--keep <Zahl>` bleiben so viele Kopien erhalten, sonst 30 |
| `florg demo-data` | Füllt eine leere Datenbank mit Beispieldaten. Nur für Entwicklung und Test |

## Sichern und zurückspielen

Richte die Datensicherung ein und spiele sie einmal zurück, bevor echte Schülerdaten in florg stehen.

```sh
cd backend
cargo run -- backup --dir backups
```

- Der Befehl schreibt eine geprüfte Kopie wie `backups/florg-20261225-023000Z.db`. Die Zeit im Namen ist UTC. Das Backend darf dabei weiterlaufen.
- Er ändert die Datenbank nicht, auch nicht ihr Schema.
- Es bleiben die letzten 30 Kopien, ältere löscht er. Andere Dateien im Verzeichnis fasst er nicht an.
- Schlägt er fehl, bleiben alle vorhandenen Kopien liegen.
- Die Kopien sind nicht verschlüsselt, aber nur für ihren Besitzer lesbar.

### Auf dem Server einrichten

Jede Nacht schreibt der Server eine Kopie und überträgt sie mit [restic](https://restic.net) verschlüsselt auf ein zweites System. Schlägt etwas davon fehl, kommt eine Mail an die Adresse des Kontos.

Die Beispiele setzen das voraus. Passe Pfade und Namen an deinen Server an:

- florg läuft als systemd-Dienst `florg` unter dem Benutzer `florg`, das Programm liegt in `/usr/local/bin/florg`.
- Das Arbeitsverzeichnis ist `/var/lib/florg` und gehört dem Benutzer `florg`. Dort liegen `.env` und `florg.db`.
- Der Mailversand ist eingerichtet.
- Der Benutzer `florg` erreicht das zweite System per SSH-Schlüssel ohne Rückfrage.

**1. Zugang zum zweiten System.** Lege `/var/lib/florg/restic.env` an, lesbar nur für den Benutzer `florg`:

```sh
RESTIC_REPOSITORY=sftp:sicherung@backup.example.org:florg
RESTIC_PASSWORD_FILE=/var/lib/florg/restic-password
```

In `/var/lib/florg/restic-password` steht ein langes, zufälliges Passwort, ebenfalls nur für `florg` lesbar. **Bewahre das Passwort und die `.env` zusätzlich außerhalb des Servers auf.** Ohne das Passwort ist die Sicherung auf dem zweiten System wertlos, und die `.env` ist in keiner Sicherung enthalten.

**2. Skript.** Lege `/usr/local/bin/florg-backup` an und mache es ausführbar (`chmod 755`):

```sh
#!/bin/sh
set -eu
florg backup --dir backups
# Nur die neueste Kopie übertragen. So gilt auf beiden Systemen dieselbe Aufbewahrung.
latest=$(ls backups/florg-*.db | tail -n 1)
restic backup "$latest"
restic forget --group-by '' --keep-last 30 --prune
```

Das restic-Verzeichnis darf nur für florg benutzt werden, weil `forget` darin alles außer den letzten 30 Ständen löscht.

**3. Dienste und Zeitplan.** Lege drei Dateien in `/etc/systemd/system/` an.

`florg-backup.service`:

```ini
[Unit]
Description=Datensicherung von florg
Wants=network-online.target
After=network-online.target
OnFailure=florg-backup-failed.service

[Service]
Type=oneshot
User=florg
WorkingDirectory=/var/lib/florg
EnvironmentFile=/var/lib/florg/restic.env
ExecStart=/usr/local/bin/florg-backup
```

`florg-backup-failed.service`:

```ini
[Unit]
Description=Meldung über eine fehlgeschlagene Datensicherung von florg

[Service]
Type=oneshot
User=florg
WorkingDirectory=/var/lib/florg
ExecStart=/usr/local/bin/florg mail backup-failed
```

`florg-backup.timer`:

```ini
[Unit]
Description=Tägliche Datensicherung von florg

[Timer]
OnCalendar=*-*-* 02:30
Persistent=true

[Install]
WantedBy=timers.target
```

**4. Einschalten und prüfen.**

```sh
# Einmalig das restic-Verzeichnis auf dem zweiten System anlegen
sudo -u florg sh -c 'cd /var/lib/florg && set -a && . ./restic.env && restic init'

sudo systemctl daemon-reload
sudo systemctl enable --now florg-backup.timer

# Einmal sofort sichern, dann die Fehlermail ausprobieren
sudo systemctl start florg-backup.service
sudo systemctl start florg-backup-failed.service
```

**Vor jedem Update** sicherst du von Hand mit `sudo systemctl start florg-backup.service`. Wird dabei ein Fehler gemeldet, spiele das Update nicht ein.

**Einmal im Monat** siehst du nach, ob der Zeitplan noch läuft. Steht er still, kommt keine Mail, und gelöschte Daten bleiben länger als vorgesehen in den alten Kopien:

```sh
systemctl list-timers florg-backup.timer
sudo ls -l /var/lib/florg/backups
```

### Zurückspielen

Auf dem Server, mit dem Namen der gewünschten Kopie:

```sh
sudo systemctl stop florg

# Bisherige Datenbank beiseitelegen, samt florg.db-journal, falls vorhanden
sudo mkdir -m 700 /var/lib/florg/alt
sudo sh -c 'mv /var/lib/florg/florg.db* /var/lib/florg/alt/'

sudo install -o florg -g florg -m 600 \
  /var/lib/florg/backups/florg-20261225-023000Z.db /var/lib/florg/florg.db
sudo systemctl start florg
```

Danach:

1. Melde dich an und wähle auf der Seite "Konto" "Überall abmelden". Mit der Kopie sind auch alte Sitzungen zurückgekommen.
2. Wiederhole Löschungen, die nach dem Zeitpunkt der Kopie lagen.
3. Lösche das Verzeichnis `/var/lib/florg/alt`, wenn alles stimmt. Es enthält Schülerdaten.

Eine `florg.db-journal` der bisherigen Datenbank darf nicht neben der zurückgespielten Datei liegen bleiben. SQLite könnte sie auf die falsche Datei anwenden und diese beschädigen.

Eine Kopie von vor einem Update passt auch zur neuen Version, florg aktualisiert das Schema beim Start. Umgekehrt geht es nicht: Eine Kopie der neuen Version startet nicht mit einer älteren.

Fehlt die Kopie auf dem Server, holst du die neueste vom zweiten System. Sie liegt danach unter `restore/backups/`. `restic snapshots` zeigt alle Stände, statt `latest` geht auch deren Kennung.

```sh
sudo -u florg sh -c 'cd /var/lib/florg && set -a && . ./restic.env && restic restore latest --target restore'
```

Lösche das Verzeichnis `restore` nach dem Zurückspielen wieder.

## Beispieldaten

Zum Ausprobieren und Testen füllt ein Befehl die Datenbank mit Beispieldaten: das laufende Schuljahr, in den Sommerferien das nächste, mit Ferien und Feiertagen, vier Fächer, acht Klassen, der Startkatalog mit 60 Kompetenzen, drei eigene Kompetenzen, neun Arbeitstechniken, 140 Schüler mit erfundenen Namen und acht Lerngruppen, davon vier klassenübergreifend, sowie zwei Stundenpläne mit A/B-Wechsel und die Unterrichtsblöcke daraus. Ein Block ist geteilt, einer verschoben. Zwei Lerngruppen haben einen Jahresplan. Vergangene Blöcke haben einen Nachweis, bis auf die letzten vier, und in einigen fehlen Schüler. Zwei von drei Nachweisen mit Lerneinheit sind mit Sternen bewertet, dazu gibt es einige Notizen. Innerhalb eines Schuljahres erzeugt jeder Lauf dieselben Daten, nur die Zahl der Nachweise wächst mit dem Datum.

```sh
cd backend
cargo run -- demo-data
```

Enthält die Datenbank schon Fachdaten, bricht der Befehl ab. Mit `--reset` löscht er sie vorher:

```sh
cargo run -- demo-data --reset
```

- `--reset` löscht Schuljahre, unterrichtsfreie Zeiten, Fächer, Klassen, Schüler, Lerngruppen, Stundenpläne, Unterrichtsblöcke, Nachweise, Fehlzeiten und Bewertungen. Konto und Sitzungen bleiben erhalten, du bleibst also angemeldet.
- `--reset` ist gesperrt, solange SMTP-Werte gesetzt sind. Das schützt eine Instanz im Betrieb vor einem Versehen.
- Das Backend darf dabei weiterlaufen. Lade danach die Seite im Browser neu.
- Offene Anmeldelinks bleiben ebenfalls erhalten und zählen weiter zur Grenze von drei Links in 15 Minuten.

## Konfiguration

Das Backend liest Umgebungsvariablen, wahlweise aus `backend/.env`. Die Vorlage mit allen Werten ist [`backend/.env.example`](backend/.env.example).

Für den Mailversand setzt du die SMTP-Werte aus der Vorlage und prüfst sie mit `florg mail test`. Fehlen sie, schreibt florg den Anmeldelink ins Server-Protokoll. Unter systemd liest du es mit `journalctl`. Unvollständige SMTP-Werte verhindern den Start.

Das Protokoll zeigt Meldungen ab der Stufe `info`. Mit der Umgebungsvariable `RUST_LOG` lässt sich das ändern, zum Beispiel `RUST_LOG=debug`.

## Ferien und Feiertage

Beim Anlegen eines Schuljahres trägt florg Ferien und Feiertage ein.

- Feiertage werden berechnet (`backend/src/calendar.rs`).
- Ferien stehen in [`backend/data/school_holidays_bavaria.json`](backend/data/school_holidays_bavaria.json). Die Datei stammt aus der amtlichen Kalenderdatei des bayerischen Kultusministeriums und nennt Quelle und Abrufdatum. Sie reicht bis zum Schuljahr 2029/30 und wird in das Programm eingebaut.

Erscheint eine neue Ferienordnung, werden die neuen Schuljahre in dieser Datei ergänzt.

## Schüler als CSV importieren

Auf der Seite "Schüler" eines Schuljahres liest "CSV importieren" eine Liste ein, aus einer Datei oder als eingefügter Text.

```csv
Vorname;Nachname;Klasse;Anrede
Anna;Huber;7a;sie
Ben;Maier;7b;er
Kim;Lang;7b;
```

- Die erste Zeile nennt die Spalten. Pflicht ist nur `Vorname`. Die Reihenfolge ist frei, unbekannte Spalten werden übergangen.
- `Anrede` kennt "er", "sie" und leer (nur Vorname). Statt `Anrede` geht auch `Geschlecht` mit "m", "w" und "d". Gespeichert wird nur die Anrede.
- Trennzeichen ist Semikolon, Komma oder Tabulator. Dateien aus Excel funktionieren ebenso wie kopierte Zellen.
- Klassen, die es noch nicht gibt, werden angelegt.
- Vor dem Anlegen zeigt florg eine Vorschau. Schon vorhandene Schüler werden übersprungen. Solange eine Zeile fehlerhaft ist, wird nichts angelegt.

Die genauen Regeln stehen in [`docs/datenmodell.md`](docs/datenmodell.md), D-I1 bis D-I8.

## Prüfungen

Dieselben Prüfungen laufen bei jedem Pull Request automatisch.

```sh
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

```sh
cd frontend
npm run lint
npm run build
```
