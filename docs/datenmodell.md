# florg – Datenmodell

Stand: 27.12.2026

Dieses Dokument leitet das Datenmodell aus `docs/konzept.md` ab. Teil 1 zeigt alle Objekte grob über alle sieben Stufen. Teil 2 legt Tabellen und Felder für Stufe 1 fest, Teil 3 für Stufe 2, Teil 4 für Stufe 3, Teil 5 für Stufe 4, Teil 6 für die Satzbausteine aus Stufe 5. Die Details der späteren Stufen entstehen jeweils vor deren Umsetzung.

Bezeichner folgen dem Glossar in `docs/konzept.md`, Abschnitt 2.

## Grundsätze

- D1: Die Datenbank ist SQLite. Der Zugriff läuft über SeaORM als Zwischenschicht, damit ein späterer Wechsel zu PostgreSQL möglich bleibt.
- D2: Das Schema nutzt nur, was beide Datenbanken können: keine SQLite-Sonderfunktionen, keine dynamische Typisierung, Fremdschlüssel sind eingeschaltet.
- D3: Jede Tabelle hat einen ganzzahligen Primärschlüssel `id`.
- D4: Ein Datum wird als ISO-Text `JJJJ-MM-TT` gespeichert, ein Zeitpunkt als ISO-Text in UTC. Beides lässt sich in PostgreSQL verlustfrei in `DATE` und `TIMESTAMPTZ` überführen.
- D5: Jede Tabelle hat `created_at` und `updated_at`. Sie sind in den Feldlisten unten nicht wiederholt.
- D6: Aufzählungswerte (z. B. Status) werden als englischer Text gespeichert und im Code als Enum geführt.
- D7: Schemaänderungen laufen ausschließlich über Migrationen.
- D8: Es gibt genau ein Konto je Instanz. Tabellen tragen deshalb keinen Besitzer.
- D9: Vollständig gelöscht wird nur je Schüler und je Schuljahr (`docs/konzept.md`, P6 und P7). Die Löschsperren in Teil 2 gelten nicht für diese beiden Wege. Jede Tabelle mit Schülerdaten außer `student` selbst hat deshalb einen eindeutigen Bezug zu Schüler und Schuljahr, direkt oder über einen Block oder eine Lerngruppe. Bei Notizen ist es die Zuordnung zum Schuljahr (`enrollment`). Zeugnistexte gehören ebenfalls zum Schuljahreseintrag, dazu zu Fach und Zeugnisart.
- D10: Der Befehl `florg backup` (`docs/konzept.md`, P1) nutzt eine Funktion von SQLite. Bei einem Wechsel zu PostgreSQL ersetzt ihn `pg_dump`.

## Teil 1: Gesamtmodell (grob)

```mermaid
erDiagram
    account ||--o{ login_token : fordert_an
    account ||--o{ session : hat
    school_year ||--o{ school_free_period : hat
    school_year ||--o{ learning_group : hat
    school_year ||--o{ timetable : hat
    subject ||--o{ learning_group : unterrichtet_in
    school_year ||--o{ enrollment : hat
    student ||--o{ enrollment : hat
    school_class ||--o{ enrollment : bezeichnet
    learning_group ||--o{ group_membership : enthaelt
    student ||--o{ group_membership : gehoert_zu
    timetable ||--o{ timetable_entry : besteht_aus
    learning_group ||--o{ timetable_entry : belegt
    learning_group ||--o{ lesson_block : hat

    catalog ||--o{ section : gliedert
    section ||--o{ section : enthaelt
    section ||--o{ competency : buendelt
    learning_group ||--o{ learning_unit : plant
    topic_area ||--o{ learning_unit : gliedert
    topic_area }o--o{ competency : schlaegt_vor
    topic_area }o--o{ technique : schlaegt_vor
    learning_unit }o--o{ technique : nutzt
    learning_unit }o--o{ competency : zielt_auf

    lesson_block ||--o| lesson_record : dokumentiert
    learning_unit ||--o{ lesson_record : gehalten_in
    lesson_record ||--o{ absence : verzeichnet
    student ||--o{ absence : fehlt
    lesson_record ||--o{ observation : liefert
    student ||--o{ observation : erhaelt
    competency ||--o{ observation : betrifft
    enrollment ||--o{ note : erhaelt

    report_type ||--o{ phrase : hat
    section ||--o{ phrase : hat
    student ||--o{ report_text : erhaelt
    report_type ||--o{ report_text : gilt_fuer

    assessment_type ||--o{ assessment : typisiert
    learning_group ||--o{ assessment : hat
    assessment ||--o| rubric : nutzt
    assessment ||--o{ assessment_result : ergibt
    student ||--o{ assessment_result : erhaelt

    material ||--o{ material_price : kostet
    learning_unit ||--o{ bill_of_materials_item : braucht
    material ||--o{ bill_of_materials_item : geht_ein
```

### Objekte je Stufe

| Stufe | Objekte | Dockt an |
| --- | --- | --- |
| 1 Zeitgerüst | `account`, `login_token`, `session`, `school_year`, `school_free_period`, `subject`, `school_class`, `student`, `enrollment`, `learning_group`, `group_membership`, `timetable`, `timetable_entry`, `lesson_block` | – |
| 2 Jahresplanung | `catalog`, `section`, `competency`, `topic_area`, `technique`, `learning_unit` sowie die Zuordnungen von Kompetenzen und Arbeitstechniken zu Themenbereich und Lerneinheit | `learning_group`, `lesson_block` |
| 3 Unterrichtsnachweis | `lesson_record`, `lesson_record_technique`, `absence` | `lesson_block`, `student` |
| 4 Beobachtung | `observation`, `note` | `lesson_record`, `lesson_block`, `student`, `enrollment`, `competency` |
| 5 Zeugnisbemerkungen | `report_type`, `phrase`, `report_text` | `section`, `student`, `learning_group` |
| 6 Noten | `assessment_type`, `assessment`, `grading_scale`, `rubric` mit Kriterien, `assessment_result` mit Kriterienpunkten, Zeugnisnote | `learning_group`, `learning_unit`, `student`, `report_type` |
| 7 Kosten | `material`, `material_price`, `bill_of_materials_item` | `learning_unit`, `school_year` |

### Andockpunkte, die Stufe 1 schon berücksichtigt

- `lesson_block` ist der Anker für Nachweis, Anwesenheit und Beobachtung (Regeln B1, W3). Deshalb bekommt jeder Block eine stabile `id` und wird nie einzeln gelöscht, sobald Daten an ihm hängen (Regel D-B4 unten). Er verschwindet dann nur mit seinem ganzen Schuljahr (D9).
- `learning_group` trägt später die Lerneinheiten und die Leistungsnachweise.
- `student` ist unabhängig vom Schuljahr, damit Beobachtungen über Jahre weiterlaufen (Z9, B10). Die Zugehörigkeit zu Klasse und Lerngruppe ist je Schuljahr eigens gespeichert.
- Welche Lerneinheit an einem Block dran ist, wird berechnet und nicht am Block gespeichert (J6, D-J1). `lesson_block` bekommt dafür kein Feld.

## Teil 2: Stufe 1 im Detail

### account

Das eine Konto der Instanz.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `email` | Text | ja | Adresse, an die Anmeldelinks gehen |
| `display_name` | Text | nein | Name für Ausgaben |

Es gibt kein Passwort. Die Anmeldung läuft nur über einen Link per E-Mail (siehe `docs/konzept.md`, Abschnitt 11, Regeln L1 bis L13).

### login_token

Ein angeforderter Anmeldelink.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `account_id` | Fremdschlüssel | ja | Konto |
| `token_hash` | Text | ja | Hash des Tokens, eindeutig. Das Token selbst wird nie gespeichert |
| `browser_binding_hash` | Text | ja | Hash eines Werts, der nur im anfordernden Browser liegt |
| `expires_at` | Zeitpunkt | ja | Ablauf, 15 Minuten nach Anforderung |
| `used_at` | Zeitpunkt | nein | Zeitpunkt der Einlösung. Gesetzt bedeutet: verbraucht |

Abgelaufene und verbrauchte Token werden regelmäßig gelöscht.

### session

Eine angemeldete Sitzung auf einem Gerät.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `account_id` | Fremdschlüssel | ja | Konto |
| `session_hash` | Text | ja | Hash der Sitzungskennung, eindeutig. Die Kennung selbst liegt nur im Cookie |
| `last_used_at` | Zeitpunkt | ja | Letzte Nutzung |
| `expires_at` | Zeitpunkt | ja | Ablauf, 30 Tage nach der letzten Nutzung |

"Abmelden" löscht die Sitzung des aktuellen Geräts, "Überall abmelden" alle Sitzungen des Kontos (Regel L9).

### school_year

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "2026/27", eindeutig |
| `start_date` | Datum | ja | Erster Schultag |
| `end_date` | Datum | ja | Letzter Schultag |
| `first_term_end` | Datum | ja | Letzter Tag des ersten Halbjahres (Z1b) |

Der erste Schultag liegt nicht nach dem letzten, und ein Schuljahr ist höchstens 400 Tage lang. Das Ende des ersten Halbjahres liegt im Schuljahr. Wird es nicht angegeben, setzt florg den Freitag der zweiten vollen Unterrichtswoche im Februar, also der zweiten Woche mit fünf Schultagen nach der Ferienordnung. Gibt es keine solche Woche, nimmt florg die Mitte des Schuljahres. Die Sommerferien gehören zu keinem Schuljahr: Sie liegen zwischen dem letzten Schultag des einen und dem ersten Schultag des nächsten.

### school_free_period

Ferien, Feiertage und andere unterrichtsfreie Tage. Ein einzelner Tag hat gleiches Start- und Enddatum.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `school_year_id` | Fremdschlüssel | ja | Schuljahr |
| `name` | Text | ja | z. B. "Weihnachtsferien" |
| `kind` | Text | ja | `holiday`, `public_holiday` oder `other` |
| `start_date` | Datum | ja | Erster freier Tag |
| `end_date` | Datum | ja | Letzter freier Tag |

Eine unterrichtsfreie Zeit liegt vollständig im Schuljahr, und ihr erster Tag liegt nicht nach dem letzten. Unterrichtsfreie Zeiten dürfen sich überschneiden, etwa ein Feiertag in den Ferien.

Ein Schuljahr wird immer vollständig gelöscht, mit allem, was daran hängt (D9): unterrichtsfreie Zeiten, Lerngruppen mit Mitgliedschaften, Lerneinheiten, Blöcken und Nachweisen, Stundenpläne mit Einträgen und Schuljahreseinträge. Schüler ohne weiteren Schuljahreseintrag werden mitgelöscht.

### subject

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "Berufs- und Lebensorientierung – Praxis" |
| `short_name` | Text | ja | z. B. "BLO-P", für enge Darstellungen wie den Stundenplan; höchstens 10 Zeichen |

Name und Kürzel sind jeweils eindeutig, ohne Rücksicht auf Groß- und Kleinschreibung. Ein Fach lässt sich nicht löschen, solange eine Lerngruppe es nutzt.

### school_class

Die Bezeichnung einer Klasse. Sie gilt über Schuljahre hinweg: Die "7a" wird einmal angelegt und jedes Jahr wieder verwendet. Welcher Schüler in welchem Schuljahr in welcher Klasse ist, steht im Schuljahreseintrag (`enrollment`).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "7a", eindeutig ohne Rücksicht auf Groß- und Kleinschreibung |

Eine Klasse lässt sich nicht löschen, solange ein Schuljahreseintrag sie nennt. Listen sortieren Klassen nach der Zahl am Anfang, dann nach dem Rest: "7a" steht vor "10a".

### student

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `first_name` | Text | ja | Vorname oder Kürzel |
| `last_name` | Text | nein | Nachname; leer bei Arbeit mit Kürzeln |
| `form_of_address` | Text | ja | `he`, `she` oder `name_only` (Regel S7) |

Ein Schüler entsteht immer zusammen mit einem Schuljahreseintrag. Vor- und Nachname sind jeweils höchstens 100 Zeichen lang. Listen sortieren Schüler nach Klasse, dann Nachname, dann Vorname; Schüler ohne Klasse stehen am Ende.

### enrollment

Ein Schüler in einem Schuljahr (Schuljahreseintrag), optional mit seiner Klasse.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `student_id` | Fremdschlüssel | ja | Schüler |
| `school_year_id` | Fremdschlüssel | ja | Schuljahr |
| `school_class_id` | Fremdschlüssel | nein | Klasse in diesem Schuljahr; leer bedeutet: ohne Klasse |

Ein Schüler hat je Schuljahr höchstens einen Schuljahreseintrag. Wird der letzte Schuljahreseintrag eines Schülers entfernt, wird auch der Schüler gelöscht. Mit einem Schuljahreseintrag enden die Mitgliedschaften des Schülers in den Lerngruppen dieses Schuljahres. Hängen in diesem Schuljahr schon Daten am Schüler, etwa Fehlzeiten, Beobachtungen oder Noten, lässt sich der Eintrag nicht entfernen, sondern nur der Schüler vollständig löschen (D9). Mitgliedschaften zählen nicht als solche Daten.

Regeln zum Schuljahreswechsel (Z9a):

- D-S1: Die Übernahme aus einem anderen Schuljahr legt je ausgewähltem Schüler nur einen neuen Schuljahreseintrag an. Der Schüler selbst bleibt derselbe.
- D-S2: Je Übernahme wird eine Klasse für alle ausgewählten Schüler angegeben oder "ohne Klasse". Für mehrere Klassen wird die Übernahme wiederholt.
- D-S3: Zur Auswahl stehen nur Schüler, die im neuen Schuljahr noch keinen Schuljahreseintrag haben. Hat ein ausgewählter Schüler inzwischen doch einen, wird er übergangen und seine Klasse bleibt, wie sie ist.
- D-S4: Mitgliedschaften in Lerngruppen werden nicht übernommen, weil Lerngruppen zu einem Schuljahr gehören.

### learning_group

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `school_year_id` | Fremdschlüssel | ja | Schuljahr |
| `subject_id` | Fremdschlüssel | ja | Fach |
| `name` | Text | ja | z. B. "7a/b Technik Gruppe 1", eindeutig je Schuljahr |

Der Name ist je Schuljahr eindeutig, ohne Rücksicht auf Groß- und Kleinschreibung. Listen sortieren Lerngruppen wie Klassen: nach der Zahl am Anfang, dann nach dem Rest. Wird eine Lerngruppe gelöscht, werden ihre Mitgliedschaften und Lerneinheiten mitgelöscht. Sobald Stundenpläne oder Unterrichtsblöcke an ihr hängen, lässt sie sich nicht mehr einzeln löschen, sondern nur mit ihrem Schuljahr (D9).

### group_membership

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `learning_group_id` | Fremdschlüssel | ja | Lerngruppe |
| `student_id` | Fremdschlüssel | ja | Schüler |
| `joined_on` | Datum | nein | Leer bedeutet: seit Schuljahresbeginn |
| `left_on` | Datum | nein | Leer bedeutet: bis Schuljahresende |

Ein Schüler kann in mehreren Lerngruppen sein. Die Datumsfelder decken Wechsel während des Schuljahres ab.

- Je Schüler und Lerngruppe kann es mehrere Mitgliedschaften geben, etwa wenn ein Schüler die Gruppe verlässt und später zurückkehrt. Ihre Zeiträume dürfen sich nicht überschneiden. Ein leeres `joined_on` zählt dabei als erster Schultag, ein leeres `left_on` als letzter.
- Mitglied kann nur werden, wer im Schuljahr der Lerngruppe einen Schuljahreseintrag hat. Eine Klasse braucht er nicht (Z8a).
- `joined_on` und `left_on` liegen im Schuljahr, und `joined_on` liegt nicht nach `left_on`.
- Wird ein Schüler aus einem Schuljahr entfernt, enden auch seine Mitgliedschaften in den Lerngruppen dieses Schuljahres.

### timetable

Ein Stundenplan gilt ab seinem Beginn, bis der nächste Stundenplan des Schuljahres beginnt oder das Schuljahr endet. Ändert sich der Plan während des Jahres, wird ein neuer Stundenplan angelegt, der den alten ablöst. Das Ende wird berechnet und nicht gespeichert.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `school_year_id` | Fremdschlüssel | ja | Schuljahr |
| `name` | Text | ja | z. B. "ab September" |
| `valid_from` | Datum | ja | Erster Tag der Gültigkeit, eindeutig je Schuljahr |
| `cycle_length` | Ganzzahl | ja | 1 = jede Woche gleich, 2 = Wechsel von A- und B-Woche |
| `cycle_anchor_date` | Datum | nein | Montag einer Schulwoche, die A-Woche ist. Pflicht bei `cycle_length` 2, sonst leer |

- `valid_from` liegt im Schuljahr. Die A-Woche ist eine Schulwoche (D-B1a) des Schuljahres. Sie darf vor `valid_from` liegen, damit der Wechsel über einen neuen Stundenplan hinweg weiterläuft. Der gespeicherte Montag selbst kann frei sein.
- Eine Änderung am Schuljahr oder an unterrichtsfreien Zeiten wird abgelehnt, wenn danach ein `valid_from` außerhalb des Schuljahres läge oder eine festgelegte A-Woche keine Schulwoche mehr wäre.
- Ein neuer Stundenplan kann die Stunden eines anderen Stundenplans desselben Schuljahres übernehmen. Danach sind beide unabhängig.
- `cycle_length` lässt sich nur auf 1 ändern, wenn kein Eintrag nur für A oder B gilt.
- Wird ein Stundenplan gelöscht, werden seine Einträge mitgelöscht. In seinem Zeitraum gilt dann der vorige Stundenplan weiter.

### timetable_entry

Eine einzelne Stunde im Wochenraster.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `timetable_id` | Fremdschlüssel | ja | Stundenplan |
| `learning_group_id` | Fremdschlüssel | ja | Lerngruppe |
| `weekday` | Ganzzahl | ja | 1 = Montag bis 5 = Freitag |
| `period` | Ganzzahl | ja | Nummer der Unterrichtsstunde am Tag, 1 bis 10. Eine Mittagspause hat eine eigene Nummer |
| `cycle_week` | Ganzzahl | nein | Leer = jede Woche, 1 = nur A-Woche, 2 = nur B-Woche |

Je Stundenplan, Wochentag, Stunde und Woche im Wechsel gibt es höchstens einen Eintrag. Ein Eintrag für jede Woche schließt Einträge für A oder B auf demselben Platz aus. Die Einträge eines Stundenplans werden immer gemeinsam gespeichert, damit der Abgleich der Blöcke (D-B3) keine Zwischenstände sieht.

### lesson_block

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `learning_group_id` | Fremdschlüssel | ja | Lerngruppe |
| `date` | Datum | ja | Unterrichtstag |
| `first_period` | Ganzzahl | ja | Erste Stunde des Blocks |
| `duration` | Ganzzahl | ja | Dauer in Unterrichtsstunden, mindestens 1 |
| `status` | Text | ja | `planned` oder `cancelled`. Ob der Block gehalten ist, sagt sein Nachweis (D-N3) |
| `cancel_reason` | Text | nein | Grund bei Ausfall |
| `origin` | Text | ja | `generated` (aus dem Stundenplan), `split` (von Hand geteilt) oder `manual` (von Hand angelegt) |

Je Lerngruppe, Datum und erster Stunde gibt es höchstens einen Block.

### Regeln zum Vorfüllen der unterrichtsfreien Zeiten

- D-F1: Beim Anlegen eines Schuljahres füllt florg `school_free_period` vor. Danach sind es normale Einträge, die geändert, gelöscht und ergänzt werden können.
- D-F2: Feiertage werden berechnet und nicht als Daten mitgeliefert. Sie haben ein festes Datum oder hängen am Osterdatum. Berechnet werden: Neujahr, Heilige Drei Könige, Karfreitag, Ostermontag, Tag der Arbeit, Christi Himmelfahrt, Pfingstmontag, Fronleichnam, Tag der Deutschen Einheit, Allerheiligen, Buß- und Bettag, 1. und 2. Weihnachtstag. Der Buß- und Bettag ist der Mittwoch vor dem 23. November und an bayerischen Schulen unterrichtsfrei.
- D-F2a: Eingetragen werden alle berechneten Feiertage, die im Schuljahr liegen, der Vollständigkeit halber auch solche am Wochenende oder in den Ferien.
- D-F3: Ferien kommen aus der Datendatei `backend/data/school_holidays_bavaria.json`. Sie wird aus der amtlichen Kalenderdatei des Kultusministeriums erzeugt und nennt Quelle und Abrufdatum. Die aktuelle Ferienordnung reicht bis zum Schuljahr 2029/30.
- D-F3a: Die Datendatei ist JSON und wird in das Programm eingebaut. Je Schuljahr enthält sie den Namen, den ersten und den letzten Schultag sowie die Ferien mit Name, erstem und letztem Tag. Der Buß- und Bettag steht nicht darin, weil er berechnet wird (D-F2).
- D-F3b: Die Schuljahre der Datendatei dienen beim Anlegen als Vorlage für Name, ersten und letzten Schultag. Eingetragen werden alle Ferien der Datendatei, die vollständig im angelegten Schuljahr liegen.
- D-F4: Fehlt ein Schuljahr in der Datendatei, werden die Ferien von Hand eingetragen. Schulinterne freie Tage werden immer von Hand eingetragen.
- D-F5: Mariä Himmelfahrt und das Augsburger Friedensfest gelten nur regional. Beide liegen in den Sommerferien und werden deshalb nicht gesondert behandelt.
- D-F6: Ein Schultag ist ein Tag von Montag bis Freitag im Schuljahr, der in keiner unterrichtsfreien Zeit liegt (Regel Z1).

### Regeln zum CSV-Import der Schüler

- D-I1: Der Import gilt für ein Schuljahr. Er legt je Zeile einen Schüler mit Schuljahreseintrag an.
- D-I2: Die erste Zeile nennt die Spalten. Ihre Reihenfolge ist frei, Groß- und Kleinschreibung spielen keine Rolle. Bekannt sind `Vorname` (Pflicht), `Nachname`, `Klasse`, `Anrede` und `Geschlecht`. Andere Spalten werden übergangen und in der Vorschau genannt.
- D-I3: Trennzeichen ist Semikolon, Komma oder Tabulator. florg erkennt es an der ersten Zeile. Werte dürfen in Anführungszeichen stehen.
- D-I4: `Anrede` kennt "er", "sie" und leer oder "nur Vorname". `Geschlecht` kennt "m", "w" und "d" sowie die ausgeschriebenen Wörter; "d" und leer ergeben "nur Vorname". Sind beide Spalten gefüllt, gilt `Anrede`. Gespeichert wird immer nur die Anrede (Z8b).
- D-I5: Eine Klasse, die es noch nicht gibt, wird angelegt. Die Vorschau nennt sie vorher.
- D-I6: Gibt es im Schuljahr schon einen Schüler mit gleichem Vornamen, gleichem Nachnamen und gleicher Klasse, wird die Zeile übersprungen. Dasselbe gilt für eine wiederholte Zeile in der Datei. Groß- und Kleinschreibung spielen dabei keine Rolle.
- D-I6a: Gibt es zu einer neuen Zeile schon einen Schüler mit gleichem Vor- und Nachnamen, weist die Vorschau darauf hin und nennt Schuljahr und Klasse. Das gilt in zwei Fällen: Der Schüler ist im selben Schuljahr in einer anderen Klasse, oder er ist nur in einem anderen Schuljahr. Die Zeile bleibt "neu". florg verknüpft nie von selbst, weil bei Namensgleichheit sonst zwei Historien vermischt würden. Ist es derselbe Schüler, ist der richtige Weg im ersten Fall, seine Klasse zu ändern, und im zweiten die Übernahme (D-S1).
- D-I7: Vor dem Anlegen zeigt florg eine Vorschau mit dem Ergebnis je Zeile: neu, schon vorhanden oder fehlerhaft. Hat eine Zeile einen Fehler, wird nichts angelegt.
- D-I8: Eine Datei hat höchstens 1000 Zeilen. Gelesen wird sie im Backend mit einer etablierten Bibliothek.

### Regeln zur Erzeugung der Blöcke

- D-B1: Für jeden Schultag eines Schuljahres, der in keiner unterrichtsfreien Zeit liegt, erzeugt florg aus dem an diesem Tag gültigen Stundenplan die Blöcke (Regel Z3).
- D-B1a: Eine Schulwoche ist eine Kalenderwoche von Montag bis Freitag mit mindestens einem Schultag, auch wenn es nur einer oder zwei sind. Wochen, die ganz in unterrichtsfreie Zeiten fallen, sind keine Schulwochen.
- D-B1b: Bei einem Stundenplan mit A/B-Wechsel zählen nur Schulwochen. Die Schulwoche des Ankerdatums ist eine A-Woche, die nächste Schulwoche eine B-Woche, dann wieder A. Ferien unterbrechen die Zählung, verschieben sie aber nicht: Nach den Ferien folgt die Woche, die vorher nicht dran war.
- D-B2: Aufeinanderfolgende Stunden derselben Lerngruppe am selben Tag ergeben einen Block mit entsprechender Dauer (Z4).
- D-B3: Ändern sich Stundenplan, unterrichtsfreie Zeiten oder der erste oder letzte Schultag, gleicht florg die Blöcke im ganzen Schuljahr ab, auch rückwirkend. Geändert oder gelöscht werden nur unberührte Blöcke: Status `planned`, Ursprung `generated` und ohne Nachweis. Passt ein unberührter Block weiterhin, bleibt er mit seiner `id` bestehen. Er passt, wenn Lerngruppe, Tag und erste Stunde gleich sind; seine Dauer wird angepasst.
- D-B3a: Blöcke, die nach D-B4 bestehen bleiben, belegen ihre Stunden. Für diese Stunden erzeugt florg bei derselben Lerngruppe am selben Tag nichts neu. Die übrigen Stunden werden nach D-B2 zu Blöcken zusammengefasst.
- D-B3b: Einen Sonderfall für den ersten Stundenplan gibt es nicht: Wird er mitten im Jahr angelegt, entstehen auch die vergangenen Blöcke ab `valid_from`. Für einen Planwechsel wird ein neuer Stundenplan angelegt, statt den laufenden zu ändern. Sonst ändern sich auch vergangene Blöcke ohne Nachweis.
- D-B4: Blöcke mit Status `cancelled`, Blöcke mit Ursprung `split` oder `manual` und Blöcke mit Nachweis werden beim Abgleich nie geändert oder gelöscht. florg zeigt einen Hinweis in drei Fällen: Ein geteilter Block passt nicht mehr zum Stundenplan, ein nicht ausgefallener Block liegt an einem unterrichtsfreien Tag, oder zwei nicht ausgefallene Blöcke verschiedener Lerngruppen liegen in derselben Stunde. Die Hinweise stehen am Block, ihre Zahl in der Liste der Lerngruppen.
- D-B4a: Eine Änderung am ersten oder letzten Schultag wird abgelehnt, wenn danach ein Block nach D-B4 außerhalb des Schuljahres läge.
- D-B5: Teilen eines Blocks (Z5) verkürzt den bestehenden Block und legt für den Rest einen neuen an. Beide erhalten den Ursprung `split`. Die Teile eines von Hand angelegten Blocks behalten `manual`. Teilen lassen sich nur Blöcke mit Status `planned`.
- D-B5a: Blöcke lassen sich von Hand teilen, als Ausfall markieren und anlegen, aber nicht löschen oder verschieben (Z5a). Ein gelöschter oder verschobener Block käme beim nächsten Abgleich zurück. Von Hand angelegt wird ein Block nur in Stunden, in denen kein nicht ausgefallener Block liegt, auch nicht der einer anderen Lerngruppe. Liegt dort ein ausgefallener Block derselben Lerngruppe, wird stattdessen dessen Ausfall zurückgenommen. Das ist nur möglich, wenn in seinen Stunden inzwischen kein anderer Block liegt; danach gleicht florg die Blöcke ab (D-B3).
- D-B5b: "Tag zurücksetzen" (Z5c) löscht für eine Lerngruppe an einem Tag alle Blöcke, die keinen Nachweis haben, und erzeugt den Tag nach D-B1 bis D-B3a neu. Das ist die einzige Ausnahme von D-B5a.
- D-B6: Das Stundenbudget einer Lerngruppe ist die Summe von `duration` über alle Blöcke, deren Status nicht `cancelled` ist (Z7), ohne Blöcke mit einem Nachweis ohne Lerneinheit (D-N7). Es wird berechnet und nicht gespeichert.

## Bewusst weggelassen in Stufe 1

- **Klasse je Schuljahr als eigenes Objekt und Jahrgangsstufe.** Die Klasse ist eine Bezeichnung (Z8a). Welche Kompetenzen vorkommen, hängt an den Lerneinheiten (J4). Braucht eine Klasse später Angaben je Schuljahr, kommt eine Tabelle mit Schuljahr und Klasse dazu, ohne bestehende Daten zu ändern.
- **Geschlecht.** Gespeichert wird die Anrede (Z8b).
- **Schule als eigenes Objekt.** Eine Instanz bildet eine Schule ab. Wer an mehreren Schulen unterrichtet, betreibt mehrere Instanzen.
- **Gerätebezeichnung an der Sitzung.** "Überall abmelden" genügt.
- **Uhrzeiten der Stunden.** Stunden sind nummeriert. Uhrzeiten können später als eigene kleine Tabelle dazukommen, ohne bestehende Tabellen zu ändern.
- **Samstage.** Nicht vorgesehen.
- **Wechsel mit mehr als zwei Wochen.** `cycle_length` lässt nur 1 und 2 zu.
- **Passwörter.** Es gibt keine, also auch kein Zurücksetzen.
- **SMTP-Zugangsdaten.** Sie stehen in der Konfiguration auf dem Server und nicht in der Datenbank.

## Teil 3: Stufe 2 im Detail

### catalog

Ein importierter Lehrplan in einer bestimmten Fassung.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `key` | Text | ja | Feste Kennung aus der Datei, eindeutig. Teil der ID jeder Kompetenz (K3) |
| `title` | Text | ja | z. B. "Berufs- und Lebensorientierung – Praxis 7–9" |
| `version` | Text | ja | Fassung mit Gültigkeit, z. B. "gültig ab Schuljahr 2026/27" |
| `source` | Text | ja | Quellenangabe |

### section

Ein Abschnitt im Katalog. Abschnitte bilden einen Baum beliebiger Tiefe (K1).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `catalog_id` | Fremdschlüssel | ja | Katalog |
| `parent_id` | Fremdschlüssel | nein | Übergeordneter Abschnitt; leer bei der obersten Ebene |
| `number` | Text | ja | z. B. "1.5.2", eindeutig je Katalog |
| `title` | Text | ja | z. B. "Arbeiten" |
| `position` | Ganzzahl | ja | Reihenfolge unter demselben übergeordneten Abschnitt, ab 1 |

### competency

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `section_id` | Fremdschlüssel | ja | Abschnitt |
| `position` | Ganzzahl | ja | Reihenfolge im Abschnitt, ab 1, eindeutig je Abschnitt |
| `text` | Text | ja | Kompetenzerwartung im Wortlaut des Lehrplans |

Die feste ID einer Kompetenz (K3) besteht aus `catalog.key`, `section.number` und `competency.position`. Sie dient dem Austausch als Datei. Der Text ist nicht eindeutig.

### Regeln zum Import von Katalogen

- D-K1: Eine Datei enthält genau einen Katalog als JSON: `format` ("florg-catalog"), `format_version` (1), `key`, `title`, `version`, `source` und `sections`. Ein Abschnitt hat `number`, `title` und optional `sections` und `competencies`. Kompetenzen sind Texte. Ihre Reihenfolge ergibt die Position. Unbekannte Felder sind ein Fehler.
- D-K2: Vor dem Import zeigt florg eine Vorschau mit dem Baum und allen Fehlern. Hat die Datei einen Fehler, wird nichts angelegt.
- D-K3: Ein Fehler ist: ein leerer oder zu langer Text, eine doppelte Abschnittsnummer, ein Abschnitt ohne Unterabschnitte und Kompetenzen, oder ein Katalog, dessen `key` es schon gibt.
- D-K4: Eine Datei ist höchstens 1 MB groß.
- D-K5: Ein importierter Katalog lässt sich nicht ändern, auch nicht durch einen zweiten Import (K8).
- D-K6: Ein Katalog lässt sich nur löschen, solange keine seiner Kompetenzen in einem Themenbereich oder einer Lerneinheit steht oder bewertet ist (D-O7).
- D-K10: Mitgelieferte Lehrpläne (K8) sind in das Programm eingebaute Dateien im selben Format. Sie durchlaufen dieselbe Vorschau und dieselben Prüfungen. `key`, Abschnittsnummern und Reihenfolge einer mitgelieferten Datei ändern sich nie; eine neue Fassung bekommt einen neuen `key`.

### Regeln zu eigenen Kompetenzen

- D-K7: Eigene Abschnitte und Kompetenzen (K7) liegen in denselben Tabellen, in genau einem Katalog mit dem festen `key` "own". Er entsteht mit dem ersten eigenen Abschnitt. Eine Datei mit diesem `key` wird nicht importiert. Nur dieser Katalog lässt sich ändern.
- D-K8: Eigene Abschnitte haben keine Unterabschnitte. florg nummeriert sie fortlaufend als "E1", "E2" und so weiter. Die Nummer bleibt beim Umbenennen und beim Löschen anderer Abschnitte gleich. Der Titel ist eindeutig ohne Rücksicht auf Groß- und Kleinschreibung.
- D-K9: Eine eigene Kompetenz lässt sich nur löschen, solange kein Themenbereich und keine Lerneinheit sie nutzt und sie nirgends bewertet ist. Ein Abschnitt wird mit seinen Kompetenzen gelöscht, wenn das für alle gilt.

### topic_area

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "Holz", eindeutig ohne Rücksicht auf Groß- und Kleinschreibung |

Ein Themenbereich gehört zu keinem Schuljahr. Er lässt sich nicht löschen, solange eine Lerneinheit ihn nutzt.

### technique

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "Sägen", eindeutig ohne Rücksicht auf Groß- und Kleinschreibung |

- D-J10: Eine Arbeitstechnik gehört zu keinem Schuljahr. Sie lässt sich nur löschen, solange kein Themenbereich, keine Lerneinheit und kein Nachweis sie nutzt. Ein neuer Name gilt überall, wo sie zugeordnet ist.

### learning_unit

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `learning_group_id` | Fremdschlüssel | ja | Lerngruppe |
| `topic_area_id` | Fremdschlüssel | ja | Themenbereich |
| `name` | Text | ja | z. B. "Schlüsselbrett" |
| `kind` | Text | ja | `workpiece`, `course` oder `focus_topic` (J3) |
| `lesson_quota` | Ganzzahl | ja | Stundenkontingent, mindestens 1 |
| `description` | Text | nein | Freie Beschreibung, z. B. das Material (K9) |
| `position` | Ganzzahl | ja | Reihenfolge im Jahresplan der Lerngruppe. Lücken sind erlaubt |

Eine neue Lerneinheit steht am Ende. Verschoben wird sie um einen Platz nach oben oder unten.

Beim Übernehmen aus einer anderen Lerngruppe (J7) entstehen neue Lerneinheiten mit Name, Themenbereich, Art, Stundenkontingent, Beschreibung, Kompetenzen und Arbeitstechniken. Sie stehen in der Reihenfolge des Originals am Ende. Original und Kopie sind danach unabhängig. Gleiche Namen sind erlaubt; florg weist vor dem Übernehmen darauf hin.

Mit ihrem Schuljahr werden auch die Lerneinheiten gelöscht (D9).

### Zuordnungen von Kompetenzen und Arbeitstechniken

Vier Tabellen mit je zwei Fremdschlüsseln. Jedes Paar gibt es höchstens einmal. Eine Zuordnung wird mit ihrem Themenbereich oder ihrer Lerneinheit gelöscht.

| Tabelle | Verbindet mit | Bedeutung |
| --- | --- | --- |
| `topic_area_competency` | `topic_area` | Vorauswahl für neue Lerneinheiten (J4) |
| `learning_unit_competency` | `learning_unit` | Kompetenzen der Lerneinheit (J4) |
| `topic_area_technique` | `topic_area` | Vorauswahl für neue Lerneinheiten (J9) |
| `learning_unit_technique` | `learning_unit` | Arbeitstechniken der Lerneinheit (J9) |

### Regeln zur Verteilung der Lerneinheiten

- D-J1: Die Verteilung auf Blöcke wird bei jeder Abfrage berechnet und nicht gespeichert (J6). Eine Lerneinheit zählt deshalb nicht als "Daten" im Sinne von D-B3 und schützt keinen Block vor dem Abgleich.
- D-J2: Die Stunden aller nicht ausgefallenen Blöcke einer Lerngruppe werden nach Datum und Stunde fortlaufend gezählt, ebenso die Kontingente der Lerneinheiten in ihrer Reihenfolge. Ein Block gehört zu der Lerneinheit, in deren Kontingent seine erste Stunde fällt. So verschieben sich Rundungen nicht von Lerneinheit zu Lerneinheit.
- D-J3: florg zeigt bei einer Lerneinheit einen Hinweis in zwei Fällen: Ihre Stunden passen nicht mehr oder nur teilweise ins Schuljahr, oder sie bekommt keinen Block, weil ihr Kontingent ganz innerhalb eines Blocks liegt. Solange die Lerngruppe keine Stunden hat, entfallen die Hinweise.
- D-J4: Blöcke nach der letzten Lerneinheit sind unverplant. florg kennzeichnet sie, sobald die Lerngruppe Lerneinheiten hat.

### Regeln zum Austausch von Lerneinheiten als Datei

- D-J5: Die Datei ist JSON: `format` ("florg-learning-units"), `format_version` (1), `catalogs` und `learning_units`. Unbekannte Felder sind ein Fehler. Eine Datei ist höchstens 1 MB groß.
- D-J6: `catalogs` nennt `key`, `title` und `version` jedes Lehrplans, aus dem Kompetenzen kommen, damit florg einen fehlenden benennen kann. Die Kompetenzen des Lehrplans selbst stehen nicht darin.
- D-J7: Eine Lerneinheit hat `name`, `topic_area` (Name), `kind`, `lesson_quota`, `description`, `techniques` (Namen), `competencies` und `own_competencies`. `techniques` darf fehlen, damit ältere Dateien lesbar bleiben. Eine Kompetenz eines Lehrplans steht mit `catalog`, `section`, `position` (K3) und `text`, eine eigene mit `section` (Titel) und `text`.
- D-J8: Beim Import erkennt florg Themenbereiche, Arbeitstechniken und eigene Abschnitte am Namen ohne Rücksicht auf Groß- und Kleinschreibung, eigene Kompetenzen am genauen Text in ihrem Abschnitt. Was fehlt, wird angelegt, ein Themenbereich ohne hinterlegte Kompetenzen. Eine Kompetenz eines Lehrplans wird nur zugeordnet, wenn feste ID und Text übereinstimmen, sonst entfällt sie.
- D-J9: Vor dem Import zeigt florg eine Vorschau. Verletzt eine Lerneinheit der Datei eine Regel, wird nichts importiert. Die gewählten Lerneinheiten kommen in der Reihenfolge der Datei ans Ende. Gleiche Namen sind erlaubt; florg weist darauf hin.

## Teil 4: Stufe 3 im Detail

### lesson_record

Der Nachweis eines gehaltenen Blocks (W3 bis W6).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `lesson_block_id` | Fremdschlüssel | ja | Block, eindeutig: höchstens ein Nachweis je Block |
| `learning_unit_id` | Fremdschlüssel | nein | Gehaltene Lerneinheit derselben Lerngruppe. Leer bedeutet: "Ohne Lerneinheit" |
| `remark` | Text | nein | Bemerkung |

Datum, Gruppe und Dauer stehen am Block. Die Arbeitstechniken, die dran waren, stehen in `lesson_record_technique` mit je einem Fremdschlüssel auf `lesson_record` und `technique`. Jedes Paar gibt es höchstens einmal. Ein Nachweis ohne Lerneinheit hat keine Arbeitstechniken.

### absence

Ein Schüler, der in einem gehaltenen Block gefehlt hat (W6a).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `lesson_record_id` | Fremdschlüssel | ja | Nachweis des Blocks |
| `student_id` | Fremdschlüssel | ja | Schüler, der an diesem Tag Mitglied der Lerngruppe ist |

Je Nachweis und Schüler gibt es höchstens eine Fehlzeit. Sie hängt am Nachweis und nicht am Block: So gibt es keine Fehlzeit ohne Nachweis, und mit dem Nachweis wird sie entfernt. Ein Nachweis ohne Fehlzeiten bedeutet: Alle waren da.

### Regeln zur Wochenansicht

- D-N1: Eine Woche zeigt Montag bis Freitag mit allen Blöcken des Schuljahres. Sie wird bei jeder Abfrage berechnet und nicht gespeichert. Geblättert wird über alle Kalenderwochen des Schuljahres, auch über Ferienwochen.
- D-N2: Zuerst öffnet sich die Woche des heutigen Tages. Ist er kein Schultag (D-F6), ist es die Woche des nächsten Schultags, nach dem letzten Schultag die letzte Schulwoche.

### Regeln zum Unterrichtsnachweis

- D-N3: Gehalten ist ein Block, wenn er einen Nachweis hat. Am Block selbst steht es nicht, damit derselbe Sachverhalt nicht doppelt gespeichert ist.
- D-N4: Einen Nachweis bekommen nur Blöcke, die nicht ausgefallen sind und nicht in der Zukunft liegen. Es gilt das Datum des Servers.
- D-N5: Verteilt wird der Reihe nach über alle nicht ausgefallenen Blöcke (ergänzt D-J2). Ein Block ohne Nachweis, auch ein vergangener, gehört zur ersten Lerneinheit, von der noch Stunden übrig sind, und verbraucht deren Stunden. Ein Block mit Nachweis verbraucht Stunden der Lerneinheit im Nachweis, auch wenn sie später im Plan steht.
- D-N6: Hat die Lerneinheit weniger Stunden übrig, als der Block dauert, verbraucht der Rest die folgenden Lerneinheiten. So ändert "wie geplant gehalten" nie die Verteilung. Hat sie gar keine Stunden mehr übrig, verbraucht ein Block mit Nachweis nichts: Die Lerneinheit dauert länger, und alles Weitere rückt nach hinten.
- D-N7: Ein Nachweis ohne Lerneinheit verbraucht nichts. Seine Stunden zählen nicht zum Stundenbudget (ergänzt D-B6).
- D-N8: "Lerneinheit ist fertig" setzt `lesson_quota` so, dass nach diesem Block keine Stunden der Lerneinheit mehr übrig sind. Es wird dabei nie erhöht.
- D-N9: Geplante Stunden (J5) sind die Kontingente aller Lerneinheiten und dazu die Stunden, die für eine Lerneinheit über ihr Kontingent hinaus gehalten wurden (D-N6).
- D-N10: Eine Fehlzeit gibt es nur für Schüler, die am Tag des Blocks Mitglied der Lerngruppe sind. Lägen Fehlzeiten nach einer Änderung außerhalb der Mitgliedschaften, weist florg die Änderung ab und nennt die Tage. Dasselbe gilt für das Entfernen einer Mitgliedschaft.
- D-N11: Wird ein Schüler rückwirkend Mitglied, gilt er in schon vorhandenen Nachweisen als anwesend.
- D-N12: Die Nachweisliste (W7) wird bei jeder Abfrage berechnet und nicht gespeichert. Ein Zeitraum über das Schuljahr hinaus wird darauf gekürzt. Ein Block von heute steht erst darin, wenn er einen Nachweis hat oder ausgefallen ist.
- D-N13: Die Stunden einer Lerneinheit in der Liste sind die Dauern aller Blöcke im Zeitraum, deren Nachweis sie nennt.

## Teil 5: Stufe 4 im Detail

Sternebewertung (4A), Schülerübersicht (4B) und Notizen (4C).

### observation

Die Sterne eines Schülers zu einer Kompetenz in einem gehaltenen Block (B1 bis B6).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `lesson_record_id` | Fremdschlüssel | ja | Nachweis des Blocks |
| `student_id` | Fremdschlüssel | ja | Schüler, der in diesem Block da war |
| `competency_id` | Fremdschlüssel | ja | Fokus-Kompetenz |
| `stars` | Ganzzahl | ja | 1 bis 5 |

Je Nachweis, Schüler und Kompetenz gibt es höchstens eine Beobachtung. Sie hängt wie die Fehlzeit am Nachweis: Ohne ihn wäre nicht bekannt, wer da war und welche Lerneinheit dran war.

### Regeln zur Sternebewertung

- D-O1: Bewertet ist ein Block, wenn sein Nachweis Beobachtungen hat. Seine Fokus-Kompetenzen sind die Kompetenzen dieser Beobachtungen. Beides wird nicht zusätzlich gespeichert.
- D-O2: Eine Bewertung wird immer als Ganzes gespeichert und ersetzt die vorige. Sie enthält für jede ihrer 1 bis 3 Fokus-Kompetenzen genau eine Beobachtung je anwesendem Schüler. Anwesend ist, wer am Tag des Blocks Mitglied der Lerngruppe ist und nicht als fehlend eingetragen ist. Hat sich das seit dem Öffnen der Seite geändert, weist florg das Speichern ab.
- D-O3: Zur Wahl stehen die Kompetenzen der Lerneinheit im Nachweis und die, die in diesem Block schon bewertet sind. So bleibt eine Bewertung änderbar, auch wenn eine Kompetenz inzwischen aus der Lerneinheit genommen ist.
- D-O4: Vorbelegt sind die Fokus-Kompetenzen des letzten bewerteten Blocks derselben Lerneinheit vor diesem Block, soweit sie noch zur Wahl stehen.
- D-O5: Solange ein Block bewertet ist, lässt sich sein Nachweis nicht entfernen und seine Lerneinheit nicht ändern (W8). Wird ein Schüler im Nachweis als fehlend eingetragen, werden seine Beobachtungen in diesem Block gelöscht (B2).
- D-O6: Wer nachträglich als anwesend gilt, hat in einem bewerteten Block zunächst keine Beobachtung. Die Bewertungsseite weist darauf hin; die nächste Speicherung ergänzt sie.
- D-O7: Lägen Beobachtungen nach einer Änderung außerhalb der Mitgliedschaften, weist florg die Änderung ab, wie bei Fehlzeiten (D-N10). Eine Kompetenz mit Beobachtungen lässt sich nicht löschen.

### note

Eine Notiz zu einem Schüler (B8).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `enrollment_id` | Fremdschlüssel | ja | Schüler in dem Schuljahr, zu dem die Notiz gehört (D9) |
| `lesson_record_id` | Fremdschlüssel | nein | Nachweis des Blocks, in dem sie geschrieben ist |
| `date` | Datum | ja | Tag der Notiz, im Block der Tag des Blocks |
| `text` | Text | ja | Höchstens 2000 Zeichen |

### Regeln zu Notizen

- D-O10: Eine Notiz im Block gibt es nur zu einem Schüler, der am Tag des Blocks Mitglied der Lerngruppe ist. Sie sperrt nichts: Wird der Nachweis entfernt, wird `lesson_record_id` leer. Ändern sich die Mitgliedschaften, bleibt sie, wie sie ist.
- D-O11: Eine Notiz ohne Block gehört zum letzten Schuljahr des Schülers, das an ihrem Datum schon begonnen hat, sonst zu seinem ersten. So haben auch Notizen aus den Sommerferien ein Schuljahr. Ändert sich das Datum, wird das Schuljahr neu bestimmt.
- D-O12: Solange eine Notiz an einem Block hängt, lässt sich ihr Datum nicht ändern.
- D-O13: Der Bezug zu den Sternen wird nicht gespeichert, weil jedes Speichern einer Bewertung ihre Beobachtungen ersetzt (D-O2). Er ergibt sich aus Schüler und Nachweis.

### Regeln zur Schülerübersicht

- D-O8: Die Schülerübersicht (P5) wird bei jeder Abfrage berechnet und nicht gespeichert. Fehlzeiten und Beobachtungen gehören zu dem Schuljahr, in dem die Lerngruppe ihres Blocks liegt.
- D-O9: Jede neue Tabelle mit Schülerdaten wird in die Übersicht und in die vollständige Löschung (D9) aufgenommen.

## Teil 6: Stufe 5 im Detail

Zeugnisarten und Satzbausteine (5A), ihr Austausch als Datei (5B) und Zeugnistexte (5C, 5D).

### report_type

Eine Zeugnisart (S3). Sie gilt für alle Schuljahre.

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `name` | Text | ja | z. B. "Jahreszeugnis", eindeutig ohne Rücksicht auf Groß- und Kleinschreibung |
| `period` | Text | ja | `first_term` oder `school_year` |
| `sentence_count` | Ganzzahl | ja | Zielzahl an Sätzen, 1 bis 20 |
| `min_observations` | Ganzzahl | ja | Ab so vielen Beobachtungen wird ein Abschnitt vorgeschlagen (S9), 1 bis 50 |

### phrase

Ein Satzbaustein (S1, S2, S4).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `report_type_id` | Fremdschlüssel | ja | Zeugnisart |
| `section_id` | Fremdschlüssel | ja | Abschnitt eines Katalogs, auch ein eigener |
| `level` | Ganzzahl | ja | Stufe 1 bis 5 |
| `text` | Text | ja | Satz mit Platzhaltern (S7), höchstens 500 Zeichen |

### Regeln zu Zeugnisarten und Satzbausteinen

- D-Z1: Je Zeugnisart, Abschnitt und Stufe gibt es höchstens einen Satz. Ein leerer Satz wird nicht gespeichert, sondern gelöscht.
- D-Z2: Die fünf Sätze eines Abschnitts werden zusammen gespeichert. Ist einer fehlerhaft, wird keiner gespeichert.
- D-Z3: Sätze werden mit ihrer Zeugnisart, ihrem Katalog oder ihrem eigenen Abschnitt gelöscht. Sie sperren keine Löschung.
- D-Z4: Angezeigt werden die Abschnitte, die selbst Kompetenzen oder schon Sätze haben, in der Reihenfolge der Kataloge.
- D-Z5: Gespeichert wird der Satz mit seinen Platzhaltern. Eingesetzt werden sie nur im Backend, auch für die Vorschau, damit es die Regeln aus S7 nur einmal gibt.
- D-Z6: Zwischenzeugnis und Jahreszeugnis legt die Migration an. Sie lassen sich ändern und löschen.

### Regeln zum Austausch von Satzbausteinen als Datei

- D-Z7: Die Datei ist JSON: `format` ("florg-phrases"), `format_version` (1), `catalogs` und `report_types`. Unbekannte Felder sind ein Fehler. Eine Datei ist höchstens 1 MB groß.
- D-Z8: `catalogs` nennt `key`, `title` und `version` jedes Lehrplans, zu dem Sätze gehören, damit florg einen fehlenden benennen kann.
- D-Z9: Eine Zeugnisart hat `name`, `period`, `sentence_count`, `min_observations`, `sections` und `own_sections`. Ein Eintrag in `sections` nennt `catalog` (`key`) und `section` (Nummer), einer in `own_sections` nur `title`. Beide haben `phrases`: genau fünf Sätze für die Stufen 1 bis 5, `null` ohne Satz.
- D-Z10: Verletzt die Datei eine Regel, wird nichts importiert. Dazu gehört auch, wenn eine Zeugnisart oder ein Abschnitt darin mehrfach vorkommt.
- D-Z11: Eine vorhandene Zeugnisart behält beim Import ihren Zeitraum und ihre Zahlen. Nur eine neue übernimmt sie aus der Datei. Ein eigener Abschnitt, der dabei entsteht, hat noch keine Kompetenzen.
- D-Z12: Mitgelieferte Satzsammlungen liegen in `backend/data/phrases/`, je Lehrplan eine Datei. Beim Import eines Lehrplans erkennt florg sie an dessen `key`.

### report_text

Der fertige Zeugnistext eines Schülers (S7b, S12).

| Feld | Typ | Pflicht | Bedeutung |
| --- | --- | --- | --- |
| `id` | Ganzzahl | ja | Primärschlüssel |
| `enrollment_id` | Fremdschlüssel | ja | Schüler in dem Schuljahr, zu dem der Text gehört (D9) |
| `subject_id` | Fremdschlüssel | ja | Fach |
| `report_type_id` | Fremdschlüssel | ja | Zeugnisart |
| `text` | Text | ja | Höchstens 5000 Zeichen |

### Regeln zu Zeugnistexten

- D-Z13: Je Schuljahreseintrag, Fach und Zeugnisart gibt es höchstens einen Text. Er hängt nicht an der Lerngruppe, damit er bleibt, wenn der Schüler innerhalb des Fachs wechselt.
- D-Z14: Zeugnisarten und Fächer mit Zeugnistexten lassen sich nicht löschen. Ein Schüler mit Zeugnistext lässt sich nur vollständig aus florg löschen, nicht aus dem Schuljahr entfernen (P6).
- D-Z15: Der Vorschlag (S8 bis S11) wird bei jeder Abfrage berechnet und nicht gespeichert. Gezählt werden die Beobachtungen aus allen Lerngruppen des Fachs im Schuljahr, deren Block im Zeitraum der Zeugnisart liegt. Der Durchschnitt wird kaufmännisch gerundet, 3,5 ergibt also 4.
- D-Z16: Haben mehr Abschnitte gleich viele Beobachtungen, als noch vorgeschlagen werden, kommt der frühere in der Katalogreihenfolge zuerst.
- D-Z17: Beim Schreiben stehen die Notizen des Schuljahres bis zum Ende des Zeitraums daneben.
- D-Z18: Die Ausgabe je Lerngruppe (S13) wird bei jeder Abfrage aus den gespeicherten Texten gebildet und nicht gespeichert. Sie enthält die Texte des Fachs der Lerngruppe.
