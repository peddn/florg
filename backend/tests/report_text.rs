//! Report texts against the HTTP API (concept S7b to S12a).

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

const SECTION: &str = "/api/own-competencies/sections";
/// Texts of the first group for the whole school year.
const YEAR: &str = "/api/learning-groups/1/report-texts/2";
/// Texts of the first group for the first term.
const TERM: &str = "/api/learning-groups/1/report-texts/1";

/// Two groups in "Technik" and one in "Werken", each with a block a week in
/// five weeks from 7 September 2026. The first term ends after the second
/// week. Anna and Ben are in all groups. The sections "Ordnung" and
/// "Sorgfalt" have one competency each.
struct Fixture {
    app: TestApp,
    browser: Browser,
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut f = Self { app, browser };
        let year = value!({ "name": "kurz", "start_date": "2026-09-07",
            "end_date": "2026-10-09", "first_term_end": "2026-09-18" });
        f.ok("POST", "/api/school-years", year).await;
        for (name, short) in [("Technik", "Te"), ("Werken", "We")] {
            let subject = value!({ "name": name, "short_name": short });
            f.ok("POST", "/api/subjects", subject).await;
        }
        for title in ["Ordnung", "Sorgfalt"] {
            let section = f.ok("POST", SECTION, value!({ "title": title })).await;
            let id = &section["sections"].as_array().unwrap().last().unwrap()["id"];
            let uri = format!("{SECTION}/{id}/competencies");
            f.ok("POST", &uri, value!({ "text": "a." })).await;
        }
        let area = value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] });
        f.ok("POST", "/api/topic-areas", area).await;
        for (name, form) in [("Anna", "she"), ("Ben", "name_only")] {
            let student = value!({ "first_name": name, "form_of_address": form });
            f.ok("POST", "/api/school-years/1/students", student).await;
        }
        for (id, name, subject) in [(1, "7a", 1), (2, "7b", 1), (3, "7c", 2)] {
            let group = value!({ "name": name, "subject_id": subject });
            f.ok("POST", "/api/school-years/1/learning-groups", group)
                .await;
            let uri = format!("/api/learning-groups/{id}");
            let unit = value!({ "name": "A", "topic_area_id": 1, "kind": "workpiece",
                "lesson_quota": 3, "description": null, "competency_ids": [1, 2],
                "technique_ids": [] });
            f.ok("POST", &format!("{uri}/learning-units"), unit).await;
            let members = value!({ "student_ids": [1, 2] });
            f.ok("POST", &format!("{uri}/members"), members).await;
        }
        let table = value!({ "name": "Plan", "valid_from": "2026-09-07", "cycle_length": 1 });
        f.ok("POST", "/api/school-years/1/timetables", table).await;
        let entries: Vec<_> = (1..=3)
            .map(|id| {
                value!({ "learning_group_id": id, "weekday": id, "period": 1,
                    "cycle_week": null })
            })
            .collect();
        f.ok(
            "PUT",
            "/api/timetables/1/entries",
            value!({ "entries": entries }),
        )
        .await;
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

    async fn get(&mut self, uri: &str) -> Value {
        self.ok("GET", uri, Value::Null).await
    }

    async fn refused(&mut self, method: &str, uri: &str, body: Value) -> String {
        let (status, answer) = self.status(method, uri, body).await;
        assert!(status.is_client_error(), "{method} {uri}: {status}");
        answer["message"].as_str().unwrap().to_owned()
    }

    /// Rates the n-th block of a group: Anna gets the stars, Ben always 3.
    async fn rate(&mut self, group: i32, index: usize, competency: i32, stars: i32) {
        let list = self
            .get(&format!("/api/learning-groups/{group}/lesson-blocks"))
            .await;
        let uri = format!("/api/lesson-blocks/{}", list["blocks"][index]["id"]);
        let record = value!({ "learning_unit_id": group, "remark": null, "technique_ids": [],
            "finished": false, "absent_student_ids": [] });
        self.ok("PUT", &format!("{uri}/record"), record).await;
        let rows = value!({ "observations": [
            { "student_id": 1, "competency_id": competency, "stars": stars },
            { "student_id": 2, "competency_id": competency, "stars": 3 },
        ]});
        self.ok("PUT", &format!("{uri}/rating"), rows).await;
    }

    async fn phrases(&mut self, section: i32, texts: Value) {
        let uri = format!("/api/report-types/2/sections/{section}/phrases");
        self.ok("PUT", &uri, value!({ "texts": texts })).await;
    }
}

#[tokio::test]
async fn endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let student = format!("{YEAR}/1");
    let compose = format!("{student}/compose");
    for (method, uri) in [
        ("GET", YEAR),
        ("GET", &student),
        ("PUT", &student),
        ("DELETE", &student),
        ("POST", &compose),
    ] {
        let response = app.send(&mut Browser::default(), method, uri, None).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn the_suggestion_counts_the_subject_within_the_period() {
    let mut f = Fixture::new().await;
    // "Ordnung": twice in the first term, once later in the other group.
    f.rate(1, 0, 1, 5).await;
    f.rate(1, 1, 1, 4).await;
    f.rate(2, 3, 1, 5).await;
    // "Sorgfalt": twice here, and once in another subject.
    f.rate(1, 2, 2, 1).await;
    f.rate(1, 3, 2, 1).await;
    f.rate(3, 0, 2, 5).await;

    let draft = f.get(&format!("{YEAR}/1")).await;
    assert_eq!(draft["text"], Value::Null);
    let sections = draft["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0]["number"], "E1");
    assert_eq!(sections[0]["stars"], value!([0, 0, 0, 1, 2]));
    assert_eq!(sections[0]["level"], 5);
    assert_eq!(sections[1]["stars"], value!([2, 0, 0, 0, 0]));
    // Two observations are fewer than the report type wants.
    assert_eq!(
        draft["suggestion"],
        value!([{ "section_id": sections[0]["id"], "level": 5 }])
    );

    let draft = f.get(&format!("{TERM}/1")).await;
    assert_eq!(draft["sections"][0]["stars"], value!([0, 0, 0, 1, 1]));
    assert_eq!(draft["sections"][0]["level"], 5);
    assert_eq!(draft["sections"][1]["level"], Value::Null);
    assert_eq!(draft["suggestion"], value!([]));
}

#[tokio::test]
async fn a_text_is_composed_from_the_phrases() {
    let mut f = Fixture::new().await;
    let texts = value!([
        null,
        null,
        "{Name} räumt {seinen/ihren} Platz auf.",
        null,
        null
    ]);
    f.phrases(1, texts).await;
    let texts = value!([
        "{Name} eilt.",
        null,
        "{Name} achtet auf {sich/sich/sich}.",
        null,
        null
    ]);
    f.phrases(2, texts).await;

    let draft = f.get(&format!("{YEAR}/2")).await;
    assert_eq!(
        draft["sections"][0]["sentences"],
        value!([
            null,
            null,
            "Ben räumt [seinen/ihren] Platz auf.",
            null,
            null
        ])
    );

    let uri = format!("{YEAR}/1/compose");
    // The order is that of the choices, and a missing phrase is left out.
    let choices = value!({ "choices": [
        { "section_id": 2, "level": 3 },
        { "section_id": 1, "level": 4 },
        { "section_id": 1, "level": 3 },
    ]});
    let composed = f.ok("POST", &uri, choices.clone()).await;
    assert_eq!(
        composed["text"],
        "Anna achtet auf sich. Sie räumt ihren Platz auf."
    );
    let composed = f.ok("POST", &format!("{YEAR}/2/compose"), choices).await;
    assert_eq!(
        composed["text"],
        "Ben achtet auf sich. Ben räumt [seinen/ihren] Platz auf."
    );
    for level in [0, 2, 6] {
        let choices = value!({ "choices": [{ "section_id": 1, "level": level }] });
        let message = f.refused("POST", &uri, choices).await;
        assert!(message.contains("keinen Satz"), "{message}");
    }
    // Nothing was saved.
    assert_eq!(f.get(&format!("{YEAR}/1")).await["text"], Value::Null);
}

#[tokio::test]
async fn a_text_is_saved_per_subject_and_report_type() {
    let mut f = Fixture::new().await;
    let uri = format!("{YEAR}/1");
    f.refused("PUT", &uri, value!({ "text": "  " })).await;
    let long = "x".repeat(5001);
    f.refused("PUT", &uri, value!({ "text": long })).await;
    f.refused("DELETE", &uri, Value::Null).await;
    f.ok("PUT", &uri, value!({ "text": "Eins." })).await;
    f.ok("PUT", &uri, value!({ "text": " Zwei. " })).await;
    assert_eq!(f.get(&uri).await["text"], "Zwei.");

    let list = f.get(YEAR).await;
    assert_eq!(list["learning_group_name"], "7a");
    assert_eq!(list["subject_name"], "Technik");
    assert_eq!(list["school_year_name"], "kurz");
    assert_eq!(list["report_type_name"], "Jahreszeugnis");
    assert_eq!(list["students"][0]["first_name"], "Anna");
    assert_eq!(list["students"][0]["text"], "Zwei.");
    assert_eq!(list["students"][1]["text"], Value::Null);
    // The same text in the other group of the subject, none elsewhere.
    let other = "/api/learning-groups/2/report-texts/2/1";
    assert_eq!(f.get(other).await["text"], "Zwei.");
    let werken = "/api/learning-groups/3/report-texts/2/1";
    assert_eq!(f.get(werken).await["text"], Value::Null);
    assert_eq!(f.get(&format!("{TERM}/1")).await["text"], Value::Null);

    let overview = f.get("/api/students/1/overview").await;
    assert_eq!(
        overview["years"][0]["report_texts"],
        value!([{ "report_type_name": "Jahreszeugnis", "subject_name": "Technik",
            "text": "Zwei." }])
    );

    // It holds its report type and its student (D-Z14).
    let message = f
        .refused("DELETE", "/api/report-types/2", Value::Null)
        .await;
    assert!(message.contains("Zeugnistexte"), "{message}");
    let message = f
        .refused("DELETE", "/api/school-years/1/students/1", Value::Null)
        .await;
    assert!(message.contains("Zeugnistexte"), "{message}");

    f.ok("DELETE", &uri, Value::Null).await;
    assert_eq!(f.get(&uri).await["text"], Value::Null);
    f.ok("DELETE", "/api/report-types/2", Value::Null).await;

    for uri in [
        "/api/learning-groups/1/report-texts/99",
        "/api/learning-groups/99/report-texts/1",
        "/api/learning-groups/1/report-texts/1/99",
    ] {
        f.refused("GET", uri, Value::Null).await;
    }
}

#[tokio::test]
async fn a_subject_with_texts_is_kept() {
    let mut f = Fixture::new().await;
    let uri = "/api/learning-groups/3/report-texts/2/1";
    f.ok("PUT", uri, value!({ "text": "Eins." })).await;
    let group = value!({ "name": "7c", "subject_id": 1 });
    f.ok("PUT", "/api/learning-groups/3", group).await;
    let message = f.refused("DELETE", "/api/subjects/2", Value::Null).await;
    assert!(message.contains("Zeugnistexte"), "{message}");
}

#[tokio::test]
async fn notes_and_students_follow_the_period() {
    let mut f = Fixture::new().await;
    for (date, text) in [("2026-09-10", "früh"), ("2026-09-25", "spät")] {
        let note = value!({ "date": date, "text": text });
        f.ok("POST", "/api/students/1/notes", note).await;
    }
    let notes = f.get(&format!("{TERM}/1")).await["notes"].clone();
    assert_eq!(notes.as_array().unwrap().len(), 1);
    assert_eq!(notes[0]["text"], "früh");
    assert_eq!(notes[0]["learning_group_name"], Value::Null);
    let notes = f.get(&format!("{YEAR}/1")).await["notes"].clone();
    assert_eq!(notes.as_array().unwrap().len(), 2);

    // Ben joins after the first term, Anna leaves.
    let detail = f.get("/api/learning-groups/1").await;
    let (anna, ben) = (&detail["members"][0]["id"], &detail["members"][1]["id"]);
    let period = value!({ "joined_on": null, "left_on": "2026-09-25" });
    f.ok("PUT", &format!("/api/group-memberships/{anna}"), period)
        .await;
    let period = value!({ "joined_on": "2026-09-21", "left_on": null });
    f.ok("PUT", &format!("/api/group-memberships/{ben}"), period)
        .await;
    let students = f.get(TERM).await["students"].clone();
    assert_eq!(students.as_array().unwrap().len(), 1);
    assert_eq!(students[0]["left_on"], "2026-09-25");
    let students = f.get(YEAR).await["students"].clone();
    assert_eq!(students.as_array().unwrap().len(), 2);
}
