//! Report types and phrases against the HTTP API.

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use florg::catalog::STARTER_CATALOG;
use serde_json::{Value, json as value};

const TYPES: &str = "/api/report-types";
const OWN: &str = "/api/own-competencies";
const OK: StatusCode = StatusCode::OK;
const CREATED: StatusCode = StatusCode::CREATED;
const NO_CONTENT: StatusCode = StatusCode::NO_CONTENT;
const NOT_FOUND: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const INVALID: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

struct Session {
    app: TestApp,
    browser: Browser,
}

impl Session {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        Self { app, browser }
    }

    /// Sends a request, checks the status and returns the answer, if any.
    async fn send(&mut self, method: &str, uri: &str, body: Value, status: StatusCode) -> Value {
        let response = self
            .app
            .send(&mut self.browser, method, uri, Some(body))
            .await;
        assert_eq!(response.status(), status, "{method} {uri}");
        if status == NO_CONTENT {
            return Value::Null;
        }
        json(response).await
    }

    async fn get(&mut self, uri: &str) -> Value {
        self.send("GET", uri, Value::Null, OK).await
    }

    /// Creates an own section with a competency and returns its id.
    async fn own_section(&mut self, title: &str) -> Value {
        let uri = format!("{OWN}/sections");
        let tree = self
            .send("POST", &uri, value!({ "title": title }), CREATED)
            .await;
        let id = tree["sections"].as_array().unwrap().last().unwrap()["id"].clone();
        let uri = format!("{uri}/{id}/competencies");
        self.send("POST", &uri, value!({ "text": "räumen auf." }), CREATED)
            .await;
        id
    }

    async fn save(
        &mut self,
        kind: &Value,
        section: &Value,
        texts: Value,
        status: StatusCode,
    ) -> Value {
        let uri = format!("{TYPES}/{kind}/sections/{section}/phrases");
        self.send("PUT", &uri, value!({ "texts": texts }), status)
            .await
    }
}

fn input(name: &str) -> Value {
    value!({ "name": name, "period": "school_year", "sentence_count": 5, "min_observations": 2 })
}

#[tokio::test]
async fn endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for (method, uri) in [
        ("GET", "/api/report-types"),
        ("POST", "/api/report-types"),
        ("PUT", "/api/report-types/1"),
        ("DELETE", "/api/report-types/1"),
        ("GET", "/api/report-types/1/phrases"),
        ("PUT", "/api/report-types/1/sections/1/phrases"),
        ("GET", "/api/phrases/preview?text=x"),
    ] {
        let response = app.send(&mut browser, method, uri, None).await;
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {uri}"
        );
    }
}

#[tokio::test]
async fn report_types_are_maintained() {
    let mut s = Session::new().await;
    let list = s.get(TYPES).await;
    assert_eq!(
        list,
        value!([
            { "id": 1, "name": "Zwischenzeugnis", "period": "first_term",
              "sentence_count": 6, "min_observations": 3, "phrase_count": 0 },
            { "id": 2, "name": "Jahreszeugnis", "period": "school_year",
              "sentence_count": 6, "min_observations": 3, "phrase_count": 0 },
        ])
    );

    let created = s.send("POST", TYPES, input(" Praktikum "), CREATED).await;
    assert_eq!(created["name"], "Praktikum");
    let uri = format!("{TYPES}/{}", created["id"]);
    let changed = s.send("PUT", &uri, input("Praktikumszeugnis"), OK).await;
    assert_eq!(changed["name"], "Praktikumszeugnis");

    s.send("POST", TYPES, input("jahreszeugnis"), CONFLICT)
        .await;
    s.send("PUT", &uri, input("Jahreszeugnis"), CONFLICT).await;
    s.send("POST", TYPES, input(" "), INVALID).await;
    for (field, wrong) in [
        ("sentence_count", 0),
        ("sentence_count", 21),
        ("min_observations", 0),
        ("min_observations", 51),
    ] {
        let mut body = input("Neu");
        body[field] = value!(wrong);
        s.send("POST", TYPES, body, INVALID).await;
    }

    s.send("DELETE", &uri, Value::Null, NO_CONTENT).await;
    s.send("DELETE", &uri, Value::Null, NOT_FOUND).await;
    assert_eq!(s.get(TYPES).await, list);
}

#[tokio::test]
async fn phrases_are_saved_per_section_and_report_type() {
    let mut s = Session::new().await;
    let body = value!({ "json": STARTER_CATALOG, "dry_run": false });
    s.send("POST", "/api/catalogs/import", body, OK).await;
    let own = s.own_section("Ordnung").await;
    let (first, second) = (value!(1), value!(2));

    let catalogs = s.get(&format!("{TYPES}/2/phrases")).await;
    let catalogs = catalogs.as_array().unwrap();
    assert_eq!(catalogs.len(), 2);
    let sections = catalogs[0]["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 13);
    assert_eq!(sections[0]["number"], "1.2.1");
    assert_eq!(sections[0]["texts"], value!([null, null, null, null, null]));
    assert_eq!(catalogs[1]["sections"][0]["number"], "E1");
    let official = sections[0]["id"].clone();

    let texts = value!([
        null,
        " ",
        " {Name} räumt {seinen/ihren} Platz auf. ",
        null,
        ""
    ]);
    let clean = value!([
        null,
        null,
        "{Name} räumt {seinen/ihren} Platz auf.",
        null,
        null
    ]);
    assert_eq!(s.save(&second, &own, texts.clone(), OK).await, clean);
    s.save(&second, &official, texts.clone(), OK).await;
    s.save(&first, &own, value!(["a", "b", null, null, null]), OK)
        .await;
    let year = s.get(&format!("{TYPES}/2/phrases")).await;
    assert_eq!(year[1]["sections"][0]["texts"], clean);
    let counts = |list: &Value| [0, 1].map(|index| list[index]["phrase_count"].clone());
    assert_eq!(counts(&s.get(TYPES).await), [2, 2]);

    // One faulty phrase keeps all from being saved (D-Z2).
    let faulty = value!(["neu", null, null, "{Vorname} sägt", null]);
    let error = s.save(&second, &own, faulty, INVALID).await;
    let message = error["message"].as_str().unwrap();
    assert!(message.starts_with("4 Sterne: "), "{message}");
    let long = value!(["x".repeat(501), null, null, null, null]);
    s.save(&second, &own, long, INVALID).await;
    let year = s.get(&format!("{TYPES}/2/phrases")).await;
    assert_eq!(year[1]["sections"][0]["texts"], clean);

    s.save(&value!(99), &own, texts.clone(), NOT_FOUND).await;
    s.save(&second, &value!(9999), texts, NOT_FOUND).await;

    // Phrases go with their section, catalog or report type (D-Z3).
    let tree = s.get(OWN).await;
    assert_eq!(tree["sections"][0]["phrase_count"], 3);
    let uri = format!("{OWN}/sections/{own}");
    s.send("DELETE", &uri, Value::Null, OK).await;
    assert_eq!(counts(&s.get(TYPES).await), [0, 1]);
    let list = s.get("/api/catalogs").await;
    assert_eq!(list[0]["phrase_count"], 1);
    let uri = format!("/api/catalogs/{}", list[0]["id"]);
    s.send("DELETE", &uri, Value::Null, NO_CONTENT).await;
    assert_eq!(counts(&s.get(TYPES).await), [0, 0]);

    let own = s.own_section("Ordnung").await;
    s.save(&second, &own, value!(["a", null, null, null, null]), OK)
        .await;
    s.send("DELETE", &format!("{TYPES}/2"), Value::Null, NO_CONTENT)
        .await;
    assert_eq!(s.get(OWN).await["sections"][0]["phrase_count"], 0);
}

#[tokio::test]
async fn the_preview_shows_every_form_of_address() {
    let mut s = Session::new().await;
    // "{Name} hält {seinen/ihren} Platz sauber."
    let uri =
        "/api/phrases/preview?text=%7BName%7D%20h%C3%A4lt%20%7Bseinen/ihren%7D%20Platz%20sauber.";
    let preview = s.get(uri).await;
    assert_eq!(preview["error"], Value::Null);
    assert_eq!(
        preview["lines"],
        value!([
            { "form_of_address": "he", "first": "Umut hält seinen Platz sauber.",
              "later": "Er hält seinen Platz sauber." },
            { "form_of_address": "she", "first": "Yasmin hält ihren Platz sauber.",
              "later": "Sie hält ihren Platz sauber." },
            { "form_of_address": "name_only", "first": "Kim hält [seinen/ihren] Platz sauber.",
              "later": "Kim hält [seinen/ihren] Platz sauber." },
        ])
    );
    let preview = s.get("/api/phrases/preview?text=%7BVorname%7D").await;
    assert_eq!(preview["lines"], value!([]));
    assert!(preview["error"].as_str().unwrap().contains("{Vorname}"));
}
