//! Timetables and their lessons against the HTTP API.

mod common;

use axum::{
    body::Body,
    http::{Response, StatusCode},
};
use common::{Browser, TestApp, json};
use serde_json::{Value, json as value};

/// A signed-in session with the school year 2026/27 and two learning
/// groups.
struct Fixture {
    app: TestApp,
    browser: Browser,
    year: i64,
    subject: i64,
    first: i64,
    second: i64,
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let browser = app.sign_in().await;
        let mut fixture = Self {
            app,
            browser,
            year: 0,
            subject: 0,
            first: 0,
            second: 0,
        };
        fixture.year = fixture
            .id(
                "/api/school-years",
                value!({ "name": "2026/27", "start_date": "2026-09-15", "end_date": "2027-07-30" }),
            )
            .await;
        fixture.subject = fixture
            .id(
                "/api/subjects",
                value!({ "name": "Technik", "short_name": "Te" }),
            )
            .await;
        fixture.first = fixture.group(fixture.year, "7a Technik").await;
        fixture.second = fixture.group(fixture.year, "7b Technik").await;
        fixture
    }

    async fn request(&mut self, method: &str, uri: &str, body: Option<Value>) -> Response<Body> {
        self.app.send(&mut self.browser, method, uri, body).await
    }

    /// Sends a request that must be refused and returns the message.
    async fn refused(&mut self, method: &str, uri: &str, body: Option<Value>) -> String {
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

    async fn done(&mut self, method: &str, uri: &str, body: Option<Value>) {
        let response = self.request(method, uri, body).await;
        assert!(
            response.status().is_success(),
            "{method} {uri}: {}",
            response.status()
        );
    }

    async fn id(&mut self, uri: &str, body: Value) -> i64 {
        let response = self.request("POST", uri, Some(body)).await;
        assert_eq!(response.status(), StatusCode::CREATED, "POST {uri}");
        json(response).await["id"].as_i64().unwrap()
    }

    async fn group(&mut self, year: i64, name: &str) -> i64 {
        let body = value!({ "name": name, "subject_id": self.subject });
        self.id(&format!("/api/school-years/{year}/learning-groups"), body)
            .await
    }

    fn uri(&self) -> String {
        format!("/api/school-years/{}/timetables", self.year)
    }

    async fn timetable(&mut self, body: Value) -> String {
        let uri = self.uri();
        format!("/api/timetables/{}", self.id(&uri, body).await)
    }

    async fn overview(&mut self) -> Value {
        let uri = self.uri();
        let response = self.request("GET", &uri, None).await;
        assert_eq!(response.status(), StatusCode::OK);
        json(response).await
    }
}

fn weekly(valid_from: &str) -> Value {
    value!({ "name": "Plan", "valid_from": valid_from, "cycle_length": 1 })
}

fn alternating(valid_from: &str, anchor: &str) -> Value {
    value!({
        "name": "Plan", "valid_from": valid_from,
        "cycle_length": 2, "cycle_anchor_date": anchor,
    })
}

fn lesson(group: i64, weekday: i32, period: i32, week: Option<i32>) -> Value {
    value!({
        "learning_group_id": group, "weekday": weekday,
        "period": period, "cycle_week": week,
    })
}

#[tokio::test]
async fn timetables_need_a_session() {
    let app = TestApp::with_account().await;
    for (method, uri) in [
        ("GET", "/api/school-years/1/timetables"),
        ("POST", "/api/school-years/1/timetables"),
        ("PUT", "/api/timetables/1"),
        ("DELETE", "/api/timetables/1"),
        ("PUT", "/api/timetables/1/entries"),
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
async fn a_timetable_ends_when_the_next_one_starts() {
    let mut fixture = Fixture::new().await;
    fixture.timetable(weekly("2027-02-15")).await;
    fixture.timetable(weekly("2026-09-15")).await;

    let overview = fixture.overview().await;
    let ranges: Vec<_> = overview["timetables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|table| (table["valid_from"].clone(), table["valid_to"].clone()))
        .collect();
    assert_eq!(
        ranges,
        [
            (value!("2026-09-15"), value!("2027-02-14")),
            (value!("2027-02-15"), value!("2027-07-30")),
        ]
    );

    let uri = fixture.uri();
    let message = fixture
        .refused("POST", &uri, Some(weekly("2027-02-15")))
        .await;
    assert!(message.contains("beginnt schon"), "{message}");
    let message = fixture
        .refused("POST", &uri, Some(weekly("2027-08-01")))
        .await;
    assert!(message.contains("nicht im Schuljahr"), "{message}");
}

#[tokio::test]
async fn week_a_must_be_a_school_week() {
    let mut fixture = Fixture::new().await;
    let uri = fixture.uri();
    // Any day of the week will do. Its Monday is stored, even though this
    // one lies before the first school day.
    fixture
        .timetable(alternating("2026-10-01", "2026-09-17"))
        .await;
    let overview = fixture.overview().await;
    assert_eq!(overview["school_weeks"][0], "2026-09-14");
    assert_eq!(overview["timetables"][0]["cycle_anchor_date"], "2026-09-14");

    // Christmas holidays.
    let body = alternating("2026-11-02", "2026-12-28");
    let message = fixture.refused("POST", &uri, Some(body)).await;
    assert!(message.contains("mindestens einem Schultag"), "{message}");
    let body = value!({ "name": "x", "valid_from": "2026-11-02", "cycle_length": 2 });
    fixture.refused("POST", &uri, Some(body)).await;
    let body = value!({ "name": "x", "valid_from": "2026-11-02", "cycle_length": 3 });
    fixture.refused("POST", &uri, Some(body)).await;
}

#[tokio::test]
async fn lessons_are_replaced_together_or_not_at_all() {
    let mut fixture = Fixture::new().await;
    let (first, second) = (fixture.first, fixture.second);
    let table = fixture
        .timetable(alternating("2026-09-15", "2026-09-15"))
        .await;
    let uri = format!("{table}/entries");

    let good = [
        lesson(first, 1, 1, None),
        lesson(first, 2, 10, Some(1)),
        lesson(second, 2, 10, Some(2)),
    ];
    let body = value!({ "entries": good });
    fixture.done("PUT", &uri, Some(body)).await;
    let saved = fixture.overview().await["timetables"][0]["entries"].clone();
    assert_eq!(saved, value!(good));

    let other_year = fixture
        .id(
            "/api/school-years",
            value!({ "name": "2027/28", "start_date": "2027-09-14", "end_date": "2028-07-28" }),
        )
        .await;
    let foreign = fixture.group(other_year, "8a Technik").await;
    for bad in [
        // The place is taken: twice every week, or by "every week" and A.
        vec![lesson(first, 1, 1, None), lesson(second, 1, 1, None)],
        vec![lesson(first, 1, 1, None), lesson(second, 1, 1, Some(1))],
        vec![lesson(first, 1, 1, Some(2)), lesson(second, 1, 1, Some(2))],
        vec![lesson(first, 6, 1, None)],
        vec![lesson(first, 1, 0, None)],
        vec![lesson(first, 1, 11, None)],
        vec![lesson(first, 1, 1, Some(3))],
        vec![lesson(foreign, 1, 1, None)],
    ] {
        fixture
            .refused("PUT", &uri, Some(value!({ "entries": bad })))
            .await;
    }
    let after = fixture.overview().await["timetables"][0]["entries"].clone();
    assert_eq!(after, saved);

    fixture
        .done("PUT", &uri, Some(value!({ "entries": [] })))
        .await;
    let entries = fixture.overview().await["timetables"][0]["entries"].clone();
    assert_eq!(entries, value!([]));
}

#[tokio::test]
async fn the_cycle_only_ends_without_lessons_for_a_or_b() {
    let mut fixture = Fixture::new().await;
    let group = fixture.first;
    let table = fixture
        .timetable(alternating("2026-09-15", "2026-09-15"))
        .await;
    let entries = format!("{table}/entries");
    let body = value!({ "entries": [lesson(group, 1, 1, Some(1))] });
    fixture.done("PUT", &entries, Some(body)).await;

    let message = fixture
        .refused("PUT", &table, Some(weekly("2026-09-15")))
        .await;
    assert!(message.contains("nur für A oder B"), "{message}");

    let body = value!({ "entries": [lesson(group, 1, 1, None)] });
    fixture.done("PUT", &entries, Some(body)).await;
    fixture
        .done("PUT", &table, Some(weekly("2026-09-15")))
        .await;
    let body = value!({ "entries": [lesson(group, 1, 1, Some(1))] });
    fixture.refused("PUT", &entries, Some(body)).await;
}

#[tokio::test]
async fn a_copy_is_independent_of_its_source() {
    let mut fixture = Fixture::new().await;
    let group = fixture.first;
    let source = fixture.timetable(weekly("2026-09-15")).await;
    let body = value!({ "entries": [lesson(group, 1, 1, None)] });
    fixture
        .done("PUT", &format!("{source}/entries"), Some(body))
        .await;

    let source_id: i64 = source.rsplit('/').next().unwrap().parse().unwrap();
    let mut body = weekly("2027-02-15");
    body["copy_from_id"] = value!(source_id);
    fixture.timetable(body).await;
    fixture.done("DELETE", &source, None).await;

    let overview = fixture.overview().await;
    assert_eq!(overview["timetables"].as_array().unwrap().len(), 1);
    assert_eq!(
        overview["timetables"][0]["entries"],
        value!([lesson(group, 1, 1, None)])
    );

    // A source that does not exist creates nothing.
    let uri = fixture.uri();
    let mut body = weekly("2027-03-01");
    body["copy_from_id"] = value!(source_id);
    fixture.refused("POST", &uri, Some(body)).await;
    let overview = fixture.overview().await;
    assert_eq!(overview["timetables"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn groups_and_school_years_in_use_are_kept() {
    let mut fixture = Fixture::new().await;
    let (first, second) = (fixture.first, fixture.second);
    let table = fixture.timetable(weekly("2026-09-15")).await;
    let body = value!({ "entries": [lesson(first, 1, 1, None)] });
    fixture
        .done("PUT", &format!("{table}/entries"), Some(body))
        .await;

    let group_uri = format!("/api/learning-groups/{first}");
    let message = fixture.refused("DELETE", &group_uri, None).await;
    assert!(message.contains("Stundenplan"), "{message}");
    let body = value!({ "entries": [] });
    fixture
        .done("PUT", &format!("{table}/entries"), Some(body))
        .await;
    fixture.done("DELETE", &group_uri, None).await;
    fixture
        .done("DELETE", &format!("/api/learning-groups/{second}"), None)
        .await;

    let year_uri = format!("/api/school-years/{}", fixture.year);
    let message = fixture.refused("DELETE", &year_uri, None).await;
    assert!(message.contains("Stundenpläne"), "{message}");
    fixture.done("DELETE", &table, None).await;
    fixture.done("DELETE", &year_uri, None).await;
}

#[tokio::test]
async fn changes_to_the_school_year_must_fit_its_timetables() {
    let mut fixture = Fixture::new().await;
    // Week A is the week of 5 October.
    fixture
        .timetable(alternating("2026-09-15", "2026-10-05"))
        .await;
    let year_uri = format!("/api/school-years/{}", fixture.year);
    let year =
        |start: &str| value!({ "name": "2026/27", "start_date": start, "end_date": "2027-07-30" });
    let message = fixture
        .refused("PUT", &year_uri, Some(year("2026-09-16")))
        .await;
    assert!(message.contains("außerhalb des Schuljahres"), "{message}");

    let periods_uri = format!("{year_uri}/free-periods");
    let free = |start: &str, end: &str| value!({ "name": "Frei", "kind": "other", "start_date": start, "end_date": end });
    // One school day left keeps the week a school week.
    let id = fixture
        .id(&periods_uri, free("2026-10-05", "2026-10-08"))
        .await;
    let message = fixture
        .refused(
            "PUT",
            &format!("/api/free-periods/{id}"),
            Some(free("2026-10-05", "2026-10-09")),
        )
        .await;
    assert!(message.contains("A-Woche"), "{message}");
    fixture
        .refused("POST", &periods_uri, Some(free("2026-10-09", "2026-10-09")))
        .await;

    // Nothing of the refused changes was saved.
    let response = fixture.request("GET", &year_uri, None).await;
    let detail = json(response).await;
    assert_eq!(detail["start_date"], "2026-09-15");
    let ends: Vec<_> = detail["free_periods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|period| period["name"] == "Frei")
        .map(|period| period["end_date"].clone())
        .collect();
    assert_eq!(ends, ["2026-10-08"]);
}
