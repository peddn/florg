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
}

fn changes(created: usize, changed: usize, removed: usize) -> Value {
    value!({ "created": created, "changed": changed, "removed": removed })
}

#[tokio::test]
async fn lesson_blocks_need_a_session() {
    let app = TestApp::with_account().await;
    let uri = "/api/learning-groups/1/lesson-blocks";
    let response = app.get(&mut Browser::default(), uri).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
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
