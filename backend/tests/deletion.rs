//! Complete deletion of students and school years against the HTTP API,
//! starting from the example data (concept P6 to P9).

mod common;

use axum::http::StatusCode;
use chrono::NaiveDate;
use common::{Browser, TestApp, json};
use florg::{
    demo_data,
    entity::{
        absence, catalog, enrollment, group_membership, learning_group, learning_unit,
        lesson_block, lesson_record, note, observation, report_text, school_class,
        school_free_period, school_year, student, subject, technique, timetable, timetable_entry,
        topic_area,
    },
};
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter};
use serde_json::{Value, json as value};

/// Number of observations in the example data.
const ALL: u64 = 690;
/// Number of notes in the example data.
const NOTES: u64 = 43;

struct Fixture {
    app: TestApp,
    browser: Browser,
    /// The school year of the example data, 2027/28.
    year: i32,
    /// An empty school year, 2028/29.
    next: i64,
}

/// Number of rows of an entity.
macro_rules! rows {
    ($fixture:expr, $entity:ident) => {
        $entity::Entity::find()
            .count(&$fixture.app.db)
            .await
            .unwrap()
    };
}

impl Fixture {
    async fn new() -> Self {
        let app = TestApp::with_account().await;
        let today = NaiveDate::from_ymd_opt(2027, 11, 26).unwrap();
        demo_data::run(&app.db, false, false, today).await.unwrap();
        let year = school_year::Entity::find()
            .one(&app.db)
            .await
            .unwrap()
            .unwrap();
        let browser = app.sign_in().await;
        let mut fixture = Self {
            app,
            browser,
            year: year.id,
            next: 0,
        };
        let body =
            value!({ "name": "2028/29", "start_date": "2028-09-12", "end_date": "2029-07-27" });
        let next = fixture
            .send("POST", "/api/school-years", Some(body), StatusCode::CREATED)
            .await;
        fixture.next = next["id"].as_i64().unwrap();
        fixture
    }

    /// Sends a request, checks the status and returns the answer, if any.
    async fn send(
        &mut self,
        method: &str,
        uri: &str,
        body: Option<Value>,
        status: StatusCode,
    ) -> Value {
        let response = self.app.send(&mut self.browser, method, uri, body).await;
        assert_eq!(response.status(), status, "{method} {uri}");
        if status == StatusCode::NO_CONTENT {
            return Value::Null;
        }
        json(response).await
    }

    /// The student of the example data with two groups in three periods.
    async fn changer(&self) -> student::Model {
        let mut counts = std::collections::HashMap::new();
        for membership in group_membership::Entity::find()
            .all(&self.app.db)
            .await
            .unwrap()
        {
            *counts.entry(membership.student_id).or_insert(0) += 1;
        }
        let (id, _) = counts.into_iter().find(|(_, count)| *count == 3).unwrap();
        student::Entity::find_by_id(id)
            .one(&self.app.db)
            .await
            .unwrap()
            .unwrap()
    }

    /// Takes students over into the next school year.
    async fn transfer(&mut self, ids: &[i32]) {
        let uri = format!("/api/school-years/{}/students/transfer", self.next);
        let body = value!({ "student_ids": ids, "school_class_id": null });
        self.send("POST", &uri, Some(body), StatusCode::OK).await;
    }

    fn file_contains(&self, text: &str) -> bool {
        std::fs::read(&self.app.db_file)
            .unwrap()
            .windows(text.len())
            .any(|window| window == text.as_bytes())
    }
}

#[tokio::test]
async fn deletion_endpoints_need_a_session() {
    let app = TestApp::with_account().await;
    let mut browser = Browser::default();
    for (method, uri) in [
        ("GET", "/api/students/1/deletion"),
        ("DELETE", "/api/students/1"),
        ("GET", "/api/school-years/1/deletion"),
        ("DELETE", "/api/school-years/1"),
    ] {
        let body = Some(value!({ "name": "x" }));
        let response = app.send(&mut browser, method, uri, body).await;
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {uri}"
        );
    }
}

#[tokio::test]
async fn unknown_students_and_school_years_are_not_found() {
    let mut f = Fixture::new().await;
    for (method, uri) in [
        ("GET", "/api/students/9999/deletion"),
        ("DELETE", "/api/students/9999"),
        ("GET", "/api/school-years/9999/deletion"),
        ("DELETE", "/api/school-years/9999"),
    ] {
        let body = Some(value!({ "name": "x" }));
        f.send(method, uri, body, StatusCode::NOT_FOUND).await;
    }
}

#[tokio::test]
async fn student_is_deleted_from_all_school_years() {
    let mut f = Fixture::new().await;
    let id = f.changer().await.id;
    f.transfer(&[id]).await;

    let uri = format!("/api/students/{id}");
    let extent = f
        .send("GET", &format!("{uri}/deletion"), None, StatusCode::OK)
        .await;
    assert_eq!(
        extent,
        value!({ "school_years": ["2028/29", "2027/28"], "learning_groups": 2, "absences": 0,
            "observations": 0, "notes": 0, "report_texts": 0 })
    );

    f.send("DELETE", &uri, None, StatusCode::NO_CONTENT).await;
    f.send("DELETE", &uri, None, StatusCode::NOT_FOUND).await;
    let left = enrollment::Entity::find()
        .filter(enrollment::Column::StudentId.eq(id))
        .count(&f.app.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
    // Everybody and everything else stays.
    assert_eq!(rows!(f, student), 139);
    assert_eq!(rows!(f, enrollment), 139);
    assert_eq!(rows!(f, group_membership), 137);
    assert_eq!(rows!(f, learning_group), 8);
    assert_eq!(rows!(f, lesson_block), 409);
}

#[tokio::test]
async fn absences_and_observations_go_with_their_student() {
    let mut f = Fixture::new().await;
    let absence = absence::Entity::find().one(&f.app.db).await.unwrap();
    let uri = format!("/api/students/{}", absence.unwrap().student_id);
    let extent = f
        .send("GET", &format!("{uri}/deletion"), None, StatusCode::OK)
        .await;
    let absences = extent["absences"].as_u64().unwrap();
    assert!(absences > 0);
    let observations = extent["observations"].as_u64().unwrap();
    assert!(observations > 0);
    let notes = extent["notes"].as_u64().unwrap();
    f.send("DELETE", &uri, None, StatusCode::NO_CONTENT).await;
    assert_eq!(rows!(f, note), NOTES - notes);
    assert_eq!(rows!(f, absence), 33 - absences);
    assert_eq!(rows!(f, observation), ALL - observations);
    // The records themselves stay.
    assert_eq!(rows!(f, lesson_record), 100);
}

#[tokio::test]
async fn report_texts_go_with_their_student() {
    let mut f = Fixture::new().await;
    let text = report_text::Entity::find().one(&f.app.db).await.unwrap();
    let entry = enrollment::Entity::find_by_id(text.unwrap().enrollment_id)
        .one(&f.app.db)
        .await
        .unwrap()
        .unwrap();
    let uri = format!("/api/students/{}", entry.student_id);
    let extent = f
        .send("GET", &format!("{uri}/deletion"), None, StatusCode::OK)
        .await;
    assert_eq!(extent["report_texts"], 1);
    f.send("DELETE", &uri, None, StatusCode::NO_CONTENT).await;
    assert_eq!(rows!(f, report_text), 1);
}

#[tokio::test]
async fn school_year_is_deleted_with_everything_in_it() {
    let mut f = Fixture::new().await;
    let kept = f.changer().await.id;
    f.transfer(&[kept]).await;
    let next_periods = school_free_period::Entity::find()
        .filter(school_free_period::Column::SchoolYearId.eq(f.next))
        .count(&f.app.db)
        .await
        .unwrap();
    // The next school year has its own group, member, lesson and blocks.
    let next = format!("/api/school-years/{}", f.next);
    let subject = subject::Entity::find()
        .one(&f.app.db)
        .await
        .unwrap()
        .unwrap();
    let body = value!({ "name": "8a Technik", "subject_id": subject.id });
    let uri = format!("{next}/learning-groups");
    let group = f.send("POST", &uri, Some(body), StatusCode::CREATED).await["id"].clone();
    let uri = format!("/api/learning-groups/{group}/members");
    let body = value!({ "student_ids": [kept] });
    f.send("POST", &uri, Some(body), StatusCode::OK).await;
    let area = topic_area::Entity::find()
        .one(&f.app.db)
        .await
        .unwrap()
        .unwrap();
    let body = value!({ "name": "Regal", "topic_area_id": area.id, "kind": "workpiece",
        "lesson_quota": 10, "description": null, "competency_ids": [], "technique_ids": [] });
    let uri = format!("/api/learning-groups/{group}/learning-units");
    f.send("POST", &uri, Some(body), StatusCode::CREATED).await;
    let body = value!({ "name": "Plan", "valid_from": "2028-09-12", "cycle_length": 1 });
    let uri = format!("{next}/timetables");
    let table = f.send("POST", &uri, Some(body), StatusCode::CREATED).await["id"].clone();
    let body = value!({ "entries": [
        { "learning_group_id": group, "weekday": 1, "period": 1, "cycle_week": null }
    ] });
    let uri = format!("/api/timetables/{table}/entries");
    f.send("PUT", &uri, Some(body), StatusCode::OK).await;
    let next_blocks = rows!(f, lesson_block) - 409;
    assert!(next_blocks > 0);

    let uri = format!("/api/school-years/{}", f.year);
    let extent = f
        .send("GET", &format!("{uri}/deletion"), None, StatusCode::OK)
        .await;
    assert_eq!(
        extent,
        value!({
            "students_deleted": 139,
            "students_kept": 1,
            "learning_groups": 8,
            "learning_units": 10,
            "timetables": 2,
            "lesson_blocks": 409,
            "lesson_records": 100,
            "absences": 33,
            "observations": ALL,
            "notes": NOTES,
            "report_texts": 2,
            "free_periods": 18,
        })
    );

    // A wrong name deletes nothing.
    let wrong = Some(value!({ "name": "2028/29" }));
    f.send("DELETE", &uri, wrong, StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    assert_eq!(rows!(f, student), 140);

    let name = Some(value!({ "name": "2027/28" }));
    f.send("DELETE", &uri, name, StatusCode::NO_CONTENT).await;

    let left = student::Entity::find().all(&f.app.db).await.unwrap();
    assert_eq!(left.iter().map(|s| s.id).collect::<Vec<_>>(), [kept]);
    // Only the next school year is left, and it is complete.
    assert_eq!(rows!(f, school_year), 1);
    assert_eq!(rows!(f, lesson_record), 0);
    assert_eq!(rows!(f, absence), 0);
    assert_eq!(rows!(f, observation), 0);
    assert_eq!(rows!(f, enrollment), 1);
    assert_eq!(rows!(f, learning_group), 1);
    assert_eq!(rows!(f, group_membership), 1);
    assert_eq!(rows!(f, timetable), 1);
    assert_eq!(rows!(f, timetable_entry), 1);
    assert_eq!(rows!(f, lesson_block), next_blocks);
    assert_eq!(rows!(f, school_free_period), next_periods);
    assert_eq!(rows!(f, learning_unit), 1);
    // These belong to no school year.
    assert_eq!(rows!(f, topic_area), 4);
    assert_eq!(rows!(f, technique), 9);
    assert_eq!(rows!(f, catalog), 2);
    assert_eq!(rows!(f, subject), 4);
    assert_eq!(rows!(f, school_class), 8);
}

#[tokio::test]
async fn deleted_data_is_overwritten_in_the_database_file() {
    let mut f = Fixture::new().await;
    let uri = format!("/api/school-years/{}/students", f.year);
    let mut ids = Vec::new();
    for name in ["Zyxwvut-Eins", "Zyxwvut-Zwei"] {
        let body = value!({ "first_name": name, "form_of_address": "name_only" });
        let created = f.send("POST", &uri, Some(body), StatusCode::CREATED).await;
        ids.push(created["id"].clone());
    }
    assert!(f.file_contains("Zyxwvut-Eins"));

    let uri = format!("/api/students/{}", ids[0]);
    f.send("DELETE", &uri, None, StatusCode::NO_CONTENT).await;
    assert!(!f.file_contains("Zyxwvut-Eins"));
    assert!(f.file_contains("Zyxwvut-Zwei"));

    let uri = format!("/api/school-years/{}", f.year);
    let name = Some(value!({ "name": "2027/28" }));
    f.send("DELETE", &uri, name, StatusCode::NO_CONTENT).await;
    assert!(!f.file_contains("Zyxwvut"));
}
