//! Ratings of lesson blocks, notes and the overview of a student against
//! the HTTP API (concept B1 to B9, P5).

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

const SECTION: &str = "/api/own-competencies/sections";

/// A learning group with Anna and Ben, a block on five Mondays from
/// 7 September 2026, and the learning unit A with the competencies 1 to 4.
/// Competency 5 is assigned nowhere.
struct Fixture {
    app: TestApp,
    browser: Browser,
    blocks: Vec<i64>,
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut f = Self {
            app,
            browser,
            blocks: Vec::new(),
        };
        let year = value!({ "name": "kurz", "start_date": "2026-09-07", "end_date": "2026-10-09" });
        f.ok("POST", "/api/school-years", year).await;
        let subject = value!({ "name": "Technik", "short_name": "Te" });
        f.ok("POST", "/api/subjects", subject).await;
        let group = value!({ "name": "7a", "subject_id": 1 });
        f.ok("POST", "/api/school-years/1/learning-groups", group)
            .await;
        let table = value!({ "name": "Plan", "valid_from": "2026-09-07", "cycle_length": 1 });
        f.ok("POST", "/api/school-years/1/timetables", table).await;
        let entries = value!({ "entries": [
            { "learning_group_id": 1, "weekday": 1, "period": 1, "cycle_week": null },
        ]});
        f.ok("PUT", "/api/timetables/1/entries", entries).await;
        f.ok("POST", SECTION, value!({ "title": "Ordnung" })).await;
        for text in ["a.", "b.", "c.", "d.", "e."] {
            let uri = format!("{SECTION}/1/competencies");
            f.ok("POST", &uri, value!({ "text": text })).await;
        }
        let area = value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] });
        f.ok("POST", "/api/topic-areas", area).await;
        for name in ["A", "B"] {
            f.ok(
                "POST",
                "/api/learning-groups/1/learning-units",
                unit(name, value!([1, 2, 3, 4])),
            )
            .await;
        }
        for name in ["Anna", "Ben"] {
            let student = value!({ "first_name": name, "form_of_address": "name_only" });
            f.ok("POST", "/api/school-years/1/students", student).await;
        }
        f.ok(
            "POST",
            "/api/learning-groups/1/members",
            value!({ "student_ids": [1, 2] }),
        )
        .await;
        let list = f
            .ok("GET", "/api/learning-groups/1/lesson-blocks", Value::Null)
            .await;
        f.blocks = list["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|block| block["id"].as_i64().unwrap())
            .collect();
        f
    }

    async fn status(&mut self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let body = (!body.is_null()).then_some(body);
        let response = self.app.send(&mut self.browser, method, uri, body).await;
        let status = response.status();
        if status == StatusCode::NO_CONTENT {
            return (status, Value::Null);
        }
        (status, json(response).await)
    }

    async fn ok(&mut self, method: &str, uri: &str, body: Value) -> Value {
        let (status, answer) = self.status(method, uri, body).await;
        assert!(status.is_success(), "{method} {uri}: {status} {answer}");
        answer
    }

    async fn refused(&mut self, method: &str, uri: &str, body: Value) -> String {
        let (status, answer) = self.status(method, uri, body).await;
        assert!(status.is_client_error(), "{method} {uri}: {status}");
        answer["message"].as_str().unwrap().to_owned()
    }

    fn rating(&self, index: usize) -> String {
        format!("/api/lesson-blocks/{}/rating", self.blocks[index])
    }

    fn record(&self, index: usize) -> String {
        format!("/api/lesson-blocks/{}/record", self.blocks[index])
    }

    async fn hold(&mut self, index: usize, unit: Value, absent: Value) {
        let uri = self.record(index);
        self.ok("PUT", &uri, record(unit, absent)).await;
    }

    async fn show(&mut self, index: usize) -> Value {
        let uri = self.rating(index);
        self.ok("GET", &uri, Value::Null).await
    }
}

fn unit(name: &str, competencies: Value) -> Value {
    value!({ "name": name, "topic_area_id": 1, "kind": "workpiece", "lesson_quota": 3,
        "description": null, "competency_ids": competencies, "technique_ids": [] })
}

fn record(unit: Value, absent: Value) -> Value {
    value!({ "learning_unit_id": unit, "remark": null, "technique_ids": [], "finished": false,
        "absent_student_ids": absent })
}

/// Rows of student, competency and stars.
fn stars(rows: &[(i32, i32, i32)]) -> Value {
    let rows: Vec<_> = rows
        .iter()
        .map(|(student, competency, stars)| {
            value!({ "student_id": student, "competency_id": competency, "stars": stars })
        })
        .collect();
    value!({ "observations": rows })
}

#[tokio::test]
async fn ratings_need_a_session() {
    let app = TestApp::with_account().await;
    for method in ["GET", "PUT", "DELETE"] {
        let uri = "/api/lesson-blocks/1/rating";
        let response = app
            .send(&mut Browser::default(), method, uri, Some(stars(&[])))
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn a_rating_needs_a_record_with_a_learning_unit() {
    let mut f = Fixture::new().await;
    let uri = f.rating(0);
    let message = f.refused("GET", &uri, Value::Null).await;
    assert!(message.contains("Nachweis"), "{message}");
    f.hold(0, Value::Null, value!([])).await;
    let message = f.refused("PUT", &uri, stars(&[(1, 1, 3), (2, 1, 3)])).await;
    assert!(message.contains("ohne Lerneinheit"), "{message}");
    f.refused("GET", "/api/lesson-blocks/99/rating", Value::Null)
        .await;
}

#[tokio::test]
async fn a_rating_is_saved_changed_and_removed_as_a_whole() {
    let mut f = Fixture::new().await;
    f.hold(0, value!(1), value!([])).await;
    let shown = f.show(0).await;
    assert_eq!(shown["rated"], false);
    assert_eq!(shown["focus_ids"], value!([]));
    assert_eq!(shown["competencies"].as_array().unwrap().len(), 4);
    assert_eq!(shown["competencies"][0]["number"], "E1");
    assert_eq!(shown["competencies"][0]["section_title"], "Ordnung");
    assert_eq!(shown["students"].as_array().unwrap().len(), 2);

    let uri = f.rating(0);
    let first = [(1, 1, 5), (2, 1, 3), (1, 3, 3), (2, 3, 1)];
    f.ok("PUT", &uri, stars(&first)).await;
    let shown = f.show(0).await;
    assert_eq!(shown["rated"], true);
    assert_eq!(shown["focus_ids"], value!([1, 3]));
    assert_eq!(shown["observations"], stars(&first)["observations"]);
    let week = f
        .ok(
            "GET",
            "/api/school-years/1/week?day=2026-09-07",
            Value::Null,
        )
        .await;
    let record = &week["days"][0]["blocks"][0]["record"];
    assert_eq!(record["rated_student_ids"], value!([1, 2]));

    let second = [(1, 2, 4), (2, 2, 3)];
    f.ok("PUT", &uri, stars(&second)).await;
    let shown = f.show(0).await;
    assert_eq!(shown["observations"], stars(&second)["observations"]);

    f.ok("DELETE", &uri, Value::Null).await;
    assert_eq!(f.show(0).await["rated"], false);
    f.refused("DELETE", &uri, Value::Null).await;
}

#[tokio::test]
async fn incomplete_or_wrong_ratings_are_refused() {
    let mut f = Fixture::new().await;
    f.hold(0, value!(1), value!([2])).await;
    let uri = f.rating(0);
    let four = [(1, 1, 3), (1, 2, 3), (1, 3, 3), (1, 4, 3)];
    for (bad, part) in [
        (stars(&[]), "1 bis 3 Kompetenzen"),
        (stars(&four), "1 bis 3 Kompetenzen"),
        (stars(&[(1, 1, 0)]), "1 bis 5 Sterne"),
        (stars(&[(1, 1, 6)]), "1 bis 5 Sterne"),
        // Not a competency of the unit.
        (stars(&[(1, 5, 3)]), "Kompetenzen der Lerneinheit"),
        // Ben was missing, and nobody may be left out or named twice.
        (stars(&[(1, 1, 3), (2, 1, 3)]), "Wer da war"),
        (stars(&[(1, 1, 3), (1, 1, 4)]), "Wer da war"),
        (stars(&[(2, 1, 3)]), "Wer da war"),
    ] {
        let message = f.refused("PUT", &uri, bad).await;
        assert!(message.contains(part), "{message}");
    }
    let shown = f.show(0).await;
    assert_eq!(shown["rated"], false);
    assert_eq!(shown["absent_count"], 1);
    f.ok("PUT", &uri, stars(&[(1, 1, 3)])).await;
}

#[tokio::test]
async fn the_last_choice_for_the_unit_is_suggested() {
    let mut f = Fixture::new().await;
    for (index, unit) in [(0, 1), (1, 1), (2, 2), (3, 1), (4, 1)] {
        f.hold(index, value!(unit), value!([])).await;
    }
    let (first, second, other, last) = (f.rating(0), f.rating(1), f.rating(2), f.rating(4));
    f.ok("PUT", &first, stars(&[(1, 1, 3), (2, 1, 3)])).await;
    f.ok(
        "PUT",
        &second,
        stars(&[(1, 2, 3), (2, 2, 3), (1, 3, 3), (2, 3, 3)]),
    )
    .await;
    // Neither another unit nor a later block counts.
    f.ok("PUT", &other, stars(&[(1, 4, 3), (2, 4, 3)])).await;
    f.ok("PUT", &last, stars(&[(1, 4, 3), (2, 4, 3)])).await;
    assert_eq!(f.show(3).await["focus_ids"], value!([2, 3]));

    // Only what can still be chosen is suggested, but a rating keeps its
    // own competencies.
    f.ok("PUT", "/api/learning-units/1", unit("A", value!([1, 3])))
        .await;
    assert_eq!(f.show(3).await["focus_ids"], value!([3]));
    let shown = f.show(1).await;
    assert_eq!(shown["focus_ids"], value!([2, 3]));
    assert_eq!(shown["competencies"].as_array().unwrap().len(), 3);
    f.ok("PUT", &second, stars(&[(1, 2, 5), (2, 2, 3)])).await;
}

#[tokio::test]
async fn a_rating_protects_its_record() {
    let mut f = Fixture::new().await;
    f.hold(0, value!(1), value!([])).await;
    let (uri, record_uri) = (f.rating(0), f.record(0));
    f.ok("PUT", &uri, stars(&[(1, 1, 5), (2, 1, 2)])).await;

    for unit in [value!(2), Value::Null] {
        let message = f
            .refused("PUT", &record_uri, record(unit, value!([])))
            .await;
        assert!(message.contains("bewertet"), "{message}");
    }
    let message = f.refused("DELETE", &record_uri, Value::Null).await;
    assert!(message.contains("bewertet"), "{message}");

    // Who turns out to have been missing loses the stars of this block.
    f.hold(0, value!(1), value!([2])).await;
    let shown = f.show(0).await;
    assert_eq!(shown["observations"], stars(&[(1, 1, 5)])["observations"]);
    // Being there after all does not bring them back.
    f.hold(0, value!(1), value!([])).await;
    let shown = f.show(0).await;
    assert_eq!(shown["students"].as_array().unwrap().len(), 2);
    assert_eq!(shown["observations"].as_array().unwrap().len(), 1);

    f.ok("DELETE", &uri, Value::Null).await;
    f.ok("DELETE", &record_uri, Value::Null).await;
}

#[tokio::test]
async fn observations_never_disappear_unnoticed() {
    let mut f = Fixture::new().await;
    f.hold(0, value!(1), value!([])).await;
    let uri = f.rating(0);
    f.ok("PUT", &uri, stars(&[(1, 1, 3), (2, 1, 3)])).await;

    let late = value!({ "joined_on": "2026-09-08", "left_on": null });
    let message = f
        .refused("PUT", "/api/group-memberships/1", late.clone())
        .await;
    assert!(message.contains(": 07.09.2026. "), "{message}");
    f.refused("DELETE", "/api/group-memberships/1", Value::Null)
        .await;
    let message = f
        .refused("DELETE", "/api/school-years/1/students/1", Value::Null)
        .await;
    assert!(message.contains("vollständig"), "{message}");
    let extent = f.ok("GET", "/api/students/1/deletion", Value::Null).await;
    assert_eq!(extent["observations"], 1);

    // A rated competency stays, even if it is assigned nowhere any more.
    for id in [1, 2] {
        let uri = format!("/api/learning-units/{id}");
        f.ok("PUT", &uri, unit("A", value!([]))).await;
    }
    let competency = "/api/own-competencies/competencies/1";
    let message = f.refused("DELETE", competency, Value::Null).await;
    assert!(message.contains("Bewertung"), "{message}");
    f.refused("DELETE", &format!("{SECTION}/1"), Value::Null)
        .await;

    f.ok("DELETE", "/api/students/1", Value::Null).await;
    assert_eq!(
        f.show(0).await["observations"],
        stars(&[(2, 1, 3)])["observations"]
    );
    f.ok("DELETE", &uri, Value::Null).await;
    f.ok("PUT", "/api/group-memberships/2", late).await;
    f.ok("DELETE", competency, Value::Null).await;
}

#[tokio::test]
async fn the_overview_shows_everything_about_one_student() {
    let mut f = Fixture::new().await;
    let uri = "/api/students/1/overview";
    let response = f.app.get(&mut Browser::default(), uri).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    f.refused("GET", "/api/students/99/overview", Value::Null)
        .await;

    f.hold(0, value!(1), value!([])).await;
    f.hold(1, value!(1), value!([1])).await;
    f.hold(2, value!(1), value!([])).await;
    f.ok("POST", SECTION, value!({ "title": "Sorgfalt" })).await;
    let other = format!("{SECTION}/2/competencies");
    f.ok("POST", &other, value!({ "text": "f." })).await;
    f.ok("PUT", "/api/learning-units/1", unit("A", value!([1, 2, 6])))
        .await;
    // Saved in reverse, listed by date and in the order of the catalog.
    let (first, third) = (f.rating(0), f.rating(2));
    let rows = [(1, 6, 3), (2, 6, 3), (1, 1, 4), (2, 1, 3)];
    f.ok("PUT", &third, stars(&rows)).await;
    let rows = [(1, 2, 3), (2, 2, 1), (1, 1, 5), (2, 1, 2)];
    f.ok("PUT", &first, stars(&rows)).await;

    // The next school year comes first and is still empty.
    let year = value!({ "name": "neu", "start_date": "2027-09-14", "end_date": "2028-07-28" });
    f.ok("POST", "/api/school-years", year).await;
    f.ok("POST", "/api/classes", value!({ "name": "8a" })).await;
    f.ok(
        "POST",
        "/api/school-years/2/students/transfer",
        value!({ "student_ids": [1], "school_class_id": 1 }),
    )
    .await;

    let shown = f.ok("GET", uri, Value::Null).await;
    let (a, b, c) = (f.blocks[0], f.blocks[1], f.blocks[2]);
    assert_eq!(
        shown,
        value!({
            "first_name": "Anna", "last_name": null, "form_of_address": "name_only",
            "years": [
                { "id": 2, "name": "neu", "school_class_name": "8a", "memberships": [],
                    "absences": [], "sections": [], "report_texts": [], "notes": [] },
                { "id": 1, "name": "kurz", "school_class_name": null,
                    "memberships": [
                        { "learning_group_name": "7a", "joined_on": null, "left_on": null }
                    ],
                    "absences": [
                        { "block_id": b, "date": "2026-09-14", "first_period": 1,
                            "duration": 1, "learning_group_name": "7a" }
                    ],
                    "sections": [
                        { "number": "E1", "title": "Ordnung", "competencies": [
                            { "text": "a.", "observations": [
                                { "block_id": a, "date": "2026-09-07", "stars": 5 },
                                { "block_id": c, "date": "2026-09-21", "stars": 4 },
                            ] },
                            { "text": "b.", "observations": [
                                { "block_id": a, "date": "2026-09-07", "stars": 3 },
                            ] },
                        ] },
                        { "number": "E2", "title": "Sorgfalt", "competencies": [
                            { "text": "f.", "observations": [
                                { "block_id": c, "date": "2026-09-21", "stars": 3 },
                            ] },
                        ] },
                    ],
                    "report_texts": [],
                    "notes": [] },
            ]
        })
    );
}

#[tokio::test]
async fn notes_need_a_session() {
    let app = TestApp::with_account().await;
    for (method, uri) in [
        ("GET", "/api/lesson-blocks/1/notes"),
        ("POST", "/api/lesson-blocks/1/notes"),
        ("POST", "/api/students/1/notes"),
        ("PUT", "/api/notes/1"),
        ("DELETE", "/api/notes/1"),
    ] {
        let body = value!({ "student_id": 1, "date": "2026-09-07", "text": "x" });
        let response = app
            .send(&mut Browser::default(), method, uri, Some(body))
            .await;
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {uri}"
        );
    }
}

#[tokio::test]
async fn notes_of_a_block_need_its_record_and_outlive_it() {
    let mut f = Fixture::new().await;
    let uri = format!("/api/lesson-blocks/{}/notes", f.blocks[0]);
    let note = |student: i32, text: &str| value!({ "student_id": student, "text": text });
    let message = f.refused("POST", &uri, note(1, "x")).await;
    assert!(message.contains("Nachweis"), "{message}");
    f.refused("GET", &uri, Value::Null).await;

    // A missing student can have a note as well.
    f.hold(0, value!(1), value!([2])).await;
    f.ok("POST", &uri, note(2, " fehlt oft ")).await;
    f.ok("POST", &uri, note(1, "hilft anderen")).await;
    for (bad, part) in [
        (note(1, "  "), "fehlt"),
        (note(1, &"x".repeat(2001)), "2000"),
        (note(99, "x"), "Lerngruppe"),
    ] {
        let message = f.refused("POST", &uri, bad).await;
        assert!(message.contains(part), "{message}");
    }
    let shown = f.ok("GET", &uri, Value::Null).await;
    assert_eq!(shown["students"].as_array().unwrap().len(), 2);
    assert_eq!(
        shown["notes"],
        value!([
            { "id": 2, "student_id": 1, "text": "hilft anderen" },
            { "id": 1, "student_id": 2, "text": "fehlt oft" },
        ])
    );
    let week = "/api/school-years/1/week?day=2026-09-07";
    let week = f.ok("GET", week, Value::Null).await;
    assert_eq!(week["days"][0]["blocks"][0]["record"]["note_count"], 2);

    // The date stays that of the block while there is one.
    let change = value!({ "date": "2026-09-01", "text": "neu" });
    f.ok("PUT", "/api/notes/2", change.clone()).await;
    let overview = "/api/students/1/overview";
    let shown = f.ok("GET", overview, Value::Null).await;
    assert_eq!(
        shown["years"][0]["notes"],
        value!([{ "id": 2, "date": "2026-09-07", "text": "neu",
            "block_id": f.blocks[0], "learning_group_name": "7a" }])
    );
    let record = f.record(0);
    f.ok("DELETE", &record, Value::Null).await;
    f.ok("PUT", "/api/notes/2", change).await;
    let shown = f.ok("GET", overview, Value::Null).await;
    assert_eq!(
        shown["years"][0]["notes"],
        value!([{ "id": 2, "date": "2026-09-01", "text": "neu",
            "block_id": null, "learning_group_name": null }])
    );
    f.ok("DELETE", "/api/notes/2", Value::Null).await;
    f.refused("DELETE", "/api/notes/2", Value::Null).await;
    f.refused("PUT", "/api/notes/2", value!({ "text": "x" }))
        .await;
}

#[tokio::test]
async fn notes_without_a_block_belong_to_the_school_year_of_their_date() {
    let mut f = Fixture::new().await;
    // An earlier school year with Anna in it.
    let year = value!({ "name": "alt", "start_date": "2025-09-16", "end_date": "2026-07-31" });
    f.ok("POST", "/api/school-years", year).await;
    f.ok(
        "POST",
        "/api/school-years/2/students/transfer",
        value!({ "student_ids": [1], "school_class_id": null }),
    )
    .await;
    let uri = "/api/students/1/notes";
    for date in ["2025-08-01", "2026-08-20", "2026-09-07"] {
        f.ok("POST", uri, value!({ "date": date, "text": date }))
            .await;
    }
    let message = f
        .refused("POST", uri, value!({ "date": "2999-01-01", "text": "x" }))
        .await;
    assert!(message.contains("Zukunft"), "{message}");
    f.refused(
        "POST",
        "/api/students/99/notes",
        value!({ "date": "2026-09-07", "text": "x" }),
    )
    .await;

    let dates = |shown: &Value, year: usize| -> Vec<String> {
        shown["years"][year]["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|note| note["date"].as_str().unwrap().to_owned())
            .collect()
    };
    let overview = "/api/students/1/overview";
    let shown = f.ok("GET", overview, Value::Null).await;
    assert_eq!(dates(&shown, 0), ["2026-09-07"]);
    assert_eq!(dates(&shown, 1), ["2025-08-01", "2026-08-20"]);
    // Another date can move it to another school year.
    let moved = value!({ "date": "2026-07-01", "text": "x" });
    f.ok("PUT", "/api/notes/3", moved).await;
    let shown = f.ok("GET", overview, Value::Null).await;
    assert_eq!(dates(&shown, 0), Vec::<String>::new());

    // Notes never disappear unnoticed.
    let message = f
        .refused("DELETE", "/api/school-years/2/students/1", Value::Null)
        .await;
    assert!(message.contains("Notizen"), "{message}");
    let extent = f.ok("GET", "/api/students/1/deletion", Value::Null).await;
    assert_eq!(extent["notes"], 3);
    let extent = f
        .ok("GET", "/api/school-years/1/deletion", Value::Null)
        .await;
    assert_eq!(extent["notes"], 0);
    f.ok("DELETE", "/api/school-years/2", value!({ "name": "alt" }))
        .await;
    let extent = f.ok("GET", "/api/students/1/deletion", Value::Null).await;
    assert_eq!(extent["notes"], 0);
    f.ok(
        "POST",
        uri,
        value!({ "date": "2026-09-07", "text": "bleibt" }),
    )
    .await;
    f.ok("DELETE", "/api/students/1", Value::Null).await;
}
