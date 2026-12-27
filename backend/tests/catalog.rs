//! Catalogs of competencies against the HTTP API.

mod common;

use axum::{
    body::Body,
    http::{Response, StatusCode},
};
use common::{Browser, TestApp, json};
use florg::{
    catalog::STARTER_CATALOG,
    entity::{competency, section},
};
use sea_orm::{EntityTrait, PaginatorTrait};
use serde_json::{Value, json as value};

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

    async fn request(&mut self, method: &str, uri: &str, body: Option<Value>) -> Response<Body> {
        self.app.send(&mut self.browser, method, uri, body).await
    }

    async fn get(&mut self, uri: &str) -> Value {
        let response = self.request("GET", uri, None).await;
        assert_eq!(response.status(), StatusCode::OK, "GET {uri}");
        json(response).await
    }

    async fn import(&mut self, file: &str, dry_run: bool) -> Value {
        let body = value!({ "json": file, "dry_run": dry_run });
        let response = self
            .request("POST", "/api/catalogs/import", Some(body))
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        json(response).await
    }
}

#[tokio::test]
async fn catalog_endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for (method, uri) in [
        ("GET", "/api/catalogs"),
        ("POST", "/api/catalogs/import"),
        ("GET", "/api/catalogs/1"),
        ("DELETE", "/api/catalogs/1"),
        ("GET", "/api/catalogs/trees"),
        ("GET", "/api/catalogs/included"),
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
async fn starter_catalog_is_previewed_imported_and_deleted() {
    let mut session = Session::new().await;

    let preview = session.import(STARTER_CATALOG, true).await;
    assert_eq!(preview["imported"], false);
    assert_eq!(preview["errors"], value!([]));
    assert_eq!(preview["catalog"]["section_count"], 13);
    assert_eq!(preview["catalog"]["competency_count"], 60);
    assert_eq!(session.get("/api/catalogs").await, value!([]));

    let result = session.import(STARTER_CATALOG, false).await;
    assert_eq!(result["imported"], true);
    let list = session.get("/api/catalogs").await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["section_count"], 13);
    assert_eq!(list[0]["competency_count"], 60);

    // The tree keeps the order of the file.
    let uri = format!("/api/catalogs/{}", list[0]["id"]);
    let tree = session.get(&uri).await;
    let technik = &tree["sections"][0]["sections"][2];
    assert_eq!(technik["number"], "1.5");
    let arbeiten = &technik["sections"][1];
    assert_eq!(arbeiten["title"], "Arbeiten");
    assert_eq!(arbeiten["competencies"].as_array().unwrap().len(), 3);
    assert!(arbeiten["competencies"][0]["id"].is_i64());
    assert!(
        arbeiten["competencies"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("führen ausgewählte Fertigungsverfahren")
    );
    assert_eq!(tree["sections"][1]["sections"][3]["number"], "5.4");

    // A second import changes nothing (D-K5).
    let again = session.import(STARTER_CATALOG, false).await;
    assert_eq!(again["imported"], false);
    assert_eq!(again["errors"].as_array().unwrap().len(), 1);
    assert_eq!(
        competency::Entity::find()
            .count(&session.app.db)
            .await
            .unwrap(),
        60
    );

    let response = session.request("DELETE", &uri, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        section::Entity::find()
            .count(&session.app.db)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        competency::Entity::find()
            .count(&session.app.db)
            .await
            .unwrap(),
        0
    );
    let response = session.request("DELETE", &uri, None).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn included_curricula_are_offered_until_imported() {
    let mut session = Session::new().await;
    let included = session.get("/api/catalogs/included").await;
    assert_eq!(included.as_array().unwrap().len(), 3);
    assert_eq!(included[0]["imported"], false);

    // What is offered is imported like a file.
    let file = included[0]["json"].as_str().unwrap().to_owned();
    let result = session.import(&file, false).await;
    assert_eq!(result["imported"], true);
    assert_eq!(result["catalog"]["title"], included[0]["title"]);
    let included = session.get("/api/catalogs/included").await;
    assert_eq!(included[0]["imported"], true);
    assert_eq!(included[1]["imported"], false);

    // After a deletion it is offered again.
    let list = session.get("/api/catalogs").await;
    let uri = format!("/api/catalogs/{}", list[0]["id"]);
    let response = session.request("DELETE", &uri, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let included = session.get("/api/catalogs/included").await;
    assert_eq!(included[0]["imported"], false);
}

#[tokio::test]
async fn files_with_errors_create_nothing() {
    let mut session = Session::new().await;
    let broken = STARTER_CATALOG.replace("\"5.4\"", "\"5.3\"");
    let result = session.import(&broken, false).await;
    assert_eq!(result["imported"], false);
    assert_eq!(
        result["errors"],
        value!(["Abschnitt 5.3: Die Nummer kommt mehrfach vor."])
    );
    assert_eq!(session.get("/api/catalogs").await, value!([]));

    let body = value!({ "json": "Vorname;Nachname", "dry_run": true });
    let response = session
        .request("POST", "/api/catalogs/import", Some(body))
        .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
