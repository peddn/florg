# florg – Konzept und Regelwerk

Stand: 27.12.2026

florg ("Fachlehrer Organizer") unterstützt bayerische Fachlehrer bei Jahresplanung, Wochenplanung, Unterrichtsnachweis, Schülerbeobachtung, kompetenzorientierten Zeugnisbemerkungen, Noten und Materialkosten. Dieses Dokument hält Konzept und Regeln fest. Code entsteht erst, wenn das Regelwerk steht.

Der Hauptnutzen ist Zeitersparnis: Der Unterrichtsnachweis entsteht aus der Planung, und der Stundenabschluss dauert höchstens etwa eine Minute.

## 1 Rahmenentscheidungen

| Thema | Entscheidung |
| --- | --- |
| Zielgruppe | Fachlehrer an Förderschule, Mittelschule und Realschule; generischer Ansatz, nicht auf ein Fach festgelegt |
| Start | Förderschwerpunkt Lernen, Technik in Jahrgangsstufe 7. Danach BLO-Praxis und Mittelschule, jeweils Technik und Soziales |
| Lizenz | Open Source |
| Betrieb | Eine Instanz pro Lehrer und Schule auf einem privat gemieteten Server; ein Konto, keine Rollen. Wer an mehreren Schulen unterrichtet, betreibt mehrere Instanzen |
| Anmeldung | Nur per Link an die hinterlegte E-Mail-Adresse, kein Passwort |
| Sicherheit | Hat Vorrang vor Komfort und Tempo |
| Geräte | Hauptnutzung am Desktop. Die Erfassung im Unterricht (Anwesenheit, Beobachtung) muss am Handy gut bedienbar sein |
| Offline | Nicht nötig |
| Backend | Rust mit axum; SQLite über SeaORM als Zwischenschicht, ein späterer Wechsel zu PostgreSQL bleibt möglich |
| Frontend | Vue.js in JavaScript (kein TypeScript) mit Pinia und Router, Tailwind CSS, gebaut mit Vite. Bausteine mit Verhalten (Modal, Menü, Auswahl) kommen aus Reka UI, das Aussehen aus Tailwind |
| Auslieferung | Das Backend liefert das gebaute Frontend aus; im Betrieb läuft ein Programm |
| Prüfung | GitHub Actions bauen, testen und linten jeden Pull Request |
| Mengengerüst | 8 bis 10 Gruppen, je bis 16 Schüler (mehr möglich), etwa 130 bis 160 Schüler je Instanz |
| Ausgaben | Zeugnisbemerkungen, Noten, Leistungsübersichten, Kostenkalkulationen |

Die Module bauen aufeinander auf: Zeitgerüst → Jahresplanung → Wochenplanung und Unterrichtsnachweis → Beobachtung → Zeugnisbemerkungen. Noten und Kosten hängen an den Lerneinheiten der Jahresplanung.

## 2 Begriffe

| Begriff | Im Code | Bedeutung |
| --- | --- | --- |
| Schuljahr | `school_year` | Zeitraum mit Schultagen, Ferien und Feiertagen |
| Lerngruppe | `learning_group` | Die Schüler, die gemeinsam unterrichtet werden. Nicht gleich Klasse: Gruppen können geteilt oder klassenübergreifend sein |
| Stundenplan | `timetable` | Wochenraster eines Schuljahres mit allen Lerngruppen. Gilt ab einem Beginn, bis der nächste Stundenplan beginnt |
| Unterrichtsblock | `lesson_block` | Aufeinanderfolgende Stunden einer Gruppe an einem Tag. Kleinste Einheit für Nachweis und Bewertung |
| Katalog | `catalog` | Ein Lehrplan in einer bestimmten Version, als Baum aus Abschnitten und Kompetenzen |
| Kompetenz | `competency` | Eine Kompetenzerwartung aus einem Katalog oder eine selbst angelegte |
| Abschnitt | `section` | Knoten im Katalog, der Kompetenzen bündelt (z. B. "1.5.2 Arbeiten"). Zugleich Satzgruppe fürs Zeugnis |
| Themenbereich | `topic_area` | Eigene Gliederung des Jahres, z. B. nach Material. Gilt für alle Lerngruppen und Schuljahre |
| Arbeitstechnik | `technique` | Verfahren, das im Unterricht vorkommt, z. B. Sägen. Wird nicht bewertet |
| Lerneinheit | `learning_unit` | Werkstück, Kurs oder Themenschwerpunkt einer Lerngruppe, gehört zu einem Themenbereich |
| Stundenkontingent | `lesson_quota` | Geplante Unterrichtsstunden einer Lerneinheit |
| Beobachtung | `observation` | Sterne (1 bis 5) eines Schülers zu einer Kompetenz in einem Block |
| Bewertung | `rating` | Alle Beobachtungen eines Blocks zusammen. Sie wird als Ganzes gespeichert und entfernt |
| Fokus-Kompetenz | `focus_competency` | Eine der höchstens 3 Kompetenzen, die in einem Block bewertet werden |
| Notiz | `note` | Freitext zu einem Schüler mit Datum, optional an einen Block gebunden |
| Halbjahr | `term` | Hälfte eines Schuljahres. Gespeichert wird nur das Ende des ersten (`first_term_end`) |
| Zeugnisart | `report_type` | Konfigurierbare Art von Zeugnis mit Zeitraum und Zielzahl an Sätzen |
| Satzbaustein | `phrase` | Satz zu einem Abschnitt in einer Stufe für eine Zeugnisart. In der Oberfläche: Zeugnissatz |
| Platzhalter | `placeholder` | Stelle in einem Satzbaustein, die florg nach Vorname und Anrede ausfüllt |
| Leistungsnachweis | `assessment` | Benotete Leistung eines frei definierbaren Typs |
| Rohmaterial | `material` | Material mit Einheit und Preis pro Einheit |
| Stückliste | `bill_of_materials` | Materialmengen je Schüler für ein Werkstück |
| Schülerübersicht | `student_overview` | Alle über einen Schüler gespeicherten Daten aus allen Schuljahren, zum Ausgeben |
| Schüler | `student` | Mitglied einer oder mehrerer Lerngruppen |
| Note | `grade` | Ganze Note von 1 bis 6 |
| Kriterienraster | `rubric` | Teilkriterien mit Punkten für einen Leistungsnachweis |
| Konto | `account` | Das eine Benutzerkonto der Instanz |
| Anmelde-Token | `login_token` | Einmaliger, kurz gültiger Schlüssel in einem Anmeldelink |
| Sitzung | `session` | Angemeldeter Zustand auf einem Gerät |
| Unterrichtsfreie Zeit | `school_free_period` | Ferien, Feiertag oder sonstiger freier Tag |
| Fach | `subject` | Unterrichtsfach einer Lerngruppe |
| Klasse | `school_class` | Bezeichnung einer Klasse, z. B. 7a. Gilt über Schuljahre hinweg und wird einem Schüler je Schuljahr zugeordnet |
| Schuljahreseintrag | `enrollment` | Ein Schüler in einem Schuljahr, optional mit Klasse |
| Stundenbudget | `lesson_budget` | Verfügbare Unterrichtsstunden einer Lerngruppe im Schuljahr |
| Stundenplaneintrag | `timetable_entry` | Eine Stunde im Wochenraster eines Stundenplans |
| Wochenansicht | `week` | Alle Unterrichtsblöcke einer Woche mit ihren Lerneinheiten |
| Unterrichtsnachweis | `lesson_record` | Dokumentation eines gehaltenen Unterrichtsblocks. Bestätigt durch den Lehrer, nie von selbst angelegt |
| Nachweisliste | `record_list` | Alle Nachweise einer Lerngruppe in einem Zeitraum, zum Ausgeben |
| Fehlzeit | `absence` | Abwesenheit eines Schülers in einem Unterrichtsblock, ohne Grund |
| Zeugnistext | `report_text` | Fertiger Fließtext je Schüler, Fach und Zeugnisart |
| Nachweis-Typ | `assessment_type` | Frei anlegbare Art von Leistungsnachweis |
| Notenschlüssel | `grading_scale` | Umrechnung von Punkten in Noten |

Die Spalte "Im Code" ist verbindlich. Bezeichner im Code folgen diesem Glossar. Neue Fachbegriffe werden zuerst hier eingetragen.

## 3 Kompetenzkatalog

### 3.1 Quellen

| Katalog | Fassung | Verwendung |
| --- | --- | --- |
| Förderschule Lernen: Berufs- und Lebensorientierung – Praxis 7–9 | gültig ab Schuljahr 2026/27 | Kompetenzen für den Start und ab Jahrgangsstufe 8 |
| Förderschule Lernen: BLO – Praxis Technik 7–9 | gültig bis Schuljahr 2025/26 | Vorgängerfassung, nur zur Referenz |
| Mittelschule: Technik M7, M8, M9 | LehrplanPLUS | Zusätzliche Kompetenzen |

Alle drei stammen aus der PDF-Sammlung von lehrplanplus.bayern.de (Abruf 23.11.2026). Die mitgelieferten Lehrpläne aus BLO-Praxis (3.3 und 3.4) sind aus dem Abruf vom 26.12.2026 erstellt.

### 3.2 Regeln

- K1: Ein Katalog ist ein Baum beliebiger Tiefe. Die Lehrpläne sind mal zwei-, mal dreistufig gegliedert.
- K2: Jeder Katalog nennt seine Fassung mit ihrer Gültigkeit und seine Quelle. florg zeigt beides an und prüft es nicht. Eine Lerngruppe ist an keinen Katalog gebunden: Welche Kompetenzen vorkommen, bestimmen allein ihre Lerneinheiten (J4).
- K3: Jede Kompetenz hat eine feste ID aus Katalog, Abschnitt und Position. Der Text ist kein Schlüssel, weil derselbe Wortlaut mehrfach vorkommt (z. B. "dokumentieren den Arbeitsprozess" in 1.4.3 und 1.5.3).
- K4: Kompetenzen sind nicht an eine Jahrgangsstufe gebunden. Der Lehrplan beschreibt das Ergebnis eines dreijährigen Lernprozesses.
- K5: Eine eigene Kompetenzauswahl je Lerngruppe gibt es nicht. Beim Zuordnen stehen immer alle Kompetenzen aller Kataloge zur Wahl. Eine Stichwortsuche grenzt die Liste ein; sie durchsucht den Text der Kompetenz sowie Nummern und Überschriften ihrer Abschnitte.
- K6: Entwicklungsbezogene Kompetenzen (Motorik und Wahrnehmung, Denken und Lernstrategien, Kommunikation und Sprache, Emotionen und soziales Handeln) bewertet die Klassleitung. Sie sind nicht Teil des Startkatalogs und werden nicht bewertet.
- K7: Eigene Kompetenzen legt der Lehrer in eigenen Abschnitten an. Sie stehen getrennt von den Lehrplänen unter "Eigene Kompetenzen" und lassen sich überall wie andere Kompetenzen zuordnen. Ein geänderter Text gilt überall, wo die Kompetenz zugeordnet ist. In Abschnitte eines Lehrplans lassen sich keine eigenen Kompetenzen einfügen, damit der amtliche Wortlaut erkennbar bleibt.
- K8: Kataloge werden als Datei importiert. florg liefert amtliche Lehrpläne mit, damit alle Lehrer dieselbe Fassung mit denselben IDs (K3) nutzen. Der Lehrer wählt aus, welche davon er importiert; von selbst legt florg keinen an. Eigene Katalogdateien lassen sich ebenso importieren. Vor dem Import zeigt florg eine Vorschau. Ein importierter Katalog ist unveränderlich; eine neue Fassung ist ein neuer Katalog. Löschen lässt er sich, solange nichts seine Kompetenzen nutzt, auch keine Bewertung. Seine Satzbausteine werden mitgelöscht, und die Rückfrage nennt ihre Zahl.
- K9: Verfahren wie Bohren oder Sägen sind keine Kompetenzen, sondern Arbeitstechniken (J9). Material wie Massivholz steht in der Beschreibung der Lerneinheit. Bewertet werden nur Kompetenzen.
- K10: Eine Lerneinheit kann Kompetenzen aus mehreren Katalogen mischen.
- K11 (später): Kompetenzen können als verwandt verknüpft werden, damit eine Beobachtung nicht mehrfach erfasst werden muss.

### 3.3 Startkatalog Technik, Jahrgangsstufe 7

60 fachliche Kompetenzen in 13 Abschnitten aus BLO-Praxis (Fassung ab 2026/27):

| Bereich | Abschnitt | Kompetenzen |
| --- | --- | --- |
| 1.2 Verantwortungsvoll arbeiten | 1.2.1 Gesund leben, sicher arbeiten | 6 |
| | 1.2.2 Zusammen arbeiten | 5 |
| | 1.2.3 Nachhaltig agieren | 4 |
| 1.3 Fachspezifisch arbeiten | 1.3.1 Skizzieren und zeichnen | 4 |
| | 1.3.2 Ein Vorhaben umsetzen | 6 |
| | 1.3.3 Mit Medien arbeiten | 6 |
| 1.5 Technik vertiefen | 1.5.1 Planen | 5 |
| | 1.5.2 Arbeiten | 3 |
| | 1.5.3 Dokumentieren, Präsentieren und Reflektieren | 4 |
| 5 Methodenkompetenzen | 5.1 Fachspezifische Methoden gewinnen und anwenden | 9 |
| | 5.2 Sich über Arbeitsprozesse und Arbeitsergebnisse austauschen | 3 |
| | 5.3 Über Arbeitsprozesse und Ergebnisse reflektieren | 2 |
| | 5.4 Eignung für Berufsfelder und individuelle berufliche Perspektiven einschätzen | 3 |

Der Startkatalog liegt als Importdatei in `backend/data/catalogs/` und ist der erste mitgelieferte Lehrplan (K8).

Nicht im Startkatalog: 1.1 und alle weiteren entwicklungsbezogenen Abschnitte (K6) sowie die Abschnitte aus 3.4.

### 3.4 Weitere Lehrpläne aus BLO-Praxis

Zwei weitere mitgelieferte Dateien (K8) ergänzen den Startkatalog. Kein Abschnitt steht in mehr als einer Datei.

| Datei | Inhalt | Abschnitte | Kompetenzen |
| --- | --- | --- | --- |
| Berufsfelder, Projekt und Berufswahl | Lernbereich 2 mit 14 Berufsfeldern (2.2 bis 2.15), 3.2 und 4.2 | 30 | 143 |
| Ernährung und Soziales | 1.4 | 3 | 16 |

- 1.2, 1.3 und Lernbereich 5 gelten auch für Ernährung und Soziales, stehen aber nur im Startkatalog. Wer nur Soziales unterrichtet, importiert ihn mit.
- Zu diesen Dateien gibt es noch keine Zeugnissätze (S1).
- Lernbereich 2 gilt ab Jahrgangsstufe 8. Jedes Berufsfeld hat zwei Abschnitte: "Grundlagen und -begriffe" und "Berufsspezifisch arbeiten". Es wird als Lerneinheit der Art Kurs abgebildet und bringt zwei Satzgruppen mit.
- Der Lehrplan verlangt pro Schuljahr mindestens ein Berufsfeld aus Bereich A und eines aus Bereich B. Das betrifft die Schule, nicht den einzelnen Lehrer. Die Kennzeichnung steht im amtlichen Titel, z. B. "Holztechnik (B)", und nur bei 7 der 14 Berufsfelder. florg prüft nichts.

## 4 Modul Zeitgerüst

- Z1: Ein Schuljahr hat Beginn, Ende, Ferien und Feiertage. Daraus ergeben sich die Schultage.
- Z1a: Feiertage werden berechnet. Ferien kommen aus einer mitgelieferten Datendatei auf Grundlage der amtlichen Ferienordnung (derzeit bis Schuljahr 2029/30). Beim Anlegen eines Schuljahres füllt florg beides vor, alles bleibt von Hand änderbar.
- Z1b: Das Schuljahr hat ein Datum für das Ende des ersten Halbjahres. Vorbelegt ist der Freitag der zweiten vollen Unterrichtswoche im Februar, der übliche Tag der Zwischenzeugnisse. Es ist änderbar und gilt für Zeugnisse (S3) und Noten (N12).
- Z2: Ein Stundenplan gilt für ein Schuljahr und enthält alle Lerngruppen. Er ordnet Wochentag und Stunde einer Lerngruppe zu; das Fach ergibt sich aus der Lerngruppe. Er gilt ab seinem Beginn, bis der nächste Stundenplan beginnt oder das Schuljahr endet. Ein neuer Stundenplan kann als Kopie eines vorhandenen beginnen.
- Z2a: Ein Stundenplan kann im Wechsel von A- und B-Woche laufen. Gezählt werden nur Schulwochen, also Wochen mit mindestens einem Schultag. Auch eine Woche mit nur ein oder zwei Schultagen zählt.
- Z3: Aus Schultagen und Stundenplan erzeugt florg alle Unterrichtsblöcke des Schuljahres.
- Z4: Aufeinanderfolgende Stunden derselben Gruppe am selben Tag bilden automatisch einen Block. Ein Block hat eine Dauer in Unterrichtsstunden.
- Z5: Ein Block lässt sich von Hand teilen, etwa wenn die zweite Stunde ausfällt.
- Z5a: Blöcke lassen sich auch von Hand anlegen, aber nicht löschen oder verschieben. Wer einen Block verschieben will, markiert ihn als Ausfall (Z6) und legt einen neuen an. Außer beim Abgleich (Z5b) und beim Zurücksetzen eines Tages (Z5c) verschwinden Blöcke nur mit ihrem ganzen Schuljahr (P7).
- Z5b: Ändern sich Stundenplan, unterrichtsfreie Zeiten oder der erste oder letzte Schultag, gleicht florg die Blöcke ab, auch rückwirkend. Geändert werden nur unberührte Blöcke. Geteilte, ausgefallene und von Hand angelegte Blöcke sowie Blöcke mit Nachweis bleiben und belegen ihre Stunden. Danach meldet florg, wie viele Blöcke neu, geändert und entfernt sind. Die Regeln stehen in `docs/datenmodell.md` (D-B1 bis D-B6).
- Z5c: Ein Tag einer Lerngruppe lässt sich auf den Stundenplan zurücksetzen, etwa nach einem Versehen. Geteilte, ausgefallene und von Hand angelegte Blöcke dieses Tages verschwinden, und der Tag entsteht neu aus dem Stundenplan. Blöcke mit Nachweis bleiben.
- Z6: Blöcke können als Ausfall markiert werden (Krankheit, Wandertag, Praktikum), mit optionalem Grund. Ein Ausfall lässt sich zurücknehmen.
- Z7: Das verfügbare Stundenbudget je Gruppe ist die Summe der Dauern aller nicht ausgefallenen Blöcke, ohne die "Ohne Lerneinheit" gehaltenen (W4). Es rechnet sich laufend neu und steht in der Liste der Lerngruppen und auf der Seite der Gruppe.
- Z8: Eine Lerngruppe besteht aus Schülern, die aus verschiedenen Klassen stammen können. Jeder Schüler hat Vorname und Anrede (er, sie oder nur Vorname). Nachname und Klasse sind optional.
- Z8a: Entscheidend ist die Zugehörigkeit zur Lerngruppe. Die Klasse ist ein Merkmal des Schülers im Schuljahr: eine Bezeichnung aus einer gepflegten Liste. Ein Schüler kann ohne Klasse in einer Lerngruppe sein.
- Z8b: Gespeichert wird die Anrede, nicht das Geschlecht. Mehr braucht florg für die Zeugnisbemerkungen nicht (S7).
- Z9: Schüler behalten ihre Historie über Schuljahre hinweg.
- Z9a: Beim Schuljahreswechsel werden Schüler aus einem anderen Schuljahr übernommen, nicht neu angelegt. Der Lehrer wählt das andere Schuljahr, filtert nach Klasse, wählt Schüler aus und gibt ihre Klasse im neuen Schuljahr an. Danach lässt sich die neue Klassenliste als CSV einlesen, um fehlende Schüler zu ergänzen.

## 5 Modul Jahresplanung

- J1: Der Jahresplan einer Lerngruppe besteht aus Lerneinheiten in fester Reihenfolge. Jede gehört zu einem Themenbereich.
- J2: Themenbereiche sind die eigene Ordnung des Lehrers, z. B. nach Material (Holz, Metall, Kunststoff, Elektro). Sie müssen nicht der Lehrplangliederung folgen. Es gibt eine gemeinsame Liste für alle Lerngruppen und Schuljahre, gepflegt wie Fächer und Klassen.
- J3: Eine Lerneinheit hat eine Art (Werkstück, Kurs oder Themenschwerpunkt), ein Stundenkontingent und eine freie Beschreibung. Die drei Arten sind fest.
- J4: Kompetenzen werden der Lerneinheit zugeordnet. Beim Themenbereich lassen sich Kompetenzen hinterlegen, die bei neuen Lerneinheiten vorausgewählt sind und dort einzeln abgewählt oder um beliebige andere ergänzt werden. Es gilt allein die Liste der Lerneinheit. Spätere Änderungen am Themenbereich wirken nur auf neue Lerneinheiten.
- J5: florg zeigt je Gruppe geplante gegen verfügbare Stunden. Sind zu viele Stunden verplant, weist florg darauf hin, sperrt aber nichts.
- J6: florg verteilt die Lerneinheiten der Reihe nach auf die nicht ausgefallenen Blöcke der Gruppe. Die Verteilung wird immer berechnet und nie gespeichert. Fällt ein Block aus oder ändert sich der Stundenplan, rücken alle folgenden Lerneinheiten von selbst nach. Feste Termine für Lerneinheiten gibt es nicht. Die Regeln stehen in `docs/datenmodell.md` (D-J1 bis D-J4).
- J7: Lerneinheiten lassen sich mit ihren Kompetenzen und Arbeitstechniken aus einer anderen Lerngruppe übernehmen, auch aus einem anderen Schuljahr, und als Datei exportieren und importieren. Vor dem Import zeigt florg eine Vorschau, in der der Lehrer auswählt. Fehlende Themenbereiche, Arbeitstechniken und eigene Kompetenzen legt florg dabei an. Kompetenzen eines Lehrplans, der nicht importiert ist, fehlen danach; die Vorschau weist darauf hin. Die Datei enthält keine Schülerdaten. Sie hält Lerneinheiten auch über das Löschen eines Schuljahres hinaus. Eine eigene Vorlagenverwaltung gibt es nicht. Stückliste und Kriterienraster kommen mit Stufe 6 und 7 dazu.
- J8: Kompetenzen werden nicht abgearbeitet. florg unterscheidet deshalb nicht zwischen offenen und erledigten Kompetenzen.
- J9: Arbeitstechniken wie Anreißen, Sägen oder Bohren sagen, was im Unterricht gemacht wird. Es gibt eine gemeinsame Liste für alle Lerngruppen und Schuljahre, gepflegt wie Fächer und Klassen. Zugeordnet werden sie wie Kompetenzen (J4): Der Themenbereich gibt eine Vorauswahl für neue Lerneinheiten, es gilt allein die Liste der Lerneinheit. Eine neue Arbeitstechnik lässt sich auch direkt beim Zuordnen anlegen. Beim Übernehmen und in der Datei (J7) gehen sie mit. Bewertet werden sie nicht.

## 6 Modul Wochenplanung und Unterrichtsnachweis

- W1: Die Wochenansicht entsteht aus Stundenplan und Jahresplanung. Sie zeigt alle Lerngruppen und je Block Gruppe, Lerneinheit, deren Beschreibung und Arbeitstechniken. Ausfälle und unterrichtsfreie Tage sind sichtbar. Geblättert wird wochenweise.
- W1a: Die Wochenansicht ist die Startseite. Sie öffnet das laufende Schuljahr, in den Sommerferien das nächste, und darin die Woche des heutigen oder nächsten Schultags. In den Ferien erscheint also gleich die erste Woche danach.
- W2: Eigene Stundenthemen und Planungsnotizen je Block gibt es nicht. Was geplant ist, sagt die Lerneinheit.
- W3: Der Unterrichtsnachweis ist aus der Planung vorausgefüllt. Im Normalfall genügt ein Tipp auf "wie geplant gehalten". Er bestätigt auch, dass niemand gefehlt hat; das steht so am Knopf.
- W3a: Nachweise gibt es nur für heute und vergangene Tage. Nachtragen, Ändern und Entfernen geht jederzeit, ohne Frist und ohne Sperre.
- W3b: florg trägt nie selbst einen Nachweis ein. Vergangene Blöcke ohne Nachweis bleiben sichtbar offen: Die Wochenansicht markiert sie und zeigt ihre Gesamtzahl, ein Klick darauf führt zum ältesten. Für die Planung gelten sie als wie geplant gehalten. Blöcke von heute zählen erst ab morgen als offen. Einen Knopf, der alle offenen auf einmal bestätigt, gibt es nicht.
- W4: Abweichungen werden im Nachweis eingetragen: eine andere Lerneinheit oder "Ohne Lerneinheit". Ohne Lerneinheit gilt der Block als gehalten, und die Bemerkung sagt, was war. Seine Stunden stehen der Jahresplanung nicht mehr zur Verfügung.
- W4b: Ist für einen Block keine Lerneinheit geplant, etwa weil die Lerngruppe keinen Jahresplan hat, heißt der Knopf "Gehalten" und speichert "Ohne Lerneinheit". Wird der Jahresplan später angelegt, beginnt er also nach den bestätigten Stunden.
- W4a: Eine Angabe "Vertretung" gibt es nicht. Arbeitet ein Kollege an der Lerneinheit weiter, ist es ein normaler Nachweis, bei Bedarf mit Bemerkung. Macht er etwas anderes, passt "Ohne Lerneinheit". Eigene Vertretungen in fremden Klassen gehören nicht in florg. Ein Ausfall (Z6) heißt, dass der Unterricht nicht stattfand.
- W5: Verschiebt sich ein Block oder fällt er aus, rücken die folgenden Lerneinheiten von selbst nach (J6). Gehaltene Stunden zählen für die Lerneinheit, die im Nachweis steht. Was von jeder Lerneinheit übrig ist, verteilt florg der Reihe nach auf die kommenden Blöcke: Vorgezogenes wird später abgezogen, und dauert eine Lerneinheit länger, rückt alles Weitere nach hinten.
- W5a: Ist eine Lerneinheit früher fertig, setzt das Häkchen "Lerneinheit ist fertig" im Nachweis ihr Stundenkontingent auf die gehaltenen Stunden. War sie schon länger als geplant, bleibt es, wie es ist. Einen Status "fertig" gibt es nicht. Das Kontingent bleibt im Jahresplan änderbar.
- W6: Der Nachweis enthält Datum, Gruppe, Dauer, Lerneinheit, Fehlende und optional eine Bemerkung. Freiwillig lassen sich Arbeitstechniken der Lerneinheit antippen, die dran waren.
- W6a: Angetippt wird nur, wer fehlt. Gezeigt werden die Schüler, die an diesem Tag zur Lerngruppe gehören. Einen Grund speichert florg nicht, weil Krankheit eine Gesundheitsangabe ist. "Zu spät" gibt es nicht. Die Wochenansicht zeigt nur, wie viele fehlen, damit am Beamer keine Namen stehen.
- W6b: Eine Fehlzeit geht nie unbemerkt verloren. Endet eine Mitgliedschaft rückwirkend vor einer Fehlzeit, weist florg die Änderung ab und nennt die Tage. Dann wird zuerst der Nachweis geändert. Dasselbe gilt für Bewertungen. Wer rückwirkend in die Lerngruppe kommt, gilt in vorhandenen Nachweisen als anwesend.
- W7: Der Nachweis ist je Gruppe und Zeitraum als Liste ausgebbar, zum Drucken, als PDF und als Text. Bei vergangenen Blöcken ohne Nachweis steht dort "kein Nachweis". Ausfälle stehen mit ihrem Grund darin, kommende Blöcke nicht. Vorbelegt ist der Zeitraum vom ersten Schultag bis heute.
- W7a: Die Liste nennt oben die gehaltenen, die ausgefallenen und die Stunden ohne Nachweis. Darunter stehen die Blöcke, nach Monaten gegliedert, mit Lerneinheit, Arbeitstechniken, Bemerkung und den Namen der Fehlenden. Am Ende stehen die gehaltenen Lerneinheiten mit ihren Stunden und Kompetenzen, danach eine Zeile für Datum und Unterschrift.
- W7b: Sind im Nachweis keine Arbeitstechniken angetippt, nennt die Liste alle der Lerneinheit. Kompetenzen stehen nur bei der Lerneinheit, weil sie nicht je Block festgehalten werden.
- W7c: In der Liste lässt sich nichts bearbeiten. Das Datum führt zum Block in der Wochenansicht. Gedruckt wird über den Browser, der auch das PDF erzeugt.
- W8: Ein Block mit Nachweis ist geschützt. Teilen und als Ausfall markieren lässt er sich erst, wenn der Nachweis entfernt ist. Ist der Block bewertet, lässt sich der Nachweis erst entfernen oder auf eine andere Lerneinheit ändern, wenn die Bewertung entfernt ist. Eine Lerneinheit mit Nachweisen lässt sich nicht löschen.

## 7 Modul Beobachtung

- B1: Bewertet wird einmal je Block, nicht je Einzelstunde, und zwar nach dem Block in einem Zug. Voraussetzung ist der Nachweis.
- B1a: Bewerten ist freiwillig. Ein Block ohne Bewertung gilt nicht als offen.
- B2: Die Anwesenheit kommt aus dem Unterrichtsnachweis (W6a). Fehlende Schüler erhalten keine Bewertung, auch keine implizite. Wird ein Schüler nachträglich als fehlend eingetragen, entfallen seine Sterne für diesen Block. Der Nachweis sagt das vor dem Speichern.
- B3: Je Block gibt es 1 bis 3 Fokus-Kompetenzen. Zur Wahl stehen die Kompetenzen der Lerneinheit im Nachweis. Vorbelegt ist die Wahl des letzten bewerteten Blocks dieser Lerneinheit. Blöcke "Ohne Lerneinheit" (W4) lassen sich nicht bewerten.
- B4: Die Skala hat 5 Sterne. Der Standardwert ist 3.
- B5: Erfassung nach dem Ausnahmeprinzip: Der Lehrer tippt nur bei abweichenden Schülern auf mehr oder weniger Sterne.
- B6: Erst "Bewertung speichern" speichert die Beobachtungen, alle auf einmal, auch die unveränderten 3 Sterne. So bleibt "unauffällig" von "nicht beobachtet" unterscheidbar.
- B7: Am Handy zeigt die Ansicht eine Kompetenz oben und darunter die Schülerliste mit Sternen. Knöpfe wechseln zur nächsten Kompetenz, gespeichert wird bei der letzten. Am Desktop stehen alle Kompetenzen nebeneinander.
- B7a: Die Wochenansicht zeigt nur, dass ein Block bewertet ist, damit am Beamer keine Sterne stehen.
- B8: Notizen sind je Schüler jederzeit möglich, auch zu fehlenden. Jede hat ein Datum, das nicht in der Zukunft liegt. An eine Kompetenz wird sie nicht gebunden. Die Spracheingabe der Handytastatur genügt. Notizen lassen sich ohne Frist ändern und löschen.
- B8a: Wer eine Notiz im Block schreibt, bindet sie damit an den Block. Voraussetzung ist der Nachweis, weil florg Blöcke ohne Nachweis löschen kann (Z3). Wird der Nachweis später entfernt, bleibt die Notiz mit ihrem Datum erhalten und verliert nur den Bezug zum Block.
- B8b: Die Wochenansicht zeigt nur, wie viele Notizen ein Block hat, damit am Beamer keine Texte stehen. Ohne Block schreibt man Notizen in der Schülerübersicht.
- B8c: Weicht ein Schüler bei einer Kompetenz von 3 Sternen ab, bietet die Bewertungsseite in seiner Zeile eine Notiz an. Vor dem Speichern nennt sie, wie viele Schüler mit Abweichung noch keine haben. Eine Pflicht ist das nicht, damit niemand 3 Sterne vergibt, um sich das Schreiben zu sparen. Die Notiz wird sofort und unabhängig von den Sternen gespeichert. Der Bezug zu den Sternen ergibt sich aus Schüler und Block: Die Übersicht zeigt neben der Notiz alle Abweichungen des Schülers in diesem Block.
- B9: Eine Bewertung lässt sich jederzeit ändern oder ganz entfernen, ohne Frist.
- B10: Beobachtungen laufen über Schuljahre weiter und bleiben dem Schüler zugeordnet.

## 8 Modul Zeugnisbemerkungen

- S1: Satzbausteine hängen am Abschnitt, nicht an der einzelnen Kompetenz. Für den Startkatalog sind das 13 Satzgruppen. Auch eigene Abschnitte (K7) können Sätze haben. Sätze sind nie Pflicht: Ein Lehrplan ohne Sätze lässt sich überall sonst nutzen, und fehlt beim Zeugnis ein Satz, zeigt florg das an.
- S2: Je Abschnitt gibt es 5 Stufen, deckungsgleich mit den Sternen.
- S3: Zeugnisarten sind konfigurierbar. Vorbelegt sind Zwischenzeugnis und Jahreszeugnis. Jede hat Namen, Zeitraum, Zielzahl an Sätzen (vorbelegt 6) und Mindestzahl an Bewertungen (S9). Der Zeitraum ist das erste Halbjahr (Z1b) oder das ganze Schuljahr. Wird eine Zeugnisart gelöscht, werden ihre Sätze mitgelöscht, und die Rückfrage nennt ihre Zahl. Gibt es zu ihr gespeicherte Zeugnistexte, lässt sie sich nicht löschen.
- S4: Jede Zeugnisart hat eigene Texte je Abschnitt und Stufe. florg wandelt keine Zeitformen automatisch um, weil die Unterschiede schulspezifisch sind und manche Sätze dabei ihren Sinn ändern.
- S5: Die Sätze einer Zeugnisart lassen sich in eine andere kopieren und dort anpassen. Gefüllt werden nur leere Stellen, vorhandene Sätze bleiben.
- S6: Umfang für den Start: 13 Abschnitte × 5 Stufen × 2 Zeugnisarten = 130 Sätze. Die Sätze fürs Zwischenzeugnis stehen im Präsens, die fürs Jahreszeugnis im Präteritum. Braucht eine Schule beide in derselben Zeitform, werden sie kopiert (S5).
- S7: Ein Satzbaustein enthält zwei Arten von Platzhaltern:
  - `{Name}` steht für den Schüler. Beim ersten Mal im Zeugnistext wird daraus der Vorname, danach "er" oder "sie", am Satzanfang großgeschrieben. Bei Anrede "nur Vorname" wird immer der Vorname gesetzt.
  - `{seinen/ihren}` nennt die Formen für "er" und "sie" ausgeschrieben, weil sie sich je nach Satz ändern. Das geht mit jedem Wort, z. B. `{ihm/ihr}` oder `{ein Schüler/eine Schülerin}`. Eine dritte Form gilt für "nur Vorname", z. B. `{seinen/ihren/den}`. Fehlt sie, bleibt die Stelle als `[seinen/ihren]` stehen, und der Lehrer ergänzt sie im fertigen Text.
- S7a: Beim Schreiben eines Satzes zeigt florg, wie er für "er", "sie" und "nur Vorname" aussieht. Sätze mit unbekannten oder unvollständigen Platzhaltern werden nicht gespeichert.
- S7b: Einen Zeugnistext gibt es je Schüler, Schuljahr, Fach und Zeugnisart. War ein Schüler in mehreren Lerngruppen desselben Fachs, zählen die Beobachtungen aus allen. Die Seite "Zeugnistexte" einer Lerngruppe zeigt ihre Schüler und zu welchen es schon einen Text gibt.
- S8: Die Stufe eines Abschnitts ist der gerundete Durchschnitt der Sterne aller Beobachtungen zu seinen Kompetenzen im Zeitraum. Alle Beobachtungen zählen gleich, jüngere werden nicht stärker gewichtet. Weil unauffällig 3 Sterne bedeutet (B6), ändert sich die Stufe nur, wenn oft etwas anderes beobachtet wurde. Das ist gewollt: Den Gesamteindruck ergänzt der Lehrer beim Schreiben (S10). Neben der Stufe steht, woraus sie entsteht, z. B. "12-mal bewertet, 2-mal 5 Sterne".
- S9: Ein Abschnitt wird nur vorgeschlagen, wenn im Zeitraum mindestens 3 Beobachtungen vorliegen (je Zeugnisart einstellbar). Ein nie bewerteter Abschnitt gilt nicht als unauffällig; der Lehrer kann ihn von Hand aufnehmen.
- S10: florg schlägt so viele Abschnitte vor, wie die Zielzahl verlangt, beginnend mit den meisten Beobachtungen. Der Lehrer kann Abschnitte tauschen und Stufen überschreiben. Fehlt zu Abschnitt und Stufe ein Satz, zeigt florg das an und lässt ihn im Text weg.
- S11: Die Reihenfolge der Sätze folgt der Katalogreihenfolge und ist änderbar.
- S12: Das Ergebnis ist ein editierbarer Fließtext. Die Notizen zum Schüler stehen beim Bearbeiten daneben.
- S12a: Gespeichert wird nur der fertige Text, nicht die Auswahl der Abschnitte. Spätere Beobachtungen und geänderte Sätze ändern ihn nicht. Ein neu erstellter Text ersetzt einen vorhandenen erst nach Rückfrage.
- S13: Der fertige Text wird je Schüler, Fach und Zeugnisart gespeichert und als Text kopierbar oder als Liste je Gruppe ausgegeben, zum Drucken, als PDF und als Text. Die Liste enthält je Schüler Name und Text, in der Reihenfolge der Schülerliste. Schüler ohne gespeicherten Text stehen nicht darin; florg nennt sie nur am Bildschirm. florg erzeugt nicht das amtliche Zeugnisformular.
- S14: Satzsammlungen lassen sich als Datei exportieren und importieren. Lehrplan und Satzsammlung sind getrennte Dateien, weil der Lehrplan amtlich und unveränderlich ist, die Sätze aber je Schule verschieden sind. Sätze eines Lehrplans erkennt florg an Lehrplan und Abschnittsnummer, Sätze eigener Abschnitte am Titel. Sie setzen ihren Lehrplan voraus. Liefert florg zu einem Lehrplan Sätze mit, werden sie auf Wunsch gleich mit ihm importiert. Vorhandene Sätze überschreibt ein Import nie ungefragt: Er füllt leere Stellen, und wo ein Satz abweicht, zeigt die Vorschau beide, und der Lehrer kreuzt einzeln oder für alle zusammen an, was ersetzt wird. Zeugnisarten und eigene Abschnitte erkennt florg am Namen und legt fehlende an. Fehlt der Lehrplan, werden seine Sätze übersprungen, und die Vorschau weist darauf hin.
- S15 (optional): Für einzelne Kompetenzen kann ein eigener Satz hinterlegt werden, der bei 1 oder 5 Sternen vorgeschlagen wird.

## 9 Modul Noten

- N1: Nachweis-Typen sind frei anlegbar (z. B. Werkstück, praktische Probe, schriftliche Probe, Mitarbeit). Jeder Typ hat Namen und Standardgewicht.
- N2: Ein Leistungsnachweis hat Gruppe, Typ, Titel, Datum und Gewicht. Das Gewicht kommt vom Typ und ist im Einzelfall änderbar.
- N3: Ein Leistungsnachweis kann mit einer Lerneinheit verknüpft sein.
- N4: Bewertungsart "Note direkt": Der Lehrer trägt eine ganze Note von 1 bis 6 ein.
- N5: Bewertungsart "Punkte": Der Nachweis hat eine Maximalpunktzahl. Ein Notenschlüssel rechnet Punkte in eine ganze Note um. Notenschlüssel sind als Vorlage speicherbar.
- N6: Kriterienraster: Ein Nachweis kann Teilkriterien mit Punkten haben (bei einem Werkstück z. B. Maßhaltigkeit, Oberfläche, Funktion, Arbeitsweise). Die Summe der Kriterien ergibt die Punktzahl. Raster sind als Vorlage speicherbar.
- N7: Es gibt nur ganze Noten, keine Tendenzen.
- N8: Der Schnitt ist das gewichtete Mittel aller Nachweise im Zeitraum, mit zwei Nachkommastellen.
- N9: Die Zeugnisnote setzt immer der Lehrer. Der Schnitt ist ein Vorschlag und wird nie automatisch übernommen.
- N10: Fehlende erhalten "nicht teilgenommen". Das zählt nicht in den Schnitt und kann nachgetragen werden.
- N11: Sterne fließen nicht in Noten ein. Sie werden bei der Notenfindung daneben angezeigt.
- N12: Der Zeitraum hängt an der Zeugnisart (S3). Vorbelegung: Zwischenzeugnis bis zum Ende des ersten Halbjahres (Z1b), Jahreszeugnis über das ganze Schuljahr.
- N13: Ausgaben sind die Notenliste je Gruppe und die Leistungsübersicht je Schüler mit Nachweisen, Schnitt, Sterneverlauf je Abschnitt und Notizen. Die Leistungsübersicht ist Teil der Schülerübersicht (P5) und keine eigene Seite daneben.

## 10 Modul Kosten

- M1: Rohmaterial hat Namen, Einheit (m, m², Stück, kg, Liter), Preis pro Einheit und einen Verschnittzuschlag (ja/nein mit Prozentsatz, Standard 10 %).
- M2: Der Verschnitt ist eine Eigenschaft des Materials. Stückware wie Schrauben hat keinen, Platten- und Stangenmaterial schon.
- M3: Preise gelten je Schuljahr. Eine Preisänderung verändert alte Kalkulationen nicht.
- M4: Ein Werkstück (Lerneinheit) hat eine Stückliste: Material × Menge je Schüler.
- M5: Optional hat ein Werkstück eine Pauschale für Kleinmaterial (Leim, Schleifpapier, Öl).
- M6: Kosten je Werkstück und Schüler = Summe aus Menge × Preis × (1 + Verschnittsatz) für Materialien mit Zuschlag, sonst Menge × Preis, zuzüglich Pauschale.
- M7: Alle Auswertungen verwenden dieselbe Formel. Es gibt keine getrennte Netto-Rechnung.
- M8: Auswertungen: je Werkstück, je Schüler (Summe seiner Werkstücke), je Gruppe (Werkstückkosten × Schülerzahl), je Klasse und je Schuljahr.
- M9: Die Bedarfsliste zeigt je Material die reine Menge für das Schuljahr inklusive Verschnitt. Sie rundet nicht auf Einkaufseinheiten.
- M10: Materialgeld von Schülern wird nicht verwaltet.

## 11 Querschnittsthemen

### Anmeldung und Sicherheit

- L1: Es gibt nur einen Anmeldeweg: einen Link per E-Mail. Passwörter gibt es nicht.
- L2: Die Anmeldeseite hat ein Eingabefeld für die E-Mail-Adresse. florg verschickt nur dann einen Link, wenn die eingegebene Adresse die des Kontos ist. Groß- und Kleinschreibung spielen keine Rolle. Der Link geht immer an die im Konto hinterlegte Adresse.
- L2a: Die Antwort auf eine Anforderung ist immer dieselbe und kommt immer gleich schnell: bei passender Adresse, bei falscher Adresse, bei erreichter Grenze (L7), bei fehlendem Konto und bei einem Fehler des Mailversands. So verrät die Anmeldeseite weder die hinterlegte Adresse noch den Zustand der Instanz. Die Ursache steht im Server-Protokoll, die eingegebene Adresse nicht.
- L3: Ein Anmelde-Token ist zufällig mit mindestens 128 Bit, einmal gültig und läuft nach 15 Minuten ab.
- L4: In der Datenbank steht nur der Hash des Tokens.
- L5: Der Link funktioniert nur in dem Browser, der ihn angefordert hat.
- L6: Der Link meldet nicht direkt an, sondern führt auf eine Seite mit Bestätigungsknopf. So verbrauchen Mail-Scanner das Token nicht.
- L7: Anforderungen von Links sind begrenzt, damit niemand das Postfach flutet: höchstens 3 Links in 15 Minuten. Es zählen nur Anforderungen mit der Adresse des Kontos. Wer die Adresse nicht kennt, löst keine Mail aus und kann die Grenze nicht ausschöpfen.
- L8: Eine Sitzung gilt 30 Tage ab der letzten Nutzung. Das Sitzungs-Cookie ist `HttpOnly`, `Secure` und `SameSite`.
- L9: "Abmelden" ist der Standard, steht in der Kopfzeile und beendet nur die Sitzung des aktuellen Geräts. "Überall abmelden" ist die zweite Option, steht auf der Seite "Konto" und beendet sofort alle Sitzungen. Eine Liste einzelner Geräte gibt es nicht.
- L10: Die Anwendung ist nur über HTTPS erreichbar. Im Betrieb übernimmt das ein vorgeschalteter Reverse-Proxy; florg selbst lauscht nur lokal. Die öffentliche Adresse steht in der Konfiguration (`FLORG_PUBLIC_URL`). Anmeldelinks werden nur aus ihr gebildet, nie aus Angaben der Anfrage.
- L11: Die SMTP-Zugangsdaten stehen in einer Konfigurationsdatei oder in Umgebungsvariablen auf dem Server, nie in der Datenbank und nicht in der Oberfläche. Die Verbindung zum Mailserver ist verschlüsselt.
- L11a: Sind keine SMTP-Werte gesetzt, schreibt florg die Mail mit dem Anmeldelink ins Server-Protokoll, statt sie zu verschicken. Das dient der Entwicklung und als Notweg, wenn der Mailversand ausfällt. L5 gilt unverändert: Der Link aus dem Protokoll funktioniert nur in dem Browser, der ihn angefordert hat. florg warnt beim Start, und die Anmeldeseite weist darauf hin. Unvollständige SMTP-Werte sind ein Startfehler.
- L12: Vier Befehle auf dem Server gehören zum Betrieb: Konto anlegen oder dessen Adresse ändern, Testmail verschicken, Datenbank sichern (P1), fehlgeschlagene Sicherung melden (P3b). Eine Adressänderung beendet alle Sitzungen und verwirft offene Anmeldelinks. Einen Befehl, der einen Anmeldelink ausgibt, gibt es nicht.
- L13: Kryptografie, Zufallszahlen, Hashing, Cookies und Mailversand kommen aus etablierten Bibliotheken und werden nicht selbst geschrieben. Sitzungen liegen in der eigenen Tabelle `session`; selbst geschrieben sind dabei nur das Nachschlagen und die Ablaufprüfung.

### Entwicklung und Test

- E1: Der Befehl `florg demo-data` füllt eine leere Datenbank mit plausiblen Beispieldaten für das laufende Schuljahr, in den Sommerferien für das nächste. So gibt es vergangene und kommende Blöcke. Von selbst legt florg nie Beispieldaten an.
- E2: Die Beispieldaten sind innerhalb eines Schuljahres bei jedem Lauf dieselben, bis auf die Nachweise, die mit dem heutigen Tag wachsen. Vergangene Blöcke haben einen Nachweis, bis auf wenige offene. In einigen fehlen Schüler. Alle Daten entstehen über dieselben Regeln wie Eingaben in der Oberfläche. Mit jedem neuen Teil der Anwendung kommen dessen Daten dazu.
- E3: Enthält die Datenbank schon Fachdaten, bricht der Befehl ab. Mit dem Zusatz `--reset` löscht er vorher alle Fachdaten. Konto, Sitzungen und offene Anmeldelinks bleiben erhalten.
- E4: `--reset` verweigert den Dienst, wenn der Mailversand eingerichtet ist. So trifft er keine Instanz im Betrieb.

### Datensicherung

- P1: Der Befehl `florg backup` schreibt im laufenden Betrieb eine geprüfte Kopie der Datenbank in ein Verzeichnis. Er ändert die Datenbank nicht, auch nicht ihr Schema. So hält er vor einem Update den alten Stand fest. Die Kopie ist nur für ihren Besitzer lesbar.
- P2: Der Befehl behält die letzten 30 Kopien. Die Zahl ist einstellbar. Er löscht nur Dateien, die er selbst angelegt hat.
- P3: Zeitplan, Verschlüsselung und die Kopie auf ein zweites System übernehmen Werkzeuge des Servers, nicht florg (L13). Die README beschreibt einen Weg, auch für das Zurückspielen. Auf dem zweiten System gilt dieselbe Aufbewahrung wie in P2. Übertragen wird deshalb nur die jeweils neueste Kopie, nicht das ganze Verzeichnis: Sonst enthielte jeder dort aufbewahrte Stand wieder 30 Kopien, und Gelöschtes bliebe fast doppelt so lange erhalten (P9).
- P3a: Nach dem Zurückspielen gehört "Überall abmelden" dazu, weil mit der Kopie auch alte Sitzungen zurückkommen.
- P3b: Schlägt die Sicherung oder die Übertragung auf das zweite System fehl, ruft der Zeitplan des Servers `florg mail backup-failed` auf. Der Befehl schickt eine Mail an die Adresse des Kontos und ändert die Datenbank nicht. Er bemerkt nicht, wenn der Zeitplan gar nicht läuft. Dafür beschreibt die README eine Kontrolle von Hand.
- P4: Die Datensicherung ist eingerichtet und einmal zurückgespielt, bevor echte Schülerdaten in florg stehen.

### Datenschutz

- Die Daten liegen auf einem vom Lehrer privat gemieteten Server. Ob das für Schülerdaten zulässig ist, klärt jeder Nutzer mit Schulleitung oder Datenschutzbeauftragtem. Dieses Dokument trifft dazu keine rechtliche Aussage.
- florg unterstützt datensparsames Arbeiten: Kürzel statt Klarnamen als Option, verschlüsselte Übertragung, eine vollständige Übersicht je Schüler (P5) und die vollständige Löschung je Schüler und je Schuljahr (P6 bis P9).
- P5: Je Schüler zeigt eine Übersicht alle über ihn gespeicherten Daten aus allen Schuljahren, als Text kopierbar und als PDF druckbar. Sie nennt keine anderen Schüler. Freitext in Notizen kann florg darauf nicht prüfen; die Übersicht weist darauf hin. Für Gruppen genügen die Listen aus W7, S13 und N13, für ein ganzes Schuljahr die Datensicherung.
- P5a: Die Übersicht ist nach Schuljahren gegliedert, das neueste zuerst. Je Schuljahr stehen darin Klasse, Lerngruppen mit Zeitraum, Fehlzeiten mit Datum, die Sterne, die Zeugnistexte und die Notizen. Zu den Sternen nennt sie je Abschnitt, wie oft bewertet wurde und wie oft es wie viele Sterne waren. Einen Durchschnitt nennt sie nicht, weil erst der Zeitraum einer Zeugnisart (S3) festlegt, welche Sterne zählen.
- P5b: Die einzelnen Beobachtungen mit Datum und die Notizen sind anfangs ausgeblendet und lassen sich getrennt einblenden. Gedruckt und kopiert wird, was zu sehen ist: die kurze Fassung etwa fürs Elterngespräch, die vollständige für eine Datenauskunft. Wie viele Notizen es gibt, steht nur am Schalter und nicht im Ausdruck.
- P5c: In der Übersicht lassen sich diese Daten nicht bearbeiten. Das Datum führt zum Block in der Wochenansicht. Ausnahme sind die Notizen: Sie lassen sich hier schreiben, ändern und löschen, weil es für sie ohne Block keinen anderen Ort gibt.
- P6: Ein Schüler lässt sich mit allen Daten aus allen Schuljahren löschen. "Aus dem Schuljahr entfernen" ist nur für Korrekturen da: Hängen in diesem Schuljahr schon Daten am Schüler, verweigert florg das und verweist auf das vollständige Löschen. Beides beginnt mit demselben Knopf "Entfernen". Steht der Schüler in mehreren Schuljahren, wird im Modal dazwischen gewählt. Steht er nur in einem, wird er immer vollständig gelöscht.
- P7: Ein Schuljahr lässt sich mit allem löschen, was daran hängt: unterrichtsfreie Zeiten, Lerngruppen, Stundenpläne, Unterrichtsblöcke und deren Daten. Schüler ohne weiteres Schuljahr werden mitgelöscht. Einen anderen Weg, ein Schuljahr zu löschen, gibt es nicht, auch nicht für ein leeres. Fächer, Klassen, Kataloge, Themenbereiche und Arbeitstechniken bleiben. Eine einzelne Lerngruppe mit Stundenplan oder Blöcken lässt sich nur so löschen.
- P8: Vor P6 und P7 zeigt florg in einem Modal, wie viel gelöscht wird, bei P7 auch, wie viele Schüler mitgelöscht werden und wie viele in anderen Schuljahren bleiben. Bei P7 wird zusätzlich der Name des Schuljahres eingetippt. Der Server prüft ihn.
- P9: Gelöschte Daten werden in der Datenbankdatei überschrieben. Das gilt nicht für kurzlebige Hilfsdateien von SQLite, die nur gelöscht werden. In Sicherungen bleiben sie, bis diese ablaufen (P2). Wird eine ältere Sicherung zurückgespielt, muss die Löschung wiederholt werden.

### Import und Export

- Kataloge, Satzsammlungen, Lerneinheiten, Notenschlüssel und Kriterienraster sind als Datei austauschbar.
- Schüler eines Schuljahres lassen sich als CSV einlesen, aus einer Datei oder als eingefügter Text. Vor dem Anlegen zeigt florg eine Vorschau. Sie weist auf gleiche Namen in anderen Schuljahren und in anderen Klassen desselben Schuljahres hin, verknüpft aber nie von selbst. Die Regeln stehen in `docs/datenmodell.md` (D-I1 bis D-I8).
- Lehrplantexte dürfen im Repository liegen: Laut den [Nutzungsbedingungen des ISB](https://www.lehrplanplus.bayern.de/seite/nutzungsbedingungen) (Abruf 26.12.2026) unterliegen "die Texte der Lehrpläne" "nicht dem Urheberrechtsschutz". Sie werden unverändert übernommen, und jede Datei nennt ihre Quelle. Das ist keine Rechtsauskunft.

### Bedienung

- Planung, Verwaltung und Zeugnisphase sind für den Desktop ausgelegt und nutzen dessen Breite, etwa mit Tabellen. Die Erfassung im Unterricht ist für das Handy ausgelegt. Alle Seiten bleiben am Handy benutzbar.
- Formulare zum Anlegen und Ändern sowie Rückfragen vor dem Löschen öffnen sich als Modal über der Seite.
- Eine Änderung wird erst angezeigt, wenn der Server sie bestätigt hat. Das gilt überall, auch bei der Erfassung im Unterricht. Solange die Anfrage läuft, zeigt das auslösende Element einen Kreisel und ist gesperrt; der Rest der Seite bleibt bedienbar. Bei einem Fehler bleibt der alte Stand stehen, und eine Meldung erscheint. Die Oberfläche zeigt nie einen Wert vorab an, den sie später zurücknehmen müsste.
- Die Statusleiste zeigt "Speichert …", solange eine Änderung unterwegs ist. Kreisel und Hinweis erscheinen erst nach kurzer Verzögerung, damit bei schneller Verbindung nichts flackert.
- Listen kommen ohne Blättern aus. Jede Liste ist durch ihren Zusammenhang begrenzt, etwa auf ein Schuljahr oder eine Lerngruppe (siehe Mengengerüst), und lässt sich filtern und durchsuchen.
- Die Kopfzeile hat zwei Zeilen. Die erste gilt allgemein: links "Schuljahre", "Fächer", "Klassen", "Themenbereiche", "Arbeitstechniken", "Kataloge" und "Zeugnissätze", rechts "Konto" und "Abmelden". Die zweite gilt für das aktive Schuljahr: links dessen Auswahl, daneben die Seiten dieses Schuljahres. Gibt es noch kein Schuljahr, entfällt die zweite Zeile.
- Aktiv ist das Schuljahr, das zuletzt gewählt wurde. Ohne Wahl ist es das Schuljahr, in dem das heutige Datum liegt, sonst das jüngste. Die Startseite wählt immer das laufende (W1a).
- Eine Statusleiste am unteren Bildschirmrand zeigt rechts, ob das Backend erreichbar ist.
- Ausgaben sind als Text kopierbar und als PDF druckbar.

## 12 Nicht im Umfang

- Anmeldung mit Passwort
- Passkeys (später möglich, wenn der E-Mail-Link im Alltag stört)
- Eigener Mailserver und SMTP-Einstellungen in der Oberfläche
- Mehrbenutzerbetrieb, Rollen und Rechte
- Offline-Betrieb und Synchronisation
- Bewertung entwicklungsbezogener Kompetenzen
- Verwaltung von Materialgeld
- Notizen mit Markierung "für Klassleitung"
- Stärkere Gewichtung jüngerer Beobachtungen
- Aufrunden auf Einkaufseinheiten
- Erzeugen amtlicher Zeugnisformulare
- Noten mit Tendenzen
- Automatische Löschung nach Ablauf einer Frist

## 13 Offene Punkte

1. (Erledigt) Lizenz der Lehrplantexte: siehe Abschnitt 11, "Import und Export".
2. (Erledigt) Mindestzahl an Beobachtungen je Abschnitt: 3, je Zeugnisart einstellbar (S9).
3. Verwandte Kompetenzen (K11): nötig für den Start oder später?
4. (Erledigt) Formate der Importdateien: Kataloge und Satzsammlungen stehen in `docs/datenmodell.md` (D-K1 bis D-K6, D-Z7 bis D-Z12).
5. Die 130 Satzbausteine für den Startkatalog: Claude entwirft zuerst die 65 fürs Jahreszeugnis, der Auftraggeber korrigiert sie. Danach entstehen daraus die 65 fürs Zwischenzeugnis.
6. Welche Kompetenzen des Startkatalogs werden für die 7. Klasse tatsächlich ausgewählt?
7. Datenmodell: steht in `docs/datenmodell.md`, im Detail für Stufe 1 bis 4 und für die Satzbausteine aus Stufe 5.
8. Wer die Adresse des Kontos kennt, kann die Grenze aus L7 ausschöpfen, so neue Anmeldungen blockieren und Mails auslösen; bestehende Sitzungen sind nicht betroffen. Eine Adresse, die Schüler nicht kennen, erschwert das. Ob zusätzlich bekannte Geräte ein eigenes Kontingent bekommen, ist offen.
9. (Erledigt) Stufe eines Abschnitts: Es bleibt beim einfachen Durchschnitt, siehe S8.
10. Weitere mitgelieferte Lehrpläne: BLO-Praxis ist erledigt (3.4). Es folgen Technik sowie Ernährung und Soziales der Mittelschule für die Jahrgangsstufen 7 bis 9, jeweils für Regelklasse und M-Klasse und je Jahrgangsstufe als eigene Datei.
11. Zeugnissätze zu den Lehrplänen aus 3.4: Claude entwirft sie, der Auftraggeber korrigiert sie. Sie lassen sich auch zu einem schon importierten Lehrplan nachträglich importieren (S14).

## 14 Umsetzungsreihenfolge

Es gibt keinen Zeitdruck. Die Anwendung wird 2026 nicht produktiv genutzt. Jede Stufe ist für sich nutzbar und wird über einen oder mehrere Pull Requests umgesetzt.

| Stufe | Inhalt | Ergebnis |
| --- | --- | --- |
| 1 | Grundgerüst, Login, Schuljahr, Lerngruppen, Schüler, Stundenplan, Unterrichtsblöcke | Alle Blöcke des Jahres und das Stundenbudget sind sichtbar |
| 2 | Katalogimport, Themenbereiche, Lerneinheiten, Kompetenzzuordnung | Die Jahresplanung steht |
| 3 | Wochenansicht und Unterrichtsnachweis mit Fehlenden | Der Nachweis entsteht aus der Planung |
| 4 | Sternebewertung, Notizen, Schülerübersicht (P5) | Die Beobachtungen laufen |
| 5 | Satzbausteine und Zeugnistexte | Zeugnisbemerkungen entstehen aus den Beobachtungen |
| 6 | Noten mit Kriterienraster | Die Notenverwaltung ist komplett |
| 7 | Rohmaterial, Stücklisten, Kostenauswertung | Die Kostenkalkulation ist komplett |

Das Datenmodell wird grob über alle Stufen entworfen und nur für die jeweils nächste Stufe im Detail festgelegt.

### Aufteilung von Stufe 1

Stufe 1 wäre als ein einziger Pull Request zu groß zum Testen. Sie wird deshalb in mehreren Pull Requests umgesetzt. Jeder ist für sich prüfbar.

| Nr. | Inhalt | Was danach testbar ist | Stand |
| --- | --- | --- | --- |
| A | Grundgerüst: Projektstruktur, Backend und Frontend starten, Datenbank wird angelegt | Die Seite lädt und zeigt, dass das Backend antwortet | erledigt |
| B | Anmeldung: Konto, E-Mail-Link, Sitzung, die zwei Server-Befehle | Anmelden per Link, abmelden, überall abmelden | erledigt |
| C | Schuljahr und unterrichtsfreie Zeiten, Feiertagsberechnung, Ferien-Datendatei | Schuljahr anlegen, Ferien und Feiertage sind vorgefüllt | erledigt |
| D1 | Zweite Menüzeile mit Auswahl des Schuljahres, Fächer, Klassen | Schuljahr umschalten, Fächer und Klassen pflegen | erledigt |
| D2 | Schüler mit Schuljahreseintrag, CSV-Import | Schüler eines Schuljahres pflegen und als Liste einlesen | erledigt |
| D3 | Lerngruppen mit Mitgliedern | Lerngruppen anlegen und Schüler zuordnen | erledigt |
| E1 | Stundenplan mit A/B-Wochen | Stundenpläne anlegen, kopieren und Stunden eintragen | erledigt |
| E2 | Unterrichtsblöcke erzeugen und abgleichen, Stundenbudget | Alle Blöcke des Jahres und das Budget je Gruppe | erledigt |
| E3 | Blöcke von Hand ändern: teilen, Ausfall, anlegen, Tag zurücksetzen | Das Budget folgt den Änderungen, ein Versehen lässt sich zurücknehmen | erledigt |
| F | Schuljahreswechsel: Schüler aus einem anderen Schuljahr übernehmen, Hinweis im CSV-Import (Z9a). Spätestens vor Stufe 4 | Schüler ins nächste Schuljahr übernehmen, ohne sie neu anzulegen | erledigt |
| G | Datensicherung: Befehl `florg backup`, Anleitung zum Sichern und Zurückspielen (P1 bis P4). Unabhängig von E und F, vor den ersten echten Schülerdaten | Sicherung erzeugen und zurückspielen | erledigt |
| H | Vollständige Löschung je Schüler und je Schuljahr (P6 bis P9). Nach E und F | Einen Schüler und ein Schuljahr mit allen Daten löschen | erledigt |

### Aufteilung von Stufe 2

| Nr. | Inhalt | Was danach testbar ist | Stand |
| --- | --- | --- | --- |
| 2A | Kataloge: Import mit Vorschau, Ansicht als Baum, Löschen, Startkatalog | 60 Kompetenzen in 13 Abschnitten sind sichtbar | erledigt |
| 2B | Themenbereiche und Lerneinheiten mit Stundenkontingent und Reihenfolge (J1 bis J3, J5) | Jahresplan anlegen, geplante gegen verfügbare Stunden sehen | erledigt |
| 2C | Lerneinheiten auf Blöcke verteilen (J6) | Termine stehen im Jahresplan und an den Blöcken, ein Ausfall verschiebt sie | erledigt |
| 2D | Kompetenzen bei Themenbereichen hinterlegen und Lerneinheiten zuordnen, mit Stichwortsuche (K5, K10, J4) | Eine neue Lerneinheit übernimmt die Kompetenzen ihres Themenbereichs | erledigt |
| 2E | Lerneinheiten aus einer anderen Lerngruppe übernehmen (J7) | Den Plan der 7a in die 7b kopieren | erledigt |
| 2F | Eigene Abschnitte und Kompetenzen (K7) | Eine eigene Kompetenz anlegen und zuordnen | erledigt |
| 2F1 | Mitgelieferte Lehrpläne beim Import zur Auswahl anbieten (K8) | Den Lehrplan Technik ohne Datei importieren | erledigt |
| 2G | Lerneinheiten als Datei exportieren und importieren (J7) | Eine Lerneinheit exportieren und in einer anderen Gruppe einlesen | erledigt |
| 2H | Arbeitstechniken pflegen und Themenbereichen und Lerneinheiten zuordnen (J9) | Eine neue Lerneinheit übernimmt die Arbeitstechniken ihres Themenbereichs | erledigt |

### Aufteilung von Stufe 3

| Nr. | Inhalt | Was danach testbar ist | Stand |
| --- | --- | --- | --- |
| 3A | Wochenansicht als Startseite (W1, W1a), Beispieldaten im laufenden Schuljahr | Eine Woche mit allen Lerngruppen sehen und wochenweise blättern | erledigt |
| 3B | Unterrichtsnachweis ohne Fehlende, Verteilung nach gehaltenen Stunden, offene Nachweise (W3 bis W6, W8) | Blöcke bestätigen und Abweichungen eintragen, die Planung folgt | erledigt |
| 3C | Fehlende (W6a) | Im Nachweis antippen, wer fehlt | erledigt |
| 3D | Nachweisliste (W7) | Die Nachweise einer Lerngruppe drucken | erledigt |

### Aufteilung von Stufe 4

| Nr. | Inhalt | Was danach testbar ist | Stand |
| --- | --- | --- | --- |
| 4A | Sternebewertung (B1 bis B7, B9) | Einen Block mit Nachweis bewerten und die Bewertung ändern | erledigt |
| 4B | Schülerübersicht (P5 bis P5c) | Alles zu einem Schüler sehen, drucken und kopieren | erledigt |
| 4C | Notizen (B8 bis B8c) | Eine Notiz im Block, beim Bewerten und in der Übersicht schreiben | erledigt |

### Aufteilung von Stufe 5

| Nr. | Inhalt | Was danach testbar ist | Stand |
| --- | --- | --- | --- |
| 5A | Zeugnisarten und Satzbausteine, Ende des ersten Halbjahres (S1 bis S4, S7, Z1b) | Sätze je Abschnitt und Stufe schreiben, mit Vorschau je Anrede | erledigt |
| 5B | Satzsammlung als Datei, Kopieren zwischen Zeugnisarten, mitgelieferte Sätze fürs Jahreszeugnis (S5, S14) | Einen Lehrplan mit seinen Sätzen importieren | erledigt |
| 5C | Zeugnistexte je Schüler (S8 bis S12), in Schülerübersicht und Löschung | Einen Text vorschlagen lassen, bearbeiten und speichern | erledigt |
| 5D | Ausgabe je Lerngruppe (S13) | Alle Texte einer Gruppe drucken und kopieren | erledigt |
| 5E | Mitgelieferte Sätze im Präsens fürs Zwischenzeugnis und im Präteritum fürs Jahreszeugnis (S6), "Alle ankreuzen" beim Import | Beide Zeugnisarten mit passenden Sätzen importieren | erledigt |

## 15 Arbeitsregeln für die Umsetzung

Diese Regeln gelten für die Zusammenarbeit beim Programmieren.

- A1: Entscheidungen des Auftraggebers werden immer hinterfragt. Vor der Umsetzung wird geprüft, ob eine Entscheidung die Lösung unnötig verkompliziert, ob Doppelentwicklungen nebeneinander drohen oder ob sie bestehenden Regeln widerspricht. Bedenken werden offen benannt, mit einer einfacheren Alternative.
- A2: Es wird nie einfach losgebaut. Geplante Änderungen werden zuerst vorgestellt: was geändert wird, warum, und welche Dateien betroffen sind. Umgesetzt wird erst nach ausdrücklicher Zustimmung.
- A3: Gearbeitet wird mit Pull Requests. Jede Änderung kommt auf einen eigenen Branch und als Pull Request ins Repository. Der Auftraggeber testet und merged selbst. Es wird nie direkt auf den Hauptbranch geschrieben und nie selbst gemerged.
- A4: Dieses Dokument ist die Grundlage. Weicht eine Umsetzung von einer Regel ab, wird zuerst das Dokument geändert, dann der Code.
- A5: Code, Bezeichner und Kommentare sind englisch. Dokumentation, Oberfläche, Commit-Messages, Pull Requests und Kommunikation sind deutsch. Die Anwendung ist einsprachig deutsch.
