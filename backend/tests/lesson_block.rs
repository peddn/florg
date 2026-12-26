//! Lesson blocks against the HTTP API: generating them and keeping them in
//! step with timetables and school days.

mod common;

use axum::{
    body::Body,
    http::{Response, StatusCode},
};
use common::{Browser, TestApp, json};
use florg::entity::lesson_block::{self, Status};
use sea_orm::{ActiveModelTrait, EntityTrait, IntoActiveModel, Set};
use serde_json::{Value, json as value};

/// A signed-in session with a school year of three weeks, from Monday
/// 14 September to Friday 2 October 2026, one learning group and an empty
/// timetable.
struct Fixture {
    app: TestApp,
    browser: Browser,
    group: i64,
    timetable: String,
}

const YEAR: &str = "/api/school-years/1";

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut fixture = Self {
            app,
            browser,
            group: 0,
            timetable: String::new(),
        };
        let year = value!({ "name": "kurz", "start_date": "2026-09-14", "end_date": "2026-10-02" });
        fixture.ok("POST", "/api/school-years", year).await;
        let subject = value!({ "name": "Technik", "short_name": "Te" });
        fixture.ok("POST", "/api/subjects", subject).await;
        let group = value!({ "name": "7a Technik", "subject_id": 1 });
        fixture.group = fixture
            .ok("POST", &format!("{YEAR}/learning-groups"), group)
            .await["id"]
            .as_i64()
            .unwrap();
        let table = value!({ "name": "Plan", "valid_from": "2026-09-14", "cycle_length": 1 });
        let table = fixture
            .ok("POST", &format!("{YEAR}/timetables"), table)
            .await;
        fixture.timetable = format!("/api/timetables/{}", table["id"]);
        fixture
    }

    async fn request(&mut self, method: &str, uri: &str, body: Option<Value>) -> Response<Body> {
        self.app.send(&mut self.browser, method, uri, body).await
    }

    async fn ok(&mut self, method: &str, uri: &str, body: Value) -> Value {
        let body = (!body.is_null()).then_some(body);
        let response = self.request(method, uri, body).await;
        assert!(
            response.status().is_success(),
            "{method} {uri}: {}",
            response.status()
        );
        json(response).await
    }

    /// Fills the timetable with lessons given as weekday, period and week.
    async fn lessons(&mut self, lessons: &[(i32, i32, Option<i32>)]) -> Value {
        let entries: Vec<_> = lessons
            .iter()
            .map(|(weekday, period, week)| {
                value!({
                    "learning_group_id": self.group, "weekday": weekday,
                    "period": period, "cycle_week": week,
                })
            })
            .collect();
        let uri = format!("{}/entries", self.timetable);
        self.ok("PUT", &uri, value!({ "entries": entries })).await
    }

    async fn list(&mut self) -> Value {
        let uri = format!("/api/learning-groups/{}/lesson-blocks", self.group);
        self.ok("GET", &uri, Value::Null).await
    }

    /// The blocks as "date first+duration".
    async fn blocks(&mut self) -> Vec<String> {
        self.list().await["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|block| {
                format!(
                    "{} {}+{}",
                    block["date"].as_str().unwrap(),
                    block["first_period"],
                    block["duration"]
                )
            })
            .collect()
    }

    /// Sends a request that must be refused and returns the message.
    async fn refused(&mut self, method: &str, uri: &str, body: Value) -> String {
        let body = (!body.is_null()).then_some(body);
        let response = self.request(method, uri, body).await;
        assert!(
            matches!(
                response.status(),
                StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY
            ),
            "{method} {uri}: {}",
            response.status()
        );
        json(response).await["message"].as_str().unwrap().to_owned()
    }

    /// Address of the n-th block for one of the actions.
    async fn action(&mut self, index: usize, action: &str) -> String {
        let id = self.list().await["blocks"][index]["id"].clone();
        format!("/api/lesson-blocks/{id}/{action}")
    }

    fn blocks_uri(&self) -> String {
        format!("/api/learning-groups/{}/lesson-blocks", self.group)
    }

    async fn reset(&mut self, date: &str) -> Value {
        let uri = format!("{}/reset", self.blocks_uri());
        self.ok("POST", &uri, value!({ "date": date })).await
    }

    /// Creates a second learning group and returns the address of its
    /// blocks.
    async fn other_group(&mut self) -> String {
        let group = value!({ "name": "7b Technik", "subject_id": 1 });
        let uri = format!("{YEAR}/learning-groups");
        let id = self.ok("POST", &uri, group).await["id"].clone();
        format!("/api/learning-groups/{id}/lesson-blocks")
    }
}

fn changes(created: usize, changed: usize, removed: usize) -> Value {
    value!({ "created": created, "changed": changed, "removed": removed })
}

#[tokio::test]
async fn lesson_blocks_need_a_session() {
    let app = TestApp::with_account().await;
    for (method, uri) in [
        ("GET", "/api/learning-groups/1/lesson-blocks"),
        ("POST", "/api/learning-groups/1/lesson-blocks"),
        ("POST", "/api/learning-groups/1/lesson-blocks/reset"),
        ("POST", "/api/lesson-blocks/1/split"),
        ("POST", "/api/lesson-blocks/1/cancel"),
        ("POST", "/api/lesson-blocks/1/restore"),
    ] {
        let response = app.send(&mut Browser::default(), method, uri, None).await;
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {uri}"
        );
    }
}

#[tokio::test]
async fn the_timetable_fills_every_school_day() {
    let mut fixture = Fixture::new().await;
    assert!(fixture.blocks().await.is_empty());

    let result = fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    assert_eq!(result, changes(3, 0, 0));
    assert_eq!(
        fixture.blocks().await,
        ["2026-09-14 1+2", "2026-09-21 1+2", "2026-09-28 1+2"]
    );

    // The budget shows on the page of the group and in the list.
    assert_eq!(fixture.list().await["lesson_budget"], 6);
    let groups = fixture
        .ok("GET", &format!("{YEAR}/learning-groups"), Value::Null)
        .await;
    assert_eq!(groups[0]["lesson_budget"], 6);
}

#[tokio::test]
async fn blocks_that_still_fit_keep_their_id() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (3, 1, None)]).await;
    let before = fixture.list().await["blocks"].clone();

    // Monday grows by a lesson, Wednesday moves to Thursday.
    let result = fixture
        .lessons(&[(1, 1, None), (1, 2, None), (4, 1, None)])
        .await;
    assert_eq!(result, changes(3, 3, 3));
    let after = fixture.list().await["blocks"].clone();
    assert_eq!(after[0]["date"], "2026-09-14");
    assert_eq!(after[0]["duration"], 2);
    assert_eq!(after[0]["id"], before[0]["id"]);

    let same = fixture
        .lessons(&[(1, 1, None), (1, 2, None), (4, 1, None)])
        .await;
    assert_eq!(same, changes(0, 0, 0));
    assert_eq!(fixture.list().await["blocks"], after);
}

#[tokio::test]
async fn free_days_remove_blocks_until_they_are_deleted() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (2, 1, None)]).await;

    let free = |start: &str| value!({ "name": "Frei", "kind": "other", "start_date": start, "end_date": start });
    let period = fixture
        .ok("POST", &format!("{YEAR}/free-periods"), free("2026-09-21"))
        .await;
    assert_eq!(period["name"], "Frei");
    assert_eq!(period["block_changes"], changes(0, 0, 1));
    assert_eq!(fixture.list().await["lesson_budget"], 5);

    let uri = format!("/api/free-periods/{}", period["id"]);
    let moved = fixture.ok("PUT", &uri, free("2026-09-22")).await;
    assert_eq!(moved["block_changes"], changes(1, 0, 1));
    let result = fixture.ok("DELETE", &uri, Value::Null).await;
    assert_eq!(result, changes(1, 0, 0));
    assert_eq!(fixture.list().await["lesson_budget"], 6);
}

#[tokio::test]
async fn blocks_follow_the_dates_of_the_school_year() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(5, 1, None)]).await;
    let year = |end: &str| value!({ "name": "kurz", "start_date": "2026-09-14", "end_date": end });

    let detail = fixture.ok("PUT", YEAR, year("2026-10-01")).await;
    assert_eq!(detail["end_date"], "2026-10-01");
    assert_eq!(detail["block_changes"], changes(0, 0, 1));
    let detail = fixture.ok("PUT", YEAR, year("2026-10-09")).await;
    assert_eq!(detail["block_changes"], changes(2, 0, 0));
}

#[tokio::test]
async fn weeks_a_and_b_alternate_across_a_free_week() {
    let mut fixture = Fixture::new().await;
    let table = value!({
        "name": "Plan", "valid_from": "2026-09-14",
        "cycle_length": 2, "cycle_anchor_date": "2026-09-14",
    });
    let uri = fixture.timetable.clone();
    fixture.ok("PUT", &uri, table).await;
    fixture.lessons(&[(1, 1, Some(1)), (1, 3, Some(2))]).await;
    assert_eq!(
        fixture.blocks().await,
        ["2026-09-14 1+1", "2026-09-21 3+1", "2026-09-28 1+1"]
    );
    assert_eq!(fixture.list().await["blocks"][1]["cycle_week"], 2);

    // Without the second week, the third one becomes week B.
    let free = value!({
        "name": "Frei", "kind": "other",
        "start_date": "2026-09-21", "end_date": "2026-09-25",
    });
    fixture
        .ok("POST", &format!("{YEAR}/free-periods"), free)
        .await;
    assert_eq!(fixture.blocks().await, ["2026-09-14 1+1", "2026-09-28 3+1"]);
}

#[tokio::test]
async fn the_next_timetable_takes_over_and_gives_back() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None)]).await;

    // An empty timetable from the second week on.
    let table = value!({ "name": "leer", "valid_from": "2026-09-21", "cycle_length": 1 });
    let table = fixture
        .ok("POST", &format!("{YEAR}/timetables"), table)
        .await;
    assert_eq!(table["block_changes"], changes(0, 0, 2));
    assert_eq!(fixture.blocks().await, ["2026-09-14 1+1"]);

    let uri = format!("/api/timetables/{}", table["id"]);
    let result = fixture.ok("DELETE", &uri, Value::Null).await;
    assert_eq!(result, changes(2, 0, 0));
}

#[tokio::test]
async fn cancelled_blocks_stay_and_do_not_count() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let block = lesson_block::Entity::find()
        .one(&fixture.app.db)
        .await
        .unwrap()
        .unwrap();
    let mut block = block.into_active_model();
    block.status = Set(Status::Cancelled);
    block.update(&fixture.app.db).await.unwrap();
    assert_eq!(fixture.list().await["lesson_budget"], 4);

    // Only the lessons it does not occupy are filled.
    let result = fixture
        .lessons(&[(1, 1, None), (1, 2, None), (1, 3, None)])
        .await;
    assert_eq!(result, changes(1, 2, 0));
    assert_eq!(
        fixture.blocks().await,
        [
            "2026-09-14 1+2",
            "2026-09-14 3+1",
            "2026-09-21 1+3",
            "2026-09-28 1+3"
        ]
    );
    assert_eq!(fixture.list().await["lesson_budget"], 7);
}

fn block(date: &str, first_period: i32, duration: i32) -> Value {
    value!({ "date": date, "first_period": first_period, "duration": duration })
}

#[tokio::test]
async fn a_split_day_survives_changes_and_can_be_reset() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;

    let split = fixture.action(0, "split").await;
    for bad in [0, 2, -1] {
        fixture
            .refused("POST", &split, value!({ "first_duration": bad }))
            .await;
    }
    let list = fixture
        .ok("POST", &split, value!({ "first_duration": 1 }))
        .await;
    assert_eq!(list["lesson_budget"], 6);
    assert_eq!(list["blocks"][0]["origin"], "split");
    assert_eq!(list["blocks"][1]["origin"], "split");
    assert_eq!(list["blocks"][1]["first_period"], 2);
    assert_eq!(list["blocks"][1]["hints"], value!([]));

    let cancel = fixture.action(1, "cancel").await;
    let list = fixture
        .ok("POST", &cancel, value!({ "reason": "  Versammlung " }))
        .await;
    assert_eq!(list["lesson_budget"], 5);
    assert_eq!(list["blocks"][1]["cancel_reason"], "Versammlung");

    // The lessons move to Tuesday. The split day stays and is pointed out,
    // except for its cancelled part.
    fixture.lessons(&[(2, 1, None), (2, 2, None)]).await;
    let list = fixture.list().await;
    assert_eq!(list["blocks"][0]["date"], "2026-09-14");
    assert_eq!(list["blocks"][0]["hints"], value!(["off_timetable"]));
    assert_eq!(list["blocks"][1]["hints"], value!([]));
    let groups = fixture
        .ok("GET", &format!("{YEAR}/learning-groups"), Value::Null)
        .await;
    assert_eq!(groups[0]["hint_count"], 1);

    let list = fixture.reset("2026-09-14").await;
    assert_eq!(list["lesson_budget"], 6);
    assert_eq!(
        fixture.blocks().await,
        ["2026-09-15 1+2", "2026-09-22 1+2", "2026-09-29 1+2"]
    );
}

#[tokio::test]
async fn a_restored_block_follows_the_timetable_again() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let cancel = fixture.action(0, "cancel").await;
    let restore = fixture.action(0, "restore").await;
    fixture.refused("POST", &restore, Value::Null).await;
    fixture.ok("POST", &cancel, value!({})).await;
    let split = fixture.action(0, "split").await;
    fixture
        .refused("POST", &split, value!({ "first_duration": 1 }))
        .await;

    // The third lesson is new and joins the block once it is back.
    fixture
        .lessons(&[(1, 1, None), (1, 2, None), (1, 3, None)])
        .await;
    assert_eq!(
        fixture.blocks().await[..2],
        ["2026-09-14 1+2", "2026-09-14 3+1"]
    );
    fixture.ok("POST", &restore, Value::Null).await;
    assert_eq!(
        fixture.blocks().await,
        ["2026-09-14 1+3", "2026-09-21 1+3", "2026-09-28 1+3"]
    );
}

#[tokio::test]
async fn blocks_created_by_hand_need_free_time() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let uri = fixture.blocks_uri();
    let other = fixture.other_group().await;

    for bad in [
        block("2026-09-13", 1, 1),
        block("2026-09-19", 1, 1),
        block("2026-10-05", 1, 1),
        block("2026-09-15", 0, 1),
        block("2026-09-15", 1, 0),
        block("2026-09-15", 10, 2),
        block("2026-09-15", 1, i32::MAX),
        // Taken by the group itself.
        block("2026-09-14", 2, 2),
    ] {
        fixture.refused("POST", &uri, bad).await;
    }
    let message = fixture
        .refused("POST", &other, block("2026-09-14", 2, 1))
        .await;
    assert!(message.contains("als Ausfall"), "{message}");

    // Cancelled lessons are free for others, but not for the group itself.
    let cancel = fixture.action(0, "cancel").await;
    fixture
        .ok("POST", &cancel, value!({ "reason": null }))
        .await;
    let message = fixture
        .refused("POST", &uri, block("2026-09-14", 1, 1))
        .await;
    assert!(message.contains("Nimm seinen Ausfall"), "{message}");
    fixture.ok("POST", &other, block("2026-09-14", 2, 1)).await;
    let restore = fixture.action(0, "restore").await;
    fixture.refused("POST", &restore, Value::Null).await;

    // A block by hand never fits the timetable, which is no reason for a
    // hint. Neither are its parts.
    let list = fixture.ok("POST", &uri, block("2026-09-15", 3, 2)).await;
    assert_eq!(list["blocks"][1]["origin"], "manual");
    let split = fixture.action(1, "split").await;
    let list = fixture
        .ok("POST", &split, value!({ "first_duration": 1 }))
        .await;
    for part in [1, 2] {
        assert_eq!(list["blocks"][part]["origin"], "manual");
        assert_eq!(list["blocks"][part]["hints"], value!([]));
    }
    fixture.reset("2026-09-15").await;
    assert_eq!(fixture.blocks().await.len(), 3);
}

#[tokio::test]
async fn free_days_and_collisions_are_pointed_out() {
    let mut fixture = Fixture::new().await;
    let other = fixture.other_group().await;
    fixture.ok("POST", &other, block("2026-09-14", 2, 2)).await;
    // Both groups now have the second lesson.
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let hints = fixture.list().await["blocks"][0]["hints"].clone();
    assert_eq!(hints, value!(["collision"]));
    let theirs = fixture.ok("GET", &other, Value::Null).await;
    assert_eq!(theirs["blocks"][0]["hints"], value!(["collision"]));

    // The generated block vanishes on a free day, the other one stays.
    let free = value!({
        "name": "Frei", "kind": "other",
        "start_date": "2026-09-14", "end_date": "2026-09-14",
    });
    fixture
        .ok("POST", &format!("{YEAR}/free-periods"), free)
        .await;
    let theirs = fixture.ok("GET", &other, Value::Null).await;
    assert_eq!(theirs["blocks"][0]["hints"], value!(["free_day"]));
}

#[tokio::test]
async fn blocks_changed_by_hand_hold_their_group_and_school_year() {
    let mut fixture = Fixture::new().await;
    let uri = fixture.blocks_uri();
    fixture.ok("POST", &uri, block("2026-10-02", 1, 1)).await;

    let year = value!({ "name": "kurz", "start_date": "2026-09-14", "end_date": "2026-10-01" });
    let message = fixture.refused("PUT", YEAR, year.clone()).await;
    assert!(message.contains("Unterrichtsblock"), "{message}");
    let group = format!("/api/learning-groups/{}", fixture.group);
    let message = fixture.refused("DELETE", &group, Value::Null).await;
    assert!(message.contains("von Hand"), "{message}");

    fixture.reset("2026-10-02").await;
    fixture.ok("PUT", YEAR, year).await;
    let response = fixture.request("DELETE", &group, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn held_blocks_are_left_alone() {
    let mut fixture = Fixture::new().await;
    fixture.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let id = fixture.list().await["blocks"][0]["id"].clone();
    let record = format!("/api/lesson-blocks/{id}/record");
    let input = value!({
        "learning_unit_id": null, "remark": null, "technique_ids": [], "finished": false, "absent_student_ids": [],
    });
    let response = fixture.request("PUT", &record, Some(input)).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let cancel = fixture.action(0, "cancel").await;
    fixture.refused("POST", &cancel, value!({})).await;
    let split = fixture.action(0, "split").await;
    fixture
        .refused("POST", &split, value!({ "first_duration": 1 }))
        .await;
    let list = fixture.reset("2026-09-14").await;
    assert_eq!(list["blocks"][0]["id"], id);
    assert_eq!(list["blocks"][0]["held"], true);

    // Neither do changes to the timetable or the school year touch it.
    fixture.lessons(&[(2, 1, None)]).await;
    assert_eq!(fixture.blocks().await[0], "2026-09-14 1+2");
    let year = value!({ "name": "kurz", "start_date": "2026-09-15", "end_date": "2026-10-02" });
    fixture.refused("PUT", YEAR, year).await;

    // Without the record it follows the timetable again.
    let response = fixture.request("DELETE", &record, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    fixture.lessons(&[(2, 1, None)]).await;
    assert_eq!(fixture.blocks().await[0], "2026-09-15 1+1");
}

/// The learning units as "name first..last blocks missing".
fn unit_dates(plan: &Value) -> Vec<String> {
    plan["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|unit| {
            format!(
                "{} {}..{} {} {}",
                unit["name"].as_str().unwrap(),
                unit["first_date"].as_str().unwrap_or("-"),
                unit["last_date"].as_str().unwrap_or("-"),
                unit["block_count"],
                unit["missing_lessons"]
            )
        })
        .collect()
}

/// The names of the learning units at the blocks.
fn block_units(list: &Value) -> Vec<&str> {
    list["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|block| block["learning_unit"]["name"].as_str().unwrap_or("-"))
        .collect()
}

#[tokio::test]
async fn learning_units_move_with_the_blocks() {
    let mut f = Fixture::new().await;
    let area = f
        .ok(
            "POST",
            "/api/topic-areas",
            value!({ "name": "Holz", "competency_ids": [], "technique_ids": [] }),
        )
        .await["id"]
        .clone();
    let plan_uri = format!("/api/learning-groups/{}/learning-units", f.group);
    for (name, lesson_quota) in [("A", 3), ("B", 2)] {
        let unit = value!({
            "name": name, "topic_area_id": area, "kind": "workpiece",
            "lesson_quota": lesson_quota, "description": null, "competency_ids": [], "technique_ids": [],
        });
        f.ok("POST", &plan_uri, unit).await;
    }
    let plan = f.ok("GET", &plan_uri, Value::Null).await;
    assert_eq!(unit_dates(&plan), ["A -..- 0 3", "B -..- 0 2"]);

    // Four blocks of two lessons.
    f.lessons(&[(1, 1, None), (1, 2, None)]).await;
    let uri = format!("/api/learning-groups/{}/lesson-blocks", f.group);
    let extra = value!({ "date": "2026-10-02", "first_period": 1, "duration": 2 });
    f.ok("POST", &uri, extra).await;
    let list = f.list().await;
    assert_eq!(block_units(&list), ["A", "A", "B", "-"]);
    let plan = f.ok("GET", &plan_uri, Value::Null).await;
    assert_eq!(plan["lesson_budget"], 8);
    assert_eq!(
        unit_dates(&plan),
        [
            "A 2026-09-14..2026-09-21 2 0",
            "B 2026-09-28..2026-09-28 1 0"
        ]
    );

    // Cancelling the first block moves everything back.
    let first = list["blocks"][0]["id"].clone();
    let uri = format!("/api/lesson-blocks/{first}/cancel");
    let list = f.ok("POST", &uri, value!({ "reason": null })).await;
    assert_eq!(block_units(&list), ["-", "A", "A", "B"]);
    let plan = f.ok("GET", &plan_uri, Value::Null).await;
    assert_eq!(
        unit_dates(&plan),
        [
            "A 2026-09-21..2026-09-28 2 0",
            "B 2026-10-02..2026-10-02 1 0"
        ]
    );

    // After another one the last unit does not fit completely.
    let second = list["blocks"][1]["id"].clone();
    let uri = format!("/api/lesson-blocks/{second}/cancel");
    f.ok("POST", &uri, value!({ "reason": null })).await;
    let plan = f.ok("GET", &plan_uri, Value::Null).await;
    assert_eq!(
        unit_dates(&plan),
        ["A 2026-09-28..2026-10-02 2 0", "B -..- 0 1"]
    );
}
