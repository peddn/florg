//! Own sections and competencies against the HTTP API.

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use florg::catalog::STARTER_CATALOG;
use serde_json::{Value, json as value};

const OWN: &str = "/api/own-competencies";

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
        if status == StatusCode::NO_CONTENT {
            return Value::Null;
        }
        json(response).await
    }

    async fn get(&mut self, uri: &str) -> Value {
        self.send("GET", uri, Value::Null, StatusCode::OK).await
    }

    async fn add_section(&mut self, title: &str) -> Value {
        let uri = format!("{OWN}/sections");
        let body = value!({ "title": title });
        self.send("POST", &uri, body, StatusCode::CREATED).await
    }

    async fn add_competency(&mut self, section: &Value, text: &str) -> Value {
        let uri = format!("{OWN}/sections/{section}/competencies");
        let body = value!({ "text": text });
        self.send("POST", &uri, body, StatusCode::CREATED).await
    }
}

/// The sections as "number title: text, text".
fn outline(tree: &Value) -> Vec<String> {
    tree["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| {
            let texts: Vec<_> = section["competencies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|competency| competency["text"].as_str().unwrap())
                .collect();
            format!(
                "{} {}: {}",
                section["number"].as_str().unwrap(),
                section["title"].as_str().unwrap(),
                texts.join(", ")
            )
        })
        .collect()
}

#[tokio::test]
async fn endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for (method, uri) in [
        ("GET", "/api/own-competencies"),
        ("POST", "/api/own-competencies/sections"),
        ("PUT", "/api/own-competencies/sections/1"),
        ("DELETE", "/api/own-competencies/sections/1"),
        ("POST", "/api/own-competencies/sections/1/competencies"),
        ("PUT", "/api/own-competencies/competencies/1"),
        ("DELETE", "/api/own-competencies/competencies/1"),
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
async fn sections_and_competencies_are_maintained() {
    let mut s = Session::new().await;
    let ok = StatusCode::OK;
    assert_eq!(outline(&s.get(OWN).await), Vec::<String>::new());

    let tree = s.add_section(" Haltung ").await;
    let first = tree["sections"][0]["id"].clone();
    let tree = s.add_section("Ordnung").await;
    let second = tree["sections"][1]["id"].clone();
    s.add_competency(&first, " räumen auf. ").await;
    let tree = s.add_competency(&first, "sind pünktlich.").await;
    assert_eq!(
        outline(&tree),
        ["E1 Haltung: räumen auf., sind pünktlich.", "E2 Ordnung: "]
    );
    let competency = tree["sections"][0]["competencies"][0]["id"].clone();

    // They can be chosen like any other, but are no imported catalog.
    let trees = s.get("/api/catalogs/trees").await;
    assert_eq!(trees[0]["title"], "Eigene Kompetenzen");
    assert_eq!(s.get("/api/catalogs").await, value!([]));
    let uri = format!("/api/catalogs/{}", trees[0]["id"]);
    s.send("DELETE", &uri, Value::Null, StatusCode::NOT_FOUND)
        .await;

    let section_uri = format!("{OWN}/sections/{first}");
    let body = value!({ "title": "haltung" });
    s.send("PUT", &section_uri, body, ok).await;
    let competency_uri = format!("{OWN}/competencies/{competency}");
    let body = value!({ "text": "räumen gründlich auf." });
    let tree = s.send("PUT", &competency_uri, body, ok).await;
    assert_eq!(
        outline(&tree)[0],
        "E1 haltung: räumen gründlich auf., sind pünktlich."
    );

    let conflict = StatusCode::CONFLICT;
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    for (title, status) in [("ORDNUNG", conflict), (" ", invalid)] {
        let body = value!({ "title": title });
        s.send("PUT", &section_uri, body.clone(), status).await;
        s.send("POST", &format!("{OWN}/sections"), body, status)
            .await;
    }
    for text in [" ".to_owned(), "x".repeat(2001)] {
        let body = value!({ "text": text });
        s.send("PUT", &competency_uri, body, invalid).await;
    }

    // Nothing that is assigned can be deleted (D-K9).
    let area = value!({ "name": "Holz", "competency_ids": [competency], "technique_ids": [] });
    let area = s
        .send("POST", "/api/topic-areas", area, StatusCode::CREATED)
        .await;
    for uri in [&section_uri, &competency_uri] {
        s.send("DELETE", uri, Value::Null, conflict).await;
    }
    let uri = format!("/api/topic-areas/{}", area["id"]);
    s.send("DELETE", &uri, Value::Null, StatusCode::NO_CONTENT)
        .await;
    let tree = s.send("DELETE", &competency_uri, Value::Null, ok).await;
    assert_eq!(outline(&tree)[0], "E1 haltung: sind pünktlich.");
    s.send("DELETE", &section_uri, Value::Null, ok).await;

    // A gap does not disturb the numbers.
    let tree = s.add_section("Neu").await;
    assert_eq!(outline(&tree), ["E2 Ordnung: ", "E3 Neu: "]);
    let uri = format!("{OWN}/sections/{second}");
    let tree = s.send("DELETE", &uri, Value::Null, ok).await;
    assert_eq!(outline(&tree), ["E3 Neu: "]);
}

#[tokio::test]
async fn imported_catalogs_stay_unchanged() {
    let mut s = Session::new().await;
    s.add_section("Haltung").await;
    let body = value!({ "json": STARTER_CATALOG, "dry_run": false });
    s.send("POST", "/api/catalogs/import", body, StatusCode::OK)
        .await;
    let list = s.get("/api/catalogs").await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let tree = s.get(&format!("/api/catalogs/{}", list[0]["id"])).await;
    let section = &tree["sections"][0]["sections"][0]["sections"][0];
    let missing = StatusCode::NOT_FOUND;

    let uri = format!("{OWN}/sections/{}", section["id"]);
    let title = value!({ "title": "Neu" });
    s.send("PUT", &uri, title, missing).await;
    s.send("DELETE", &uri, Value::Null, missing).await;
    let text = value!({ "text": "sägen." });
    let below = format!("{uri}/competencies");
    s.send("POST", &below, text.clone(), missing).await;
    let uri = format!("{OWN}/competencies/{}", section["competencies"][0]["id"]);
    s.send("PUT", &uri, text, missing).await;
    s.send("DELETE", &uri, Value::Null, missing).await;

    // A file cannot take the place of the own competencies.
    let mut file: Value = serde_json::from_str(STARTER_CATALOG).unwrap();
    file["key"] = value!("own");
    let body = value!({ "json": file.to_string(), "dry_run": true });
    let result = s
        .send("POST", "/api/catalogs/import", body, StatusCode::OK)
        .await;
    assert!(result["errors"].to_string().contains("reserviert"));
}
