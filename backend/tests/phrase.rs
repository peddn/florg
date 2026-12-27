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
        ("POST", "/api/report-types/1/phrases/copy"),
        ("POST", "/api/phrases/export"),
        ("POST", "/api/phrases/import"),
        ("GET", "/api/phrases/included"),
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

/// Texts of a section with the given number, or null if it is not listed.
fn texts(catalogs: &Value, number: &str) -> Value {
    catalogs
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|catalog| catalog["sections"].as_array().unwrap())
        .find(|section| section["number"] == number)
        .map_or(Value::Null, |section| section["texts"].clone())
}

fn import(json: &str, dry_run: bool, replace: Value) -> Value {
    value!({ "json": json, "dry_run": dry_run, "replace": replace })
}

const IMPORT: &str = "/api/phrases/import";
const EXPORT: &str = "/api/phrases/export";

#[tokio::test]
async fn a_curriculum_brings_its_phrases_on_request() {
    let mut s = Session::new().await;
    let uri = "/api/catalogs/import";
    let mut body = value!({ "json": STARTER_CATALOG, "dry_run": true, "with_phrases": true });
    let preview = s.send("POST", uri, body.clone(), OK).await;
    assert_eq!(preview["included_phrase_count"], 130);
    assert_eq!(s.get(TYPES).await[1]["phrase_count"], 0);
    let included = s.get("/api/phrases/included").await;
    assert_eq!(included[0]["catalog_exists"], false);
    assert_eq!(included[0]["phrase_count"], 130);

    // Without the curriculum its phrases are left out.
    let json = included[0]["json"].as_str().unwrap().to_owned();
    let result = s
        .send("POST", IMPORT, import(&json, true, value!([])), OK)
        .await;
    assert_eq!(result["new_count"], 0);
    assert_eq!(result["skipped_count"], 130);
    assert_eq!(result["missing_catalogs"][0]["title"], included[0]["title"]);

    body["dry_run"] = value!(false);
    s.send("POST", uri, body, OK).await;
    let types = s.get(TYPES).await;
    assert_eq!(types[0]["phrase_count"], 65);
    assert_eq!(types[1]["phrase_count"], 65);
    let included = s.get("/api/phrases/included").await;
    assert_eq!(included[0]["catalog_exists"], true);
}

#[tokio::test]
async fn an_import_fills_gaps_and_replaces_only_what_is_chosen() {
    let mut s = Session::new().await;
    let body = value!({ "json": STARTER_CATALOG, "dry_run": false, "with_phrases": true });
    s.send("POST", "/api/catalogs/import", body, OK).await;
    let included = s.get("/api/phrases/included").await;
    let json = included[0]["json"].as_str().unwrap().to_owned();
    let catalogs = s.get(&format!("{TYPES}/2/phrases")).await;
    let section = catalogs[0]["sections"][0].clone();
    let number = section["number"].as_str().unwrap();
    let original = section["texts"].clone();

    // One gap and two phrases of the teacher.
    let mut own = original.clone();
    own[0] = Value::Null;
    own[1] = value!("{Name} zwei.");
    own[2] = value!("{Name} drei.");
    s.save(&value!(2), &section["id"], own, OK).await;

    let preview = s
        .send("POST", IMPORT, import(&json, true, value!([])), OK)
        .await;
    assert_eq!(preview["imported"], false);
    assert_eq!(preview["new_count"], 1);
    assert_eq!(preview["same_count"], 127);
    let conflicts = preview["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0]["current"], "{Name} zwei.");
    assert_eq!(conflicts[0]["new"], original[1]);
    assert_eq!(conflicts[0]["level"], 2);

    let chosen = value!([conflicts[1]["index"]]);
    let result = s
        .send("POST", IMPORT, import(&json, false, chosen), OK)
        .await;
    assert_eq!(result["imported"], true);
    let catalogs = s.get(&format!("{TYPES}/2/phrases")).await;
    let mut expected = original;
    expected[1] = value!("{Name} zwei.");
    assert_eq!(texts(&catalogs, number), expected);
}

#[tokio::test]
async fn an_export_moves_to_another_instance() {
    let mut s = Session::new().await;
    let body = value!({ "json": STARTER_CATALOG, "dry_run": false });
    s.send("POST", "/api/catalogs/import", body.clone(), OK)
        .await;
    let own = s.own_section("Ordnung").await;
    let mine = value!([null, null, "{Name} hilft.", null, null]);
    let nothing = value!({ "report_type_ids": [1, 2] });
    s.send("POST", EXPORT, nothing, INVALID).await;
    let internship = s.send("POST", TYPES, input("Praktikum"), CREATED).await;
    for kind in [&value!(1), &internship["id"]] {
        s.save(kind, &own, mine.clone(), OK).await;
        s.save(kind, &value!(1), mine.clone(), OK).await;
    }
    let ids = value!({ "report_type_ids": [1, internship["id"]] });
    let file = s.send("POST", EXPORT, ids, OK).await;
    assert_eq!(file["catalogs"].as_array().unwrap().len(), 1);
    let unknown = value!({ "report_type_ids": [99] });
    s.send("POST", EXPORT, unknown, NOT_FOUND).await;

    // The other instance has neither the section nor the report type.
    let mut other = Session::new().await;
    other.send("POST", "/api/catalogs/import", body, OK).await;
    let json = file.to_string();
    let preview = other
        .send("POST", IMPORT, import(&json, true, value!([])), OK)
        .await;
    assert_eq!(preview["new_count"], 4);
    assert_eq!(preview["new_report_types"], value!(["Praktikum"]));
    assert_eq!(preview["new_own_sections"], value!(["Ordnung"]));
    assert_eq!(other.get(TYPES).await.as_array().unwrap().len(), 2);
    other
        .send("POST", IMPORT, import(&json, false, value!([])), OK)
        .await;
    let types = other.get(TYPES).await;
    assert_eq!(types[2]["name"], "Praktikum");
    assert_eq!(types[2]["sentence_count"], 5);
    assert_eq!(types[2]["phrase_count"], 2);
    let catalogs = other.get(&format!("{TYPES}/3/phrases")).await;
    assert_eq!(texts(&catalogs, "E1"), mine);

    // Nothing is left to do, and a second export is the same file.
    let again = other
        .send("POST", IMPORT, import(&json, false, value!([])), OK)
        .await;
    assert_eq!(again["new_count"], 0);
    assert_eq!(again["same_count"], 4);
    let ids = value!({ "report_type_ids": [1, 3] });
    assert_eq!(other.send("POST", EXPORT, ids, OK).await, file);

    // A file with an error changes nothing.
    let broken = json.replace("{Name} hilft.", "{Vorname} hilft.");
    let result = other
        .send("POST", IMPORT, import(&broken, false, value!([])), OK)
        .await;
    assert_eq!(result["imported"], false);
    assert_eq!(result["errors"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn phrases_are_copied_into_empty_places() {
    let mut s = Session::new().await;
    let own = s.own_section("Ordnung").await;
    let (first, second) = (value!(1), value!(2));
    let source = value!(["{Name} eins.", "{Name} zwei.", null, null, null]);
    let target = value!([null, "{Name} bleibt.", null, "{Name} vier.", null]);
    s.save(&second, &own, source.clone(), OK).await;
    s.save(&first, &own, target, OK).await;

    let uri = format!("{TYPES}/1/phrases/copy");
    let result = s.send("POST", &uri, value!({ "from_id": 2 }), OK).await;
    assert_eq!(result["copied_count"], 1);
    let copied = s.get(&format!("{TYPES}/1/phrases")).await;
    assert_eq!(
        texts(&copied, "E1"),
        value!(["{Name} eins.", "{Name} bleibt.", null, "{Name} vier.", null])
    );
    let kept = s.get(&format!("{TYPES}/2/phrases")).await;
    assert_eq!(texts(&kept, "E1"), source);

    s.send("POST", &uri, value!({ "from_id": 1 }), INVALID)
        .await;
    s.send("POST", &uri, value!({ "from_id": 99 }), NOT_FOUND)
        .await;
}
