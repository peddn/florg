//! The week of all learning groups against the HTTP API, with the example
//! data of 2026/27 (concept W1).

mod common;

use axum::http::StatusCode;
use chrono::NaiveDate;
use common::{Browser, TestApp, json};
use florg::demo_data;
use serde_json::Value;

struct Fixture {
    app: TestApp,
    browser: Browser,
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        demo_data::run(&app.db, false, false, today).await.unwrap();
        let browser = app.sign_in().await;
        Self { app, browser }
    }

    async fn week(&mut self, query: &str) -> Value {
        let uri = format!("/api/school-years/1/week?{query}");
        let response = self.app.get(&mut self.browser, &uri).await;
        assert_eq!(response.status(), StatusCode::OK, "GET {uri}");
        json(response).await
    }
}

/// The blocks of a day as "group first+duration: content".
fn blocks(week: &Value, day: usize) -> Vec<String> {
    week["days"][day]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|block| {
            let content = if block["status"] == "cancelled" {
                format!("Ausfall {}", block["cancel_reason"].as_str().unwrap())
            } else if block["unplanned"] == true {
                "unverplant".to_owned()
            } else {
                let name = &block["learning_unit"]["name"];
                name.as_str().unwrap_or("-").to_owned()
            };
            format!(
                "{} {}+{}: {content}",
                block["learning_group_name"].as_str().unwrap(),
                block["first_period"],
                block["duration"]
            )
        })
        .collect()
}

#[tokio::test]
async fn week_needs_a_session_and_a_school_year() {
    let app = TestApp::with_account().await;
    let uri = "/api/school-years/1/week?day=2026-09-21";
    let response = app.get(&mut Browser::default(), uri).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let mut browser = app.sign_in().await;
    let response = app.get(&mut browser, uri).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn week_shows_all_groups_with_their_learning_units() {
    let mut f = Fixture::new().await;
    // Any day leads to its whole week.
    let week = f.week("day=2026-09-23").await;
    assert_eq!(week["monday"], "2026-09-21");
    assert_eq!(week["previous"], "2026-09-14");
    assert_eq!(week["next"], "2026-09-28");
    // The first school week is a week A.
    assert_eq!(week["cycle_week"], 2);
    assert_eq!(
        blocks(&week, 0),
        [
            "7a Technik 1+1: Sicher arbeiten in der Werkstatt",
            "7a Technik 2+1: Ausfall Schulversammlung",
            "5a Werken 3+2: -",
            "6a Werken 5+2: -",
        ]
    );
    assert_eq!(
        blocks(&week, 1),
        [
            "7b Technik 1+2: Ausfall Wandertag",
            "8a/b Technik Gruppe 2 3+3: -",
        ]
    );
    // Created by hand to replace the cancelled block.
    assert!(blocks(&week, 4).contains(&"7b Technik 1+2: Nistkasten".to_owned()));

    let unit = &week["days"][0]["blocks"][0]["learning_unit"];
    assert_eq!(
        unit["description"],
        "Werkraumordnung, Schutzausrüstung, Handwerkzeuge"
    );
    assert_eq!(
        unit["techniques"],
        serde_json::json!(["Anreißen", "Sägen", "Schleifen"])
    );
}

#[tokio::test]
async fn blocks_after_the_last_unit_are_unplanned() {
    let mut f = Fixture::new().await;
    let week = f.week("day=2027-07-26").await;
    assert_eq!(week["next"], Value::Null);
    let all: Vec<_> = (0..5).flat_map(|day| blocks(&week, day)).collect();
    assert!(
        all.contains(&"7a Technik 3+2: unverplant".to_owned()),
        "{all:?}"
    );
    // Groups without a plan are not marked.
    assert!(all.contains(&"5a Werken 3+2: -".to_owned()), "{all:?}");
}

#[tokio::test]
async fn free_days_are_named_and_holidays_can_be_skipped() {
    let mut f = Fixture::new().await;
    // The Saturday after Christmas belongs to a week that has started.
    let week = f.week("day=2026-12-26").await;
    assert_eq!(week["monday"], "2026-12-21");
    let days = week["days"].as_array().unwrap();
    assert_eq!(days[2]["free_periods"], serde_json::json!([]));
    assert_eq!(
        days[4]["free_periods"],
        serde_json::json!(["Weihnachtsferien", "1. Weihnachtstag"])
    );
    assert!(blocks(&week, 4).is_empty());

    // A week without any school day can be opened, but not first.
    let free = f.week("day=2026-12-28").await;
    assert_eq!(free["monday"], "2026-12-28");
    assert_eq!(free["cycle_week"], Value::Null);
    let start = f.week("day=2026-12-26&next_school_day=true").await;
    assert_eq!(start["monday"], "2027-01-11");
}

#[tokio::test]
async fn days_outside_the_school_year_lead_to_its_ends() {
    let mut f = Fixture::new().await;
    for query in ["day=2026-08-01", "day=2026-08-01&next_school_day=true"] {
        let first = f.week(query).await;
        assert_eq!(first["monday"], "2026-09-14");
        assert_eq!(first["previous"], Value::Null);
        // School starts on a Tuesday.
        assert_eq!(first["days"][0]["in_school_year"], false);
        assert_eq!(first["days"][1]["in_school_year"], true);
    }
    for query in ["day=2027-09-01", "day=2027-09-01&next_school_day=true"] {
        assert_eq!(f.week(query).await["monday"], "2027-07-26");
    }
}
