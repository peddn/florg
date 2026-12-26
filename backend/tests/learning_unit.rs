//! Topic areas and the annual plan of a learning group against the HTTP
//! API.

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

struct Fixture {
    app: TestApp,
    browser: Browser,
    year: Value,
    group: Value,
    wood: Value,
}

impl Fixture {
    /// One learning group with a single lesson on Mondays.
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut f = Self {
            app,
            browser,
            year: Value::Null,
            group: Value::Null,
            wood: Value::Null,
        };
        let created = StatusCode::CREATED;
        let body =
            value!({ "name": "2026/27", "start_date": "2026-09-15", "end_date": "2027-07-30" });
        f.year = f.send("POST", "/api/school-years", body, created).await["id"].clone();
        let body = value!({ "name": "Technik", "short_name": "Te" });
        let subject = f.send("POST", "/api/subjects", body, created).await["id"].clone();
        let uri = format!("/api/school-years/{}/learning-groups", f.year);
        let body = value!({ "name": "7a Technik", "subject_id": subject });
        f.group = f.send("POST", &uri, body, created).await["id"].clone();
        let body = value!({ "name": " Holz ", "competency_ids": [], "technique_ids": [] });
        f.wood = f.send("POST", "/api/topic-areas", body, created).await["id"].clone();
        f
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

    fn unit(&self, name: &str, lesson_quota: i32) -> Value {
        value!({
            "name": name, "topic_area_id": self.wood, "kind": "workpiece",
            "lesson_quota": lesson_quota, "description": "  ", "competency_ids": [], "technique_ids": [],
        })
    }

    fn plan_uri(&self) -> String {
        format!("/api/learning-groups/{}/learning-units", self.group)
    }

    async fn add(&mut self, name: &str, lesson_quota: i32) -> Value {
        let body = self.unit(name, lesson_quota);
        let plan = self
            .send("POST", &self.plan_uri(), body, StatusCode::CREATED)
            .await;
        plan["units"].as_array().unwrap().last().unwrap()["id"].clone()
    }

    async fn shift(&mut self, id: &Value, direction: &str) -> Vec<String> {
        let uri = format!("/api/learning-units/{id}/move");
        let body = value!({ "direction": direction });
        names(&self.send("POST", &uri, body, StatusCode::OK).await)
    }
}

fn names(plan: &Value) -> Vec<String> {
    plan["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|unit| unit["name"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn plan_endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for (method, uri) in [
        ("GET", "/api/topic-areas"),
        ("POST", "/api/topic-areas"),
        ("PUT", "/api/topic-areas/1"),
        ("DELETE", "/api/topic-areas/1"),
        ("GET", "/api/techniques"),
        ("POST", "/api/techniques"),
        ("PUT", "/api/techniques/1"),
        ("DELETE", "/api/techniques/1"),
        ("GET", "/api/learning-groups/1/learning-units"),
        ("POST", "/api/learning-groups/1/learning-units"),
        ("POST", "/api/learning-groups/1/learning-units/copy"),
        ("PUT", "/api/learning-units/1"),
        ("DELETE", "/api/learning-units/1"),
        ("POST", "/api/learning-units/1/move"),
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
async fn topic_areas_are_unique_and_kept_while_in_use() {
    let mut f = Fixture::new().await;
    let conflict = StatusCode::CONFLICT;
    f.send(
        "POST",
        "/api/topic-areas",
        value!({ "name": "HOLZ", "competency_ids": [], "technique_ids": [] }),
        conflict,
    )
    .await;
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    f.send(
        "POST",
        "/api/topic-areas",
        value!({ "name": " ", "competency_ids": [], "technique_ids": [] }),
        invalid,
    )
    .await;
    let uri = format!("/api/topic-areas/{}", f.wood);
    let renamed = f
        .send(
            "PUT",
            &uri,
            value!({ "name": "holz", "competency_ids": [], "technique_ids": [] }),
            StatusCode::OK,
        )
        .await;
    assert_eq!(renamed["name"], "holz");

    let unit = f.add("Schlüsselbrett", 20).await;
    f.send("DELETE", &uri, Value::Null, conflict).await;
    let unit_uri = format!("/api/learning-units/{unit}");
    f.send("DELETE", &unit_uri, Value::Null, StatusCode::OK)
        .await;
    f.send("DELETE", &uri, Value::Null, StatusCode::NO_CONTENT)
        .await;
    f.send("DELETE", &uri, Value::Null, StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn units_keep_their_order_and_count_lessons() {
    let mut f = Fixture::new().await;
    let a = f.add("A", 10).await;
    let b = f.add("B", 5).await;
    let c = f.add("C", 1).await;

    assert_eq!(f.shift(&c, "up").await, ["A", "C", "B"]);
    assert_eq!(f.shift(&a, "down").await, ["C", "A", "B"]);
    // Nothing happens at either end.
    assert_eq!(f.shift(&c, "up").await, ["C", "A", "B"]);
    assert_eq!(f.shift(&b, "down").await, ["C", "A", "B"]);

    // A gap left by a deleted unit does not disturb the order.
    let uri = format!("/api/learning-units/{a}");
    let plan = f.send("DELETE", &uri, Value::Null, StatusCode::OK).await;
    assert_eq!(names(&plan), ["C", "B"]);
    assert_eq!(f.shift(&b, "up").await, ["B", "C"]);
    f.add("D", 2).await;

    let uri = format!("/api/learning-units/{b}");
    let mut body = f.unit("B neu", 7);
    body["kind"] = value!("course");
    body["description"] = value!(" Bohren ");
    let plan = f.send("PUT", &uri, body, StatusCode::OK).await;
    assert_eq!(names(&plan), ["B neu", "C", "D"]);
    assert_eq!(plan["units"][0]["kind"], "course");
    assert_eq!(plan["units"][0]["description"], "Bohren");
    assert_eq!(plan["units"][0]["topic_area_name"], "Holz");
    assert_eq!(plan["units"][1]["description"], Value::Null);
    assert_eq!(plan["planned_lessons"], 10);
    assert_eq!(plan["lesson_budget"], 0);

    let uri = format!("/api/school-years/{}/learning-groups", f.year);
    let groups = f.send("GET", &uri, Value::Null, StatusCode::OK).await;
    assert_eq!(groups[0]["planned_lessons"], 10);

    // The plan goes with its learning group.
    let uri = format!("/api/learning-groups/{}", f.group);
    f.send("DELETE", &uri, Value::Null, StatusCode::NO_CONTENT)
        .await;
    let uri = format!("/api/learning-units/{c}");
    f.send("DELETE", &uri, Value::Null, StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn invalid_units_are_refused() {
    let mut f = Fixture::new().await;
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    let uri = f.plan_uri();
    for (field, wrong) in [
        ("name", value!(" ")),
        ("lesson_quota", value!(0)),
        ("lesson_quota", value!(501)),
        ("topic_area_id", value!(9999)),
        ("description", value!("x".repeat(2001))),
        ("competency_ids", value!([9999])),
        ("technique_ids", value!([9999])),
    ] {
        let mut body = f.unit("Regal", 10);
        body[field] = wrong;
        f.send("POST", &uri, body, invalid).await;
    }
    // An unknown kind is refused before the handler, without a JSON answer.
    let mut body = f.unit("Regal", 10);
    body["kind"] = value!("project");
    let response = f.app.send(&mut f.browser, "POST", &uri, Some(body)).await;
    assert_eq!(response.status(), invalid);
    let body = f.unit("Regal", 10);
    let missing = "/api/learning-groups/9999/learning-units";
    f.send("POST", missing, body, StatusCode::NOT_FOUND).await;
    let plan = f.send("GET", &uri, Value::Null, StatusCode::OK).await;
    assert_eq!(plan["units"], value!([]));
}

/// The ids of all competencies in the starter catalog.
fn competency_ids(sections: &Value, found: &mut Vec<Value>) {
    for section in sections.as_array().unwrap() {
        for competency in section["competencies"].as_array().unwrap() {
            found.push(competency["id"].clone());
        }
        competency_ids(&section["sections"], found);
    }
}

#[tokio::test]
async fn competencies_are_assigned_and_protect_their_catalog() {
    let mut f = Fixture::new().await;
    let ok = StatusCode::OK;
    let body = value!({ "json": florg::catalog::STARTER_CATALOG, "dry_run": false });
    let imported = f.send("POST", "/api/catalogs/import", body, ok).await;
    let catalog = format!("/api/catalogs/{}", imported["catalog"]["id"]);
    let trees = f.send("GET", "/api/catalogs/trees", Value::Null, ok).await;
    let mut ids = Vec::new();
    competency_ids(&trees[0]["sections"], &mut ids);
    ids.sort_by_key(Value::as_i64);
    assert_eq!(ids.len(), 60);

    let area_uri = format!("/api/topic-areas/{}", f.wood);
    let body =
        value!({ "name": "Holz", "competency_ids": [ids[1], ids[0], ids[1]], "technique_ids": [] });
    let area = f.send("PUT", &area_uri, body, ok).await;
    assert_eq!(area["competency_ids"], value!([ids[0], ids[1]]));
    let missing = value!({ "name": "Holz", "competency_ids": [99999], "technique_ids": [] });
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    f.send("PUT", &area_uri, missing, invalid).await;
    let conflict = StatusCode::CONFLICT;
    let refused = f.send("DELETE", &catalog, Value::Null, conflict).await;
    assert!(refused.to_string().contains("Themenbereich"));

    // A learning unit may have any competency, not only those of its topic
    // area (J4).
    let mut unit = f.unit("Regal", 10);
    unit["competency_ids"] = value!([ids[1], ids[59]]);
    let uri = f.plan_uri();
    let plan = f.send("POST", &uri, unit, StatusCode::CREATED).await;
    let created = &plan["units"][0];
    assert_eq!(created["competency_ids"], value!([ids[1], ids[59]]));
    let unit_uri = format!("/api/learning-units/{}", created["id"]);

    // Changing the topic area leaves the unit alone.
    let none = value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] });
    f.send("PUT", &area_uri, none, ok).await;
    let plan = f.send("GET", &uri, Value::Null, ok).await;
    assert_eq!(
        plan["units"][0]["competency_ids"],
        value!([ids[1], ids[59]])
    );
    let refused = f.send("DELETE", &catalog, Value::Null, conflict).await;
    assert!(refused.to_string().contains("Lerneinheit"));

    let mut unit = f.unit("Regal", 10);
    unit["competency_ids"] = value!([ids[2]]);
    let plan = f.send("PUT", &unit_uri, unit, ok).await;
    assert_eq!(plan["units"][0]["competency_ids"], value!([ids[2]]));

    // The assignments go with the unit, then the catalog is free.
    f.send("DELETE", &unit_uri, Value::Null, ok).await;
    f.send("DELETE", &catalog, Value::Null, StatusCode::NO_CONTENT)
        .await;
}

#[tokio::test]
async fn techniques_are_maintained_and_kept_while_in_use() {
    let mut f = Fixture::new().await;
    let ok = StatusCode::OK;
    let created = StatusCode::CREATED;
    let conflict = StatusCode::CONFLICT;
    let list = "/api/techniques";
    let named = |name: &str| value!({ "name": name });
    let saw = f.send("POST", list, named(" sägen "), created).await;
    assert_eq!(saw["name"], "sägen");
    let drill = f.send("POST", list, named("Bohren"), created).await;
    f.send("POST", list, named("SÄGEN"), conflict).await;
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    f.send("POST", list, named(" "), invalid).await;
    let saw_uri = format!("{list}/{}", saw["id"]);
    f.send("PUT", &saw_uri, named("bohren"), conflict).await;
    f.send("PUT", &saw_uri, named("Sägen"), ok).await;
    let all = f.send("GET", list, Value::Null, ok).await;
    assert_eq!(all[0]["name"], "Bohren");
    assert_eq!(all[1]["name"], "Sägen");

    // Topic area and learning unit have their own lists (J9).
    let area_uri = format!("/api/topic-areas/{}", f.wood);
    let area = |techniques: Value| value!({ "name": "Holz", "competency_ids": [], "technique_ids": techniques });
    let changed = f
        .send("PUT", &area_uri, area(value!([saw["id"]])), ok)
        .await;
    assert_eq!(changed["technique_ids"], value!([saw["id"]]));
    f.send("PUT", &area_uri, area(value!([9999])), invalid)
        .await;
    let refused = f.send("DELETE", &saw_uri, Value::Null, conflict).await;
    assert!(refused.to_string().contains("Themenbereich"));

    let mut unit = f.unit("Regal", 10);
    unit["technique_ids"] = value!([drill["id"], drill["id"]]);
    let uri = f.plan_uri();
    let plan = f.send("POST", &uri, unit, created).await;
    assert_eq!(plan["units"][0]["technique_ids"], value!([drill["id"]]));
    let drill_uri = format!("{list}/{}", drill["id"]);
    let refused = f.send("DELETE", &drill_uri, Value::Null, conflict).await;
    assert!(refused.to_string().contains("Lerneinheit"));

    // The assignments go with their owner, then the techniques are free.
    let unit_uri = format!("/api/learning-units/{}", plan["units"][0]["id"]);
    f.send("DELETE", &unit_uri, Value::Null, ok).await;
    let gone = StatusCode::NO_CONTENT;
    f.send("DELETE", &drill_uri, Value::Null, gone).await;
    f.send("DELETE", &area_uri, Value::Null, gone).await;
    f.send("DELETE", &saw_uri, Value::Null, gone).await;
}

#[tokio::test]
async fn units_are_copied_to_another_group() {
    let mut f = Fixture::new().await;
    let ok = StatusCode::OK;
    let created = StatusCode::CREATED;
    let body = value!({ "json": florg::catalog::STARTER_CATALOG, "dry_run": false });
    let imported = f.send("POST", "/api/catalogs/import", body, ok).await;
    let mut ids = Vec::new();
    competency_ids(&imported["catalog"]["sections"], &mut ids);

    let mut unit = f.unit("A", 10);
    let body = value!({ "name": "Sägen" });
    let saw = f.send("POST", "/api/techniques", body, created).await["id"].clone();
    unit["description"] = value!("Bohren");
    unit["technique_ids"] = value!([saw]);
    unit["competency_ids"] = value!([ids[0]]);
    let source_uri = f.plan_uri();
    let plan = f.send("POST", &source_uri, unit, created).await;
    let a = plan["units"][0]["id"].clone();
    let b = f.add("B", 5).await;
    let c = f.add("C", 1).await;
    f.shift(&c, "up").await;

    let uri = format!("/api/school-years/{}/learning-groups", f.year);
    let groups = f.send("GET", &uri, Value::Null, ok).await;
    let body = value!({ "name": "7b Technik", "subject_id": groups[0]["subject_id"] });
    let target = f.send("POST", &uri, body, created).await["id"].clone();
    let source = std::mem::replace(&mut f.group, target);
    f.add("Schon da", 3).await;

    // The copies follow the order of the plan, not that of the request.
    let uri = format!("{}/copy", f.plan_uri());
    let body = value!({ "unit_ids": [b, c, a] });
    let plan = f.send("POST", &uri, body, created).await;
    assert_eq!(names(&plan), ["Schon da", "A", "C", "B"]);
    assert_eq!(plan["planned_lessons"], 19);
    let copy = &plan["units"][1];
    assert_ne!(copy["id"], a);
    assert_eq!(copy["lesson_quota"], 10);
    assert_eq!(copy["kind"], "workpiece");
    assert_eq!(copy["topic_area_id"], f.wood);
    assert_eq!(copy["description"], "Bohren");
    assert_eq!(copy["competency_ids"], value!([ids[0]]));
    assert_eq!(copy["technique_ids"], value!([saw]));

    // Changing the copy leaves the original alone.
    let copy_uri = format!("/api/learning-units/{}", copy["id"]);
    let changed = f.unit("A neu", 2);
    f.send("PUT", &copy_uri, changed, ok).await;
    f.group = source;
    let plan = f.send("GET", &source_uri, Value::Null, ok).await;
    assert_eq!(names(&plan), ["A", "C", "B"]);
    assert_eq!(plan["units"][0]["competency_ids"], value!([ids[0]]));

    // With an unknown unit nothing is copied.
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    for wrong in [value!([a, 9999]), value!([])] {
        f.send("POST", &uri, value!({ "unit_ids": wrong }), invalid)
            .await;
    }
    let missing = "/api/learning-groups/9999/learning-units/copy";
    let body = value!({ "unit_ids": [a] });
    f.send("POST", missing, body, StatusCode::NOT_FOUND).await;
}
