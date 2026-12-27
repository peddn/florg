//! Lesson records and absences against the HTTP API (concept W3 to W6, W8).

mod common;

use axum::http::StatusCode;
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

/// A signed-in session with a learning group that has a block of two lessons
/// on five Mondays from 7 September 2026, and the learning units A with 4
/// and B with 6 lessons.
struct Fixture {
    app: TestApp,
    browser: Browser,
    a: Value,
    b: Value,
    /// Assigned to A.
    technique: Value,
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut f = Self {
            app,
            browser,
            a: Value::Null,
            b: Value::Null,
            technique: Value::Null,
        };
        let year = value!({ "name": "kurz", "start_date": "2026-09-07", "end_date": "2026-10-09" });
        f.ok("POST", "/api/school-years", year).await;
        f.ok(
            "POST",
            "/api/subjects",
            value!({ "name": "Technik", "short_name": "Te" }),
        )
        .await;
        f.group("7a").await;
        let table = value!({ "name": "Plan", "valid_from": "2026-09-07", "cycle_length": 1 });
        f.ok("POST", "/api/school-years/1/timetables", table).await;
        let entries = value!({ "entries": [
            { "learning_group_id": 1, "weekday": 1, "period": 1, "cycle_week": null },
            { "learning_group_id": 1, "weekday": 1, "period": 2, "cycle_week": null },
        ]});
        f.ok("PUT", "/api/timetables/1/entries", entries).await;
        let area = value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] });
        f.ok("POST", "/api/topic-areas", area).await;
        f.technique = f
            .ok("POST", "/api/techniques", value!({ "name": "Sägen" }))
            .await["id"]
            .clone();
        let techniques = value!([f.technique]);
        f.a = f.unit(1, "A", 4, techniques).await;
        f.b = f.unit(1, "B", 6, value!([])).await;
        f
    }

    async fn group(&mut self, name: &str) {
        let group = value!({ "name": name, "subject_id": 1 });
        self.ok("POST", "/api/school-years/1/learning-groups", group)
            .await;
    }

    async fn unit(&mut self, group: i32, name: &str, quota: i32, techniques: Value) -> Value {
        let unit = value!({
            "name": name, "topic_area_id": 1, "kind": "workpiece", "lesson_quota": quota,
            "description": null, "competency_ids": [], "technique_ids": techniques,
        });
        let uri = format!("/api/learning-groups/{group}/learning-units");
        let plan = self.ok("POST", &uri, unit).await;
        plan["units"].as_array().unwrap().last().unwrap()["id"].clone()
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

    /// Records a block, given by its place, with a learning unit or none.
    async fn hold(&mut self, index: usize, unit: Value, finished: bool) {
        let uri = self.record_uri(index).await;
        self.ok("PUT", &uri, record(unit, finished)).await;
    }

    async fn record_uri(&mut self, index: usize) -> String {
        let list = self
            .ok("GET", "/api/learning-groups/1/lesson-blocks", Value::Null)
            .await;
        format!("/api/lesson-blocks/{}/record", list["blocks"][index]["id"])
    }

    /// The learning units of the blocks, held ones with a "!", and the
    /// planned and available lessons.
    async fn plan(&mut self) -> String {
        let list = self
            .ok("GET", "/api/learning-groups/1/lesson-blocks", Value::Null)
            .await;
        let blocks: Vec<_> = list["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|block| {
                let name = block["learning_unit"]["name"].as_str().unwrap_or("-");
                format!("{name}{}", if block["held"] == true { "!" } else { "" })
            })
            .collect();
        let plan = self
            .ok("GET", "/api/learning-groups/1/learning-units", Value::Null)
            .await;
        assert_eq!(plan["lesson_budget"], list["lesson_budget"]);
        // The list of the learning groups agrees.
        let groups = self
            .ok("GET", "/api/school-years/1/learning-groups", Value::Null)
            .await;
        assert_eq!(groups[0]["lesson_budget"], plan["lesson_budget"]);
        assert_eq!(groups[0]["planned_lessons"], plan["planned_lessons"]);
        format!(
            "{} {}/{}",
            blocks.join(" "),
            plan["planned_lessons"],
            plan["lesson_budget"]
        )
    }

    async fn quota(&mut self, index: usize) -> Value {
        let plan = self
            .ok("GET", "/api/learning-groups/1/learning-units", Value::Null)
            .await;
        plan["units"][index]["lesson_quota"].clone()
    }
}

fn record(unit: Value, finished: bool) -> Value {
    value!({ "learning_unit_id": unit, "remark": null, "technique_ids": [], "finished": finished,
        "absent_student_ids": [] })
}

#[tokio::test]
async fn records_need_a_session() {
    let app = TestApp::with_account().await;
    for method in ["PUT", "DELETE"] {
        let body = Some(record(Value::Null, false));
        let response = app
            .send(
                &mut Browser::default(),
                method,
                "/api/lesson-blocks/1/record",
                body,
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    let uri = "/api/lesson-blocks/1/members";
    let response = app.get(&mut Browser::default(), uri).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_plan_follows_what_was_held() {
    let mut f = Fixture::new().await;
    let (a, b) = (f.a.clone(), f.b.clone());
    assert_eq!(f.plan().await, "A A B B B 10/10");

    // As planned: nothing changes.
    f.hold(0, a.clone(), false).await;
    assert_eq!(f.plan().await, "A! A B B B 10/10");
    // B early: A continues, and B needs one block less later.
    f.hold(1, b.clone(), false).await;
    assert_eq!(f.plan().await, "A! B! A B B 10/10");
    // A takes longer than planned: B moves back and does not fit.
    f.hold(2, a.clone(), false).await;
    f.hold(3, a.clone(), false).await;
    assert_eq!(f.plan().await, "A! B! A! A! B 12/10");
    // Without a learning unit, the lessons are no longer available.
    f.hold(3, Value::Null, false).await;
    assert_eq!(f.plan().await, "A! B! A! -! B 10/8");

    let uri = f.record_uri(1).await;
    f.ok("DELETE", &uri, Value::Null).await;
    assert_eq!(f.plan().await, "A! A A! -! B 12/8");
    f.refused("DELETE", &uri, Value::Null).await;
}

#[tokio::test]
async fn a_finished_unit_lets_the_next_one_move_up() {
    let mut f = Fixture::new().await;
    let a = f.a.clone();
    f.hold(0, a.clone(), true).await;
    assert_eq!(f.quota(0).await, 2);
    assert_eq!(f.plan().await, "A! B B B - 8/10");
    // Nothing is left of A, so its quota stays.
    f.hold(1, a, true).await;
    assert_eq!(f.quota(0).await, 2);
    assert_eq!(f.plan().await, "A! A! B B B 10/10");
}

#[tokio::test]
async fn a_record_keeps_its_content_and_can_be_changed() {
    let mut f = Fixture::new().await;
    let (a, technique) = (f.a.clone(), f.technique.clone());
    let uri = f.record_uri(0).await;
    let input = value!({
        "learning_unit_id": a, "remark": "  Vertretung ", "technique_ids": [technique],
        "finished": false, "absent_student_ids": [],
    });
    f.ok("PUT", &uri, input).await;
    let week_uri = "/api/school-years/1/week?day=2026-09-07";
    let week = f.ok("GET", week_uri, Value::Null).await;
    let block = &week["days"][0]["blocks"][0];
    assert_eq!(
        block["record"],
        value!({ "remark": "Vertretung", "technique_ids": [technique], "techniques": ["Sägen"],
            "absent_student_ids": [], "note_count": 0, "rated_student_ids": [] })
    );
    assert_eq!(block["open"], false);
    // The other four are over and open. The oldest comes first.
    assert_eq!(week["open_records"]["count"], 4);
    assert_eq!(week["open_records"]["oldest"]["date"], "2026-09-14");

    // What a record names cannot be deleted.
    let unit = format!("/api/learning-units/{a}");
    let message = f.refused("DELETE", &unit, Value::Null).await;
    assert!(message.contains("Nachweise"), "{message}");
    let input = value!({
        "name": "A", "topic_area_id": 1, "kind": "workpiece", "lesson_quota": 4,
        "description": null, "competency_ids": [], "technique_ids": [],
    });
    f.ok("PUT", &unit, input).await;
    let technique = format!("/api/techniques/{technique}");
    let message = f.refused("DELETE", &technique, Value::Null).await;
    assert!(message.contains("Nachweis"), "{message}");

    f.ok("PUT", &uri, record(Value::Null, false)).await;
    let week = f.ok("GET", week_uri, Value::Null).await;
    let block = &week["days"][0]["blocks"][0];
    assert_eq!(block["learning_unit"], Value::Null);
    assert_eq!(block["unplanned"], false);
    assert_eq!(
        block["record"],
        value!({ "remark": null, "technique_ids": [], "techniques": [], "absent_student_ids": [], "note_count": 0,
            "rated_student_ids": [] })
    );
    f.ok("DELETE", &unit, Value::Null).await;
    f.ok("DELETE", &technique, Value::Null).await;
}

#[tokio::test]
async fn invalid_records_are_refused() {
    let mut f = Fixture::new().await;
    f.group("7b").await;
    let foreign = f.unit(2, "C", 2, value!([])).await;
    let (a, technique) = (f.a.clone(), f.technique.clone());
    let uri = f.record_uri(0).await;
    let long = "x".repeat(2001);
    for bad in [
        record(foreign, false),
        record(value!(99), false),
        record(Value::Null, true),
        value!({ "learning_unit_id": null, "remark": null, "technique_ids": [technique], "finished": false, "absent_student_ids": [] }),
        value!({ "learning_unit_id": a, "remark": null, "technique_ids": [99], "finished": false, "absent_student_ids": [] }),
        value!({ "learning_unit_id": a, "remark": long, "technique_ids": [], "finished": false, "absent_student_ids": [] }),
    ] {
        f.refused("PUT", &uri, bad).await;
    }
    f.refused(
        "PUT",
        "/api/lesson-blocks/99/record",
        record(a.clone(), false),
    )
    .await;

    // A cancelled block did not take place.
    let cancel = uri.replace("record", "cancel");
    f.ok("POST", &cancel, value!({ "reason": null })).await;
    let message = f.refused("PUT", &uri, record(a, false)).await;
    assert!(message.contains("ausgefallen"), "{message}");
}

#[tokio::test]
async fn blocks_in_the_future_have_no_record() {
    let mut f = Fixture::new().await;
    let year = value!({ "name": "fern", "start_date": "2999-09-02", "end_date": "2999-12-20" });
    let year = f.ok("POST", "/api/school-years", year).await["id"].clone();
    let group = value!({ "name": "7a", "subject_id": 1 });
    let uri = format!("/api/school-years/{year}/learning-groups");
    let group = f.ok("POST", &uri, group).await["id"].clone();
    let uri = format!("/api/learning-groups/{group}/lesson-blocks");
    let block = value!({ "date": "2999-09-03", "first_period": 1, "duration": 1 });
    let block = f.ok("POST", &uri, block).await["blocks"][0]["id"].clone();
    let message = f
        .refused(
            "PUT",
            &format!("/api/lesson-blocks/{block}/record"),
            record(Value::Null, false),
        )
        .await;
    assert!(message.contains("ab dem Tag"), "{message}");
    let week = f
        .ok(
            "GET",
            &format!("/api/school-years/{year}/week?day=2999-09-03"),
            Value::Null,
        )
        .await;
    assert_eq!(week["open_records"], value!({ "count": 0, "oldest": null }));
    let blocks = week["days"].as_array().unwrap().iter();
    let blocks: Vec<_> = blocks
        .flat_map(|day| day["blocks"].as_array().unwrap())
        .collect();
    assert_eq!(blocks[0]["recordable"], false);
}

fn absent(students: &[&Value]) -> Value {
    value!({ "learning_unit_id": null, "remark": null, "technique_ids": [], "finished": false,
        "absent_student_ids": students })
}

/// Anna is a member all year, Ben from 21 September, and Cem is none.
async fn add_students(f: &mut Fixture) -> [Value; 3] {
    let mut ids = Vec::new();
    for name in ["Anna", "Ben", "Cem"] {
        let student = value!({ "first_name": name, "form_of_address": "name_only" });
        let student = f.ok("POST", "/api/school-years/1/students", student).await;
        ids.push(student["id"].clone());
    }
    for (id, joined_on) in [(&ids[0], Value::Null), (&ids[1], Value::from("2026-09-21"))] {
        let period = value!({ "student_id": id, "joined_on": joined_on, "left_on": null });
        f.ok("POST", "/api/learning-groups/1/memberships", period)
            .await;
    }
    ids.try_into().unwrap()
}

async fn absent_in_week(f: &mut Fixture, day: &str) -> Value {
    let uri = format!("/api/school-years/1/week?day={day}");
    let week = f.ok("GET", &uri, Value::Null).await;
    week["days"][0]["blocks"][0]["record"]["absent_student_ids"].clone()
}

#[tokio::test]
async fn only_members_of_that_day_can_be_missing() {
    let mut f = Fixture::new().await;
    let [anna, ben, cem] = add_students(&mut f).await;
    for (index, names) in [(0, vec!["Anna"]), (2, vec!["Anna", "Ben"])] {
        let uri = f.record_uri(index).await.replace("record", "members");
        let members = f.ok("GET", &uri, Value::Null).await;
        let members = members.as_array().unwrap().iter();
        let members: Vec<_> = members.map(|row| row["first_name"].clone()).collect();
        assert_eq!(members, names);
    }

    let first = f.record_uri(0).await;
    f.refused("PUT", &first, absent(&[&ben])).await;
    f.refused("PUT", &first, absent(&[&anna, &cem])).await;
    let third = f.record_uri(2).await;
    f.ok("PUT", &third, absent(&[&anna, &ben, &anna])).await;
    assert_eq!(
        absent_in_week(&mut f, "2026-09-21").await,
        value!([anna, ben])
    );
    // Saving again replaces them.
    f.ok("PUT", &third, absent(&[&ben])).await;
    assert_eq!(absent_in_week(&mut f, "2026-09-21").await, value!([ben]));
}

#[tokio::test]
async fn absences_never_disappear_unnoticed() {
    let mut f = Fixture::new().await;
    let [anna, ben, _] = add_students(&mut f).await;
    let third = f.record_uri(2).await;
    f.ok("PUT", &third, absent(&[&ben])).await;

    let group = f.ok("GET", "/api/learning-groups/1", Value::Null).await;
    let member = |id: &Value| {
        let members = group["members"].as_array().unwrap();
        let member = members.iter().find(|row| row["student_id"] == *id);
        format!("/api/group-memberships/{}", member.unwrap()["id"])
    };
    let (anna_member, ben_member) = (member(&anna), member(&ben));
    let period = |joined: &str, left: Value| value!({ "joined_on": joined, "left_on": left });
    let late = period("2026-09-22", Value::Null);
    let message = f.refused("PUT", &ben_member, late.clone()).await;
    assert!(message.contains(": 21.09.2026. "), "{message}");
    f.refused("DELETE", &ben_member, Value::Null).await;
    // The refused changes left no trace, and others are possible.
    let left = period("2026-09-20", Value::from("2026-09-21"));
    f.ok("PUT", &ben_member, left).await;
    f.ok("PUT", &anna_member, late.clone()).await;

    let student = format!("/api/school-years/1/students/{ben}");
    let message = f.refused("DELETE", &student, Value::Null).await;
    assert!(message.contains("vollständig"), "{message}");
    let uri = format!("/api/students/{ben}/deletion");
    let extent = f.ok("GET", &uri, Value::Null).await;
    assert_eq!(extent["absences"], 1);

    // Without the record there is no absence.
    f.ok("DELETE", &third, Value::Null).await;
    f.ok("PUT", &ben_member, late).await;
    f.ok("PUT", &third, absent(&[])).await;
    assert_eq!(absent_in_week(&mut f, "2026-09-21").await, value!([]));
    f.ok("DELETE", &student, Value::Null).await;
}

#[tokio::test]
async fn the_record_list_covers_a_period() {
    let mut f = Fixture::new().await;
    let uri = "/api/learning-groups/1/record-list";
    let response = f.app.get(&mut Browser::default(), uri).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let [anna, ben, _] = add_students(&mut f).await;
    let (a, b) = (f.a.clone(), f.b.clone());
    // As planned: the techniques of the learning unit stand in.
    f.hold(0, a, false).await;
    f.hold(1, b, false).await;
    let third = f.record_uri(2).await;
    let mut input = absent(&[&ben, &anna]);
    input["remark"] = "Werkraum aufgeräumt".into();
    f.ok("PUT", &third, input).await;
    let cancel = f.record_uri(3).await.replace("record", "cancel");
    f.ok("POST", &cancel, value!({ "reason": "Wandertag" }))
        .await;

    let list = f.ok("GET", uri, Value::Null).await;
    assert_eq!(list["learning_group_name"], "7a");
    assert_eq!(list["school_year_name"], "kurz");
    // Today is after the school year.
    assert_eq!(list["from"], "2026-09-07");
    assert_eq!(list["to"], "2026-10-09");
    assert_eq!(list["held_lessons"], 6);
    assert_eq!(list["cancelled_lessons"], 2);
    assert_eq!(list["open_lessons"], 2);
    let blocks = list["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 5);
    assert_eq!(blocks[0]["record"]["learning_unit_name"], "A");
    assert_eq!(blocks[0]["record"]["techniques"], value!(["Sägen"]));
    assert_eq!(blocks[1]["record"]["techniques"], value!([]));
    let record = &blocks[2]["record"];
    assert_eq!(record["learning_unit_name"], Value::Null);
    assert_eq!(record["remark"], "Werkraum aufgeräumt");
    let absent = record["absent_students"].as_array().unwrap().iter();
    let absent: Vec<_> = absent.map(|row| row["first_name"].clone()).collect();
    assert_eq!(absent, ["Anna", "Ben"]);
    assert_eq!(blocks[3]["record"], Value::Null);
    assert_eq!(blocks[3]["cancel_reason"], "Wandertag");
    assert_eq!(blocks[4]["record"], Value::Null);
    let units = list["units"].as_array().unwrap().iter();
    let units: Vec<_> = units
        .map(|u| (u["name"].clone(), u["lessons"].clone()))
        .collect();
    assert_eq!(units, [("A".into(), 2.into()), ("B".into(), 2.into())]);

    // Days outside the school year are cut off.
    let part = format!("{uri}?from=2026-09-14&to=2026-09-14");
    let list = f.ok("GET", &part, Value::Null).await;
    assert_eq!(list["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(list["units"].as_array().unwrap().len(), 1);
    let wide = format!("{uri}?from=2020-01-01&to=2026-09-13");
    let list = f.ok("GET", &wide, Value::Null).await;
    assert_eq!(list["from"], "2026-09-07");
    assert_eq!(list["blocks"].as_array().unwrap().len(), 1);
    let early = format!("{uri}?from=2020-01-01&to=2020-02-01");
    f.refused("GET", &early, Value::Null).await;
    let wrong = format!("{uri}?from=2026-09-15&to=2026-09-14");
    f.refused("GET", &wrong, Value::Null).await;
    f.refused("GET", "/api/learning-groups/99/record-list", Value::Null)
        .await;
}

#[tokio::test]
async fn the_record_list_names_the_competencies_of_a_unit() {
    let mut f = Fixture::new().await;
    let sections = "/api/own-competencies/sections";
    f.ok("POST", sections, value!({ "title": "Ordnung" })).await;
    f.ok("POST", sections, value!({ "title": "Sparsamkeit" }))
        .await;
    // Created in reverse, listed in the order of the sections.
    for (section, text) in [(2, "sparen Material."), (1, "räumen auf.")] {
        let uri = format!("{sections}/{section}/competencies");
        f.ok("POST", &uri, value!({ "text": text })).await;
    }
    let unit = value!({
        "name": "A", "topic_area_id": 1, "kind": "workpiece", "lesson_quota": 4,
        "description": null, "competency_ids": [1, 2], "technique_ids": [],
    });
    let a = f.a.clone();
    f.ok("PUT", &format!("/api/learning-units/{a}"), unit).await;
    f.hold(0, a, false).await;
    let list = f
        .ok("GET", "/api/learning-groups/1/record-list", Value::Null)
        .await;
    assert_eq!(
        list["units"][0]["competencies"],
        value!([
            { "number": "E1", "text": "räumen auf." },
            { "number": "E2", "text": "sparen Material." },
        ])
    );
}
