//! Export and import of learning units as a file against the HTTP API.

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

const OK: StatusCode = StatusCode::OK;
const CREATED: StatusCode = StatusCode::CREATED;
const INVALID: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

/// One installation with one learning group.
struct Installation {
    app: TestApp,
    browser: Browser,
    group: Value,
}

impl Installation {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut f = Self {
            app,
            browser,
            group: Value::Null,
        };
        let body =
            value!({ "name": "2026/27", "start_date": "2026-09-15", "end_date": "2027-07-30" });
        let year = f.send("POST", "/api/school-years", body, CREATED).await["id"].clone();
        let body = value!({ "name": "Technik", "short_name": "Te" });
        let subject = f.send("POST", "/api/subjects", body, CREATED).await["id"].clone();
        let uri = format!("/api/school-years/{year}/learning-groups");
        let body = value!({ "name": "7a Technik", "subject_id": subject });
        f.group = f.send("POST", &uri, body, CREATED).await["id"].clone();
        f
    }

    async fn send(&mut self, method: &str, uri: &str, body: Value, status: StatusCode) -> Value {
        let response = self
            .app
            .send(&mut self.browser, method, uri, Some(body))
            .await;
        assert_eq!(response.status(), status, "{method} {uri}");
        json(response).await
    }

    async fn import_catalog(&mut self) {
        let body = value!({ "json": florg::catalog::STARTER_CATALOG, "dry_run": false });
        self.send("POST", "/api/catalogs/import", body, OK).await;
    }

    async fn own_competency(&mut self, section: &str, text: &str) -> Value {
        let uri = "/api/own-competencies/sections";
        let tree = self
            .send("POST", uri, value!({ "title": section }), CREATED)
            .await;
        let section = tree["sections"].as_array().unwrap().last().unwrap()["id"].clone();
        let uri = format!("{uri}/{section}/competencies");
        let tree = self
            .send("POST", &uri, value!({ "text": text }), CREATED)
            .await;
        tree["sections"].as_array().unwrap().last().unwrap()["competencies"][0]["id"].clone()
    }

    /// Adds "Schlüsselbrett" with a technique, a competency of the curriculum
    /// and an own one, and "Dose" without any. Returns the ids of both.
    async fn fill(&mut self) -> (Value, Value) {
        self.import_catalog().await;
        let own = self
            .own_competency("Arbeitshaltung", "räumen selbständig auf.")
            .await;
        let trees = self
            .send("GET", "/api/catalogs/trees", Value::Null, OK)
            .await;
        // Section 1.2.1, third competency.
        let third = &trees[0]["sections"][0]["sections"][0]["sections"][0]["competencies"][2]["id"];
        let body = value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] });
        let wood = self.send("POST", "/api/topic-areas", body, CREATED).await["id"].clone();
        let body = value!({ "name": "Sägen" });
        let saw = self.send("POST", "/api/techniques", body, CREATED).await["id"].clone();
        let uri = format!("/api/learning-groups/{}/learning-units", self.group);
        let body = value!({
            "name": "Schlüsselbrett", "topic_area_id": wood, "kind": "workpiece",
            "lesson_quota": 12, "description": "Bohren", "competency_ids": [third, own], "technique_ids": [saw],
        });
        self.send("POST", &uri, body, CREATED).await;
        let body = value!({
            "name": "Dose", "topic_area_id": wood, "kind": "course",
            "lesson_quota": 4, "description": null, "competency_ids": [], "technique_ids": [],
        });
        let plan = self.send("POST", &uri, body, CREATED).await;
        (
            plan["units"][0]["id"].clone(),
            plan["units"][1]["id"].clone(),
        )
    }

    async fn export(&mut self, ids: Value) -> Value {
        let body = value!({ "unit_ids": ids });
        self.send("POST", "/api/learning-units/export", body, OK)
            .await
    }

    async fn import(&mut self, file: &Value, dry_run: bool, chosen: Value) -> Value {
        let uri = format!("/api/learning-groups/{}/learning-units/import", self.group);
        let body = value!({ "json": file.to_string(), "dry_run": dry_run, "chosen": chosen });
        self.send("POST", &uri, body, OK).await
    }

    async fn plan(&mut self) -> Value {
        let uri = format!("/api/learning-groups/{}/learning-units", self.group);
        self.send("GET", &uri, Value::Null, OK).await
    }

    async fn own(&mut self) -> Value {
        self.send("GET", "/api/own-competencies", Value::Null, OK)
            .await
    }
}

fn len(value: &Value) -> usize {
    value.as_array().unwrap().len()
}

#[tokio::test]
async fn file_endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for uri in [
        "/api/learning-units/export",
        "/api/learning-groups/1/learning-units/import",
    ] {
        let response = app.send(&mut browser, "POST", uri, None).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[tokio::test]
async fn units_move_to_another_installation() {
    let mut source = Installation::new().await;
    let (board, tin) = source.fill().await;
    // The file follows the order of the plan and has no ids.
    let file = source.export(value!([tin, board])).await;
    assert_eq!(file["format"], "florg-learning-units");
    assert_eq!(len(&file["catalogs"]), 1);
    let unit = &file["learning_units"][0];
    assert_eq!(unit["name"], "Schlüsselbrett");
    assert_eq!(unit["topic_area"], "Holz");
    assert_eq!(unit["techniques"], value!(["Sägen"]));
    assert_eq!(unit["competencies"][0]["section"], "1.2.1");
    assert_eq!(unit["competencies"][0]["position"], 3);
    assert_eq!(
        unit["own_competencies"],
        value!([{ "section": "Arbeitshaltung", "text": "räumen selbständig auf." }])
    );
    assert_eq!(file["learning_units"][1]["name"], "Dose");

    // Without the curriculum its competency is reported as missing.
    let mut target = Installation::new().await;
    let preview = target.import(&file, true, value!([])).await;
    assert_eq!(preview["errors"], value!([]));
    assert_eq!(preview["plan"], Value::Null);
    let unit = &preview["units"][0];
    assert_eq!(unit["new_topic_area"], true);
    assert_eq!(unit["new_techniques"], value!(["Sägen"]));
    assert_eq!(unit["competency_count"], 1);
    assert_eq!(len(&unit["new_own_competencies"]), 1);
    assert_eq!(len(&unit["missing"]), 1);
    assert_eq!(unit["missing"][0]["catalog_exists"], false);

    // With it everything fits. A dry run creates nothing.
    target.import_catalog().await;
    let preview = target.import(&file, true, value!([])).await;
    assert_eq!(preview["units"][0]["competency_count"], 2);
    assert_eq!(preview["units"][0]["missing"], value!([]));
    assert_eq!(len(&target.plan().await["units"]), 0);
    assert_eq!(len(&target.own().await["sections"]), 0);

    let result = target.import(&file, false, value!([0])).await;
    let units = &result["plan"]["units"];
    assert_eq!(len(units), 1);
    assert_eq!(units[0]["name"], "Schlüsselbrett");
    assert_eq!(units[0]["topic_area_name"], "Holz");
    assert_eq!(units[0]["kind"], "workpiece");
    assert_eq!(units[0]["lesson_quota"], 12);
    assert_eq!(units[0]["description"], "Bohren");
    assert_eq!(len(&units[0]["competency_ids"]), 2);
    assert_eq!(len(&units[0]["technique_ids"]), 1);

    // Exported again it is the same file.
    let again = target.export(value!([units[0]["id"]])).await;
    assert_eq!(again["learning_units"][0], file["learning_units"][0]);

    // A second import reuses the topic area and the own competency.
    let preview = target.import(&file, true, value!([])).await;
    assert_eq!(preview["units"][0]["new_topic_area"], false);
    assert_eq!(preview["units"][0]["new_techniques"], value!([]));
    assert_eq!(preview["units"][0]["new_own_competencies"], value!([]));
    let result = target.import(&file, false, value!([0, 1])).await;
    assert_eq!(len(&result["plan"]["units"]), 3);
    let own = target.own().await;
    assert_eq!(len(&own["sections"]), 1);
    assert_eq!(len(&own["sections"][0]["competencies"]), 1);
}

#[tokio::test]
async fn what_several_units_share_is_created_once() {
    let mut source = Installation::new().await;
    let (board, _) = source.fill().await;
    let mut file = source.export(value!([board])).await;
    let mut second = file["learning_units"][0].clone();
    second["name"] = value!("Regal");
    second["topic_area"] = value!("HOLZ");
    second["techniques"] = value!(["SÄGEN", "sägen"]);
    second["own_competencies"][0]["section"] = value!("arbeitshaltung");
    file["learning_units"].as_array_mut().unwrap().push(second);

    let mut target = Installation::new().await;
    let result = target.import(&file, false, value!([0, 1])).await;
    let units = &result["plan"]["units"];
    assert_eq!(units[0]["topic_area_id"], units[1]["topic_area_id"]);
    assert_eq!(units[0]["competency_ids"], units[1]["competency_ids"]);
    assert_eq!(units[0]["technique_ids"], units[1]["technique_ids"]);
    assert_eq!(len(&units[0]["technique_ids"]), 1);
    assert_eq!(len(&units[0]["competency_ids"]), 1);
}

#[tokio::test]
async fn files_without_techniques_stay_readable() {
    let mut f = Installation::new().await;
    let (board, _) = f.fill().await;
    let mut file = f.export(value!([board])).await;
    let unit = file["learning_units"][0].as_object_mut().unwrap();
    unit.remove("techniques");
    let result = f.import(&file, false, value!([0])).await;
    assert_eq!(result["plan"]["units"][2]["technique_ids"], value!([]));
}

#[tokio::test]
async fn a_competency_with_another_text_is_not_assigned() {
    let mut f = Installation::new().await;
    let (board, _) = f.fill().await;
    let mut file = f.export(value!([board])).await;
    file["learning_units"][0]["competencies"][0]["text"] = value!("etwas anderes.");
    let preview = f.import(&file, true, value!([])).await;
    let unit = &preview["units"][0];
    assert_eq!(unit["competency_count"], 1);
    assert_eq!(unit["missing"][0]["catalog_exists"], true);
    assert_eq!(unit["missing"][0]["text"], "etwas anderes.");
}

#[tokio::test]
async fn faulty_files_import_nothing() {
    let mut f = Installation::new().await;
    let (board, tin) = f.fill().await;
    let file = f.export(value!([board, tin])).await;

    // One faulty learning unit stops the whole file.
    let edits: [(&str, Value); 7] = [
        ("/learning_units/1/name", value!(" ")),
        ("/learning_units/1/lesson_quota", value!(0)),
        ("/learning_units/1/description", value!("x".repeat(2001))),
        ("/learning_units/1/topic_area", value!("")),
        ("/learning_units/0/techniques/0", value!(" ")),
        ("/learning_units/0/own_competencies/0/text", value!("")),
        ("/catalogs", value!([])),
    ];
    for (pointer, wrong) in edits {
        let mut faulty = file.clone();
        *faulty.pointer_mut(pointer).unwrap() = wrong;
        let result = f.import(&faulty, false, value!([0])).await;
        assert_eq!(len(&result["errors"]), 1, "{pointer}");
        assert_eq!(result["plan"], Value::Null, "{pointer}");
    }

    let uri = format!("/api/learning-groups/{}/learning-units/import", f.group);
    let mut other_version = file.clone();
    other_version["format_version"] = value!(2);
    for (content, chosen) in [
        ("kein JSON".to_owned(), value!([0])),
        (florg::catalog::STARTER_CATALOG.to_owned(), value!([0])),
        (other_version.to_string(), value!([0])),
        // Nothing chosen, or something the file does not have.
        (file.to_string(), value!([])),
        (file.to_string(), value!([0, 2])),
    ] {
        let body = value!({ "json": content, "dry_run": false, "chosen": chosen });
        f.send("POST", &uri, body, INVALID).await;
    }
    assert_eq!(len(&f.plan().await["units"]), 2);

    let body = value!({ "unit_ids": [9999] });
    f.send("POST", "/api/learning-units/export", body, INVALID)
        .await;
    let body = value!({ "json": file.to_string(), "dry_run": true });
    let missing = "/api/learning-groups/9999/learning-units/import";
    f.send("POST", missing, body, StatusCode::NOT_FOUND).await;
}
