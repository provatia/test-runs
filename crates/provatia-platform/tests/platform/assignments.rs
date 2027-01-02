//! Rooms and assignments: an entry's room, staff members assigned by an
//! administrator to an examination or to one room of it, and by the creation
//! of an examination to the whole of it, and what an assignment lets an
//! invigilator or a coordinator who is not an administrator act on and read
//! in an examination with rooms.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, ExaminationId, OrganizationId, StaffMemberId};
use reqwest::header::{CONTENT_TYPE, IF_MATCH, LOCATION};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::examinations::{algebra, draft};
use crate::instance::document::Read;
use crate::instance::staff_operations::{body, filled, identifier_of_none, with_body};
use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::operations::{Operation, staff_operations};
use crate::photos::telephone_photo;
use crate::score_reports::{self, reports_of};
use crate::support::{
    KERNEL, audit_trail, description, published_entries, rank_by_scores, signed_in, staff_member_id,
};

/// A published examination open now, of 40 entries, the first 20 in the
/// room "Lab 2" and the others in "Lab 3", in an organisation that holds
/// photos; with an administrator, and the invigilator Sari assigned to
/// "Lab 2".
struct Rooms {
    instance: Instance,
    organization: OrganizationId,
    administrator: String,
    sari: String,
    examination: ExaminationId,
    entries: Vec<(EntryId, String)>,
}

impl Rooms {
    async fn open() -> Self {
        let (instance, organization, examination, entries) = published_entries(KERNEL, 40).await;
        let administrator = instance
            .staff_session(organization, "rina@example.org", &[Role::Administrator])
            .await;
        let sari = instance
            .staff_session(organization, "sari@example.org", &[Role::Invigilator])
            .await;
        let rooms = Self {
            instance,
            organization,
            administrator,
            sari,
            examination,
            entries,
        };
        for (place, (entry, _)) in rooms.entries.iter().enumerate() {
            let room = if place < 20 { "Lab 2" } else { "Lab 3" };
            let given = rooms
                .give_room(&rooms.administrator, *entry, &json!(room))
                .await;
            assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
        }
        let assigned = rooms
            .assign(
                "sari@example.org",
                &json!([
                    { "examination": examination, "room": "Lab 2" },
                ]),
            )
            .await;
        assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
        rooms
    }

    /// The answer to giving `entry` the room `room` with `session`.
    async fn give_room(&self, session: &str, entry: EntryId, room: &Value) -> Answer {
        self.instance
            .patch(
                &format!("/v1/examinations/{}/entries/{entry}", self.examination),
                session,
                &json!({ "room": room }),
            )
            .await
    }

    /// The answer to moving `entry`, which has no attempt, into the room
    /// `room` of `examination`, with the session of the room Lab 2.
    async fn move_entry(
        &self,
        entry: EntryId,
        examination: &impl serde::Serialize,
        room: &str,
    ) -> Answer {
        self.instance
            .post(
                &format!("/v1/examinations/{}/entries/{entry}/move", self.examination),
                &self.sari,
                &json!({
                    "examination": examination,
                    "reason": "Taken ill, 09:20",
                    "room": room,
                    "attempt": null,
                    "attempt_open": false,
                }),
            )
            .await
    }

    /// The answer to the administrator's assigning the staff member of
    /// `email_address` to `assignments`.
    async fn assign(&self, email_address: &str, assignments: &Value) -> Answer {
        let member = staff_member_id(&self.instance, email_address).await;
        self.instance
            .patch(
                &format!("/v1/staff-members/{member}"),
                &self.administrator,
                &json!({ "assignments": assignments }),
            )
            .await
    }

    /// The answer to `method` on `path` with `session`.
    async fn send(&self, session: &str, method: Method, path: &str) -> Answer {
        self.instance
            .with_session(method, path, session)
            .send_checked()
            .await
    }

    /// What `session` reads at `path`.
    async fn read(&self, session: &str, path: &str) -> Value {
        self.send(session, Method::GET, path)
            .await
            .json_with(StatusCode::OK)
    }

    /// The assignments of the staff member of `session`, each as JSON.
    async fn assignments_of(&self, session: &str) -> BTreeSet<String> {
        let me = self.read(session, "/v1/me").await;
        let assignments = me["assignments"].as_array().expect("assignments");
        assignments.iter().map(Value::to_string).collect()
    }

    /// Gives the examination the rooms `named`.
    async fn name_rooms(&self, named: &Value) {
        let given = self
            .instance
            .patch(
                &format!("/v1/examinations/{}", self.examination),
                &self.administrator,
                &json!({ "rooms": named }),
            )
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }

    /// Enters the access code of each entry of `range`, which then waits.
    async fn wait(&self, range: std::ops::Range<usize>) {
        for (_, code) in &self.entries[range] {
            let entered = self.instance.enter(&code).await;
            assert!(entered.status().is_success(), "{}", entered.text());
        }
    }

    /// The candidate record of an entry of `room`.
    async fn record_in(&self, room: &str) -> String {
        let listed = self
            .send(
                &self.administrator,
                Method::GET,
                &format!("/v1/examinations/{}/entries?limit=100", self.examination),
            )
            .await;
        listed.json::<Value>()["data"]
            .as_array()
            .expect("entries")
            .iter()
            .find(|entry| entry["room"] == room)
            .and_then(|entry| entry["candidate_record"].as_str())
            .expect("a candidate record")
            .to_owned()
    }

    /// The group `name` the administrator makes of `records`.
    async fn group(&self, name: &str, records: &[&str]) -> String {
        let post = async |path: &str, body: &Value| {
            let answer = self.instance.post(path, &self.administrator, body).await;
            assert!(answer.status().is_success(), "{}", answer.text());
            answer.json::<Value>()
        };
        let created = post("/v1/groups", &json!({ "name": name })).await;
        let group = created["id"].as_str().expect("an identifier").to_owned();
        let members = json!({ "candidate_records": records });
        post(&format!("/v1/groups/{group}/members"), &members).await;
        group
    }

    /// The states of the entries, in their order.
    async fn states(&self) -> Vec<String> {
        let listed = self
            .send(
                &self.administrator,
                Method::GET,
                &format!("/v1/examinations/{}/entries?limit=100", self.examination),
            )
            .await;
        let data: Vec<Value> = listed.json::<Value>()["data"]
            .as_array()
            .expect("entries")
            .clone();
        self.entries
            .iter()
            .map(|(entry, _)| {
                data.iter()
                    .find(|listed| listed["id"] == entry.to_string())
                    .and_then(|listed| listed["state"].as_str())
                    .expect("the entry")
                    .to_owned()
            })
            .collect()
    }
}

/// platform/assignments#Invigilator assigned to a room
/// platform/assignments#Coordinator assigning an invigilator
/// platform/assignments#Assignments of a staff member
#[tokio::test]
async fn an_administrator_assigns_an_invigilator_to_a_room_and_she_is_returned_with_it() {
    let rooms = Rooms::open().await;
    let sari = staff_member_id(&rooms.instance, "sari@example.org").await;

    let retrieved = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/staff-members/{sari}"),
        )
        .await;
    assert_eq!(
        retrieved.json::<Value>()["assignments"],
        json!([{ "examination": rooms.examination, "room": "Lab 2" }])
    );
    let by_invigilator = rooms
        .instance
        .patch(
            &format!("/v1/staff-members/{sari}"),
            &rooms.sari,
            &json!({ "assignments": [{ "examination": rooms.examination, "room": null }] }),
        )
        .await;
    assert_eq!(by_invigilator.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        by_invigilator.json::<Value>()["code"],
        "administrator_required"
    );
    let coordinator = rooms
        .instance
        .staff_session(rooms.organization, "dewi@example.org", &[Role::Coordinator])
        .await;
    let by_coordinator = rooms
        .instance
        .patch(
            &format!("/v1/staff-members/{sari}"),
            &coordinator,
            &json!({ "assignments": [{ "examination": rooms.examination, "room": "Lab 3" }] }),
        )
        .await;
    assert_eq!(by_coordinator.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        by_coordinator.json::<Value>()["code"],
        "administrator_required"
    );
    let kept = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/staff-members/{sari}"),
        )
        .await;
    assert_eq!(
        kept.json::<Value>()["assignments"],
        json!([{ "examination": rooms.examination, "room": "Lab 2" }])
    );
}

/// A room given beside the one held, and one of two taken away, each stand in
/// the audit trail; the same rooms again do not.
#[tokio::test]
async fn each_change_of_a_staff_member_s_rooms_is_recorded() {
    let rooms = Rooms::open().await;
    let recorded = async || {
        let trail = audit_trail(&rooms.instance).await;
        let actions = trail.iter().map(|(_, action, _)| action);
        actions.filter(|action| *action == "staff.update").count()
    };
    let before = recorded().await;
    let mut counts = Vec::new();

    for held in [&["Lab 2", "Lab 3"][..], &["Lab 3"], &["Lab 3"]] {
        let assignments: Vec<_> = held
            .iter()
            .map(|room| json!({ "examination": rooms.examination, "room": room }))
            .collect();
        let assigned = rooms.assign("sari@example.org", &json!(assignments)).await;
        assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
        counts.push(recorded().await - before);
    }

    assert_eq!(counts, [1, 2, 2]);
}

/// The unknown examination has the greatest identifier and stands first, so
/// that its place in the request is not its place in order.
#[tokio::test]
async fn an_assignment_to_an_unknown_examination_is_named_by_its_place_in_the_request() {
    let rooms = Rooms::open().await;
    let unknown = ExaminationId::from(Uuid::from_u128(u128::MAX));

    let refused = rooms
        .assign(
            "sari@example.org",
            &json!([
                { "examination": unknown, "room": "Lab 2" },
                { "examination": rooms.examination, "room": "Lab 3" },
            ]),
        )
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let fields: Vec<Value> = refused.json::<Value>()["errors"]
        .as_array()
        .expect("the errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(fields, ["/assignments/0/examination"]);
}

/// The deletion of the examination is held open in its transaction, which no
/// request can be made to wait at.
#[tokio::test]
async fn an_assignment_to_an_examination_deleted_meanwhile_is_refused_naming_it() {
    let rooms = Rooms::open().await;
    let deleted: ExaminationId = draft(&rooms.instance, &rooms.administrator)
        .await
        .parse()
        .expect("an examination");
    let mut deletion = rooms
        .instance
        .database
        .pool
        .begin()
        .await
        .expect("a transaction");
    sqlx::query("DELETE FROM examinations WHERE examination_id = $1")
        .bind(deleted.uuid())
        .execute(&mut *deletion)
        .await
        .expect("the draft deleted");

    let assignments = json!([{ "examination": deleted, "room": null }]);
    let (refused, ()) = tokio::join!(rooms.assign("sari@example.org", &assignments), async {
        wait_for_locks(&rooms.instance.database.pool, 1).await;
        deletion.commit().await.expect("the deletion commits");
    });

    assert_eq!(
        refused.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/assignments/0/examination"
    );
}

/// An assignment given twice in one request is held once.
#[tokio::test]
async fn an_assignment_repeated_in_a_request_is_held_once() {
    let rooms = Rooms::open().await;
    let lab_3 = json!({ "examination": rooms.examination, "room": "Lab 3" });

    let assigned = rooms
        .assign("sari@example.org", &json!([lab_3, lab_3]))
        .await;

    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    assert_eq!(assigned.json::<Value>()["assignments"], json!([lab_3]));
}

/// platform/assignments#Start code of another examination
/// platform/assignments#Release repeated once the assignment is removed
/// platform/assignments#Operations on an examination within the assignments
#[tokio::test]
async fn a_room_s_coordinator_releases_and_reads_the_start_code_of_their_examination_alone() {
    let rooms = Rooms::open().await;
    // The examination is stored without the API, whose publication asks a
    // kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET start_code_minutes = 15")
        .execute(&rooms.instance.database.pool)
        .await
        .expect("the start code stated");
    let coordinator = rooms
        .instance
        .staff_session(rooms.organization, "dewi@example.org", &[Role::Coordinator])
        .await;
    let other = draft(&rooms.instance, &rooms.administrator).await;
    let path = format!("/v1/examinations/{}/start-code", rooms.examination);
    let assigned = rooms
        .assign(
            "dewi@example.org",
            &json!([{ "examination": other, "room": "Lab 2" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());

    let refused = rooms.send(&coordinator, Method::POST, &path).await;
    let read = rooms.send(&rooms.sari, Method::GET, &path).await;

    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    let periods: i64 = sqlx::query_scalar("SELECT count(*) FROM start_codes")
        .fetch_one(&rooms.instance.database.pool)
        .await
        .expect("the start codes");
    assert_eq!(periods, 0);
    assert_eq!(read.json::<Value>()["code"], "start_code_not_released");
    let assigned = rooms
        .assign(
            "dewi@example.org",
            &json!([{ "examination": rooms.examination, "room": "Lab 3" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK);
    let release = async || {
        rooms
            .instance
            .with_session(Method::POST, &path, &coordinator)
            .header("Idempotency-Key", "release-again")
            .send_checked()
            .await
    };
    let released = release().await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let read = rooms.send(&rooms.sari, Method::GET, &path).await;
    assert_eq!(read.json::<Value>(), released.json::<Value>());

    let assigned = rooms.assign("dewi@example.org", &json!([])).await;
    assert_eq!(assigned.status(), StatusCode::OK);
    let repeated = release().await;
    assert_eq!(repeated.status(), StatusCode::FORBIDDEN);
    assert_eq!(repeated.json::<Value>()["code"], "not_assigned");
}

/// platform/assignments#Operations within the assignments
#[tokio::test]
async fn a_repeated_addition_answers_with_no_entry_of_another_room() {
    let rooms = Rooms::open().await;
    let entries = format!("/v1/examinations/{}/entries", rooms.examination);
    let listed: Value = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("{entries}?room=Lab%203&limit=1"),
        )
        .await
        .json();
    let record = &listed["data"][0]["candidate_record"];

    for request in ["first", "repeat"] {
        let answered = rooms
            .instance
            .with_session(Method::POST, &entries, &rooms.sari)
            .header("Idempotency-Key", "enter-again")
            .json(&json!({ "candidate_records": [record] }))
            .send_checked()
            .await;
        assert_eq!(answered.status(), StatusCode::OK, "{}", answered.text());
        assert_eq!(
            answered.json::<Value>()["added"],
            json!([]),
            "the {request}"
        );
    }
}

/// platform/assignments#Operations within the assignments
#[tokio::test]
async fn a_request_repeated_after_the_assignment_is_taken_away_is_refused() {
    let rooms = Rooms::open().await;
    let (entry, _) = rooms.entries[0];
    let withdraw = async || {
        rooms
            .instance
            .with_session(
                Method::POST,
                &format!(
                    "/v1/examinations/{}/entries/{entry}/withdrawal",
                    rooms.examination
                ),
                &rooms.sari,
            )
            .header("Idempotency-Key", "withdraw")
            .send_checked()
            .await
    };
    assert_eq!(withdraw().await.status(), StatusCode::OK);
    let elsewhere = json!([{ "examination": rooms.examination, "room": "Lab 3" }]);
    let assigned = rooms.assign("sari@example.org", &elsewhere).await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());

    let repeated = withdraw().await;

    assert_eq!(
        repeated.status(),
        StatusCode::FORBIDDEN,
        "{}",
        repeated.text()
    );
    assert_eq!(repeated.json::<Value>()["code"], "not_assigned");
}

/// platform/invigilation#Incidents of another room
#[tokio::test]
async fn a_room_s_invigilator_lists_the_incidents_of_her_room_alone() {
    let rooms = Rooms::open().await;
    let examination = rooms.examination;
    let (lab_2, lab_3) = (rooms.entries[0].0, rooms.entries[20].0);
    for entry in [lab_2, lab_3] {
        let recorded = rooms
            .instance
            .post(
                &format!("/v1/examinations/{examination}/entries/{entry}/incidents"),
                &rooms.administrator,
                &json!({ "text": "Telephone rang" }),
            )
            .await;
        assert_eq!(
            recorded.status(),
            StatusCode::CREATED,
            "{}",
            recorded.text()
        );
    }
    let path = format!("/v1/examinations/{examination}/incidents");

    let listed = rooms.send(&rooms.sari, Method::GET, &path).await;
    let of_lab_3 = rooms
        .send(&rooms.sari, Method::GET, &format!("{path}?entry={lab_3}"))
        .await;

    let entries: Vec<Value> = listed.json::<Value>()["data"]
        .as_array()
        .expect("incidents")
        .iter()
        .map(|incident| incident["entry"].clone())
        .collect();
    assert_eq!(entries, [json!(lab_2)]);
    assert_eq!(of_lab_3.status(), StatusCode::FORBIDDEN);
    assert_eq!(of_lab_3.json::<Value>()["code"], "not_assigned");
}

/// platform/invigilation#Power cut in one room
/// platform/invigilation#Fire alarm in every room
/// platform/invigilation#Whole examination from one room
/// platform/invigilation#Incident of an unknown room
/// platform/invigilation#Room renamed after its incident
#[tokio::test]
async fn an_incident_of_a_room_is_recorded_once_for_everybody_there() {
    let rooms = Rooms::open().await;
    let examination = format!("/v1/examinations/{}", rooms.examination);
    let path = format!("{examination}/incidents");
    let record =
        async |session: &str, incident: Value| rooms.instance.post(&path, session, &incident).await;
    let of = |text: &str, room: Option<&str>| match room {
        Some(room) => json!({ "text": text, "room": room }),
        None => json!({ "text": text }),
    };

    let (cut, alarm, water) = ("Power cut", "Fire alarm", "Water on the floor");
    let recorded = record(&rooms.sari, of(cut, Some("Lab 2"))).await;
    for (session, text, room) in [
        (&rooms.administrator, alarm, None),
        (&rooms.administrator, water, Some("Lab 3")),
    ] {
        let recorded = record(session, of(text, room)).await;
        assert_eq!(recorded.status(), StatusCode::CREATED, "{text}");
    }

    assert_eq!(recorded.headers()[LOCATION], path.as_str());
    let recorded = recorded.json_with(StatusCode::CREATED);
    assert_eq!(recorded["room"], "Lab 2");
    assert_eq!(recorded.get("entry"), None);
    for elsewhere in [None, Some("Lab 3")] {
        let refused = record(&rooms.sari, of(cut, elsewhere)).await;
        let refused = refused.json_with(StatusCode::FORBIDDEN);
        assert_eq!(refused["code"], "not_assigned", "{elsewhere:?}");
    }
    let unknown = record(&rooms.administrator, of(cut, Some("Lab 9"))).await;
    let unknown = unknown.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unknown["errors"][0]["field"], "/room", "{unknown}");
    let told = async |session: &str, path: &str, member: &str| -> Vec<Value> {
        let read = rooms.read(session, path).await;
        (read[member].as_array().expect("a list").iter())
            .map(|told| told.get("incident").unwrap_or(told)["text"].clone())
            .collect()
    };
    assert_eq!(told(&rooms.sari, &path, "data").await, [cut, alarm]);
    assert_eq!(
        told(&rooms.administrator, &path, "data").await,
        [cut, alarm, water]
    );
    for (place, texts) in [(0, [cut, alarm]), (20, [alarm, water])] {
        let record = format!("{examination}/entries/{}/record", rooms.entries[place].0);
        let told = told(&rooms.administrator, &record, "happenings").await;
        assert_eq!(told, texts, "{place}");
    }
    let states: Vec<Value> = sqlx::query_scalar(
        "SELECT state::jsonb - 'examination' FROM events
         WHERE type = 'incident.recorded' ORDER BY sequence",
    )
    .fetch_all(&rooms.instance.database.pool)
    .await
    .expect("the events are read");
    assert_eq!(
        states,
        [
            json!({ "room": "Lab 2" }),
            json!({}),
            json!({ "room": "Lab 3" })
        ]
    );

    let renamed = json!([{ "name": "Lab 2A", "renamed_from": "Lab 2" }]);
    rooms.name_rooms(&renamed).await;

    let listed = rooms.read(&rooms.administrator, &path).await;
    let rooms_named = ["Lab 2A", "Lab 3"].map(|room| json!(room));
    assert_eq!(
        [&listed["data"][0]["room"], &listed["data"][2]["room"]],
        [&rooms_named[0], &rooms_named[1]]
    );
    assert_eq!(told(&rooms.sari, &path, "data").await, [cut, alarm]);
}

/// platform/assignments#Every waiting entry admitted from one room
#[tokio::test]
async fn every_waiting_entry_admitted_by_the_invigilator_of_a_room_is_one_of_hers() {
    let rooms = Rooms::open().await;
    rooms.wait(0..40).await;

    let admitted = rooms
        .send(
            &rooms.sari,
            Method::POST,
            &format!("/v1/examinations/{}/admission", rooms.examination),
        )
        .await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    assert_eq!(admitted.json::<Value>()["admitted"], 20);
    let states = rooms.states().await;
    assert!(
        states[..20].iter().all(|state| state == "admitted"),
        "{states:?}"
    );
    assert!(
        states[20..].iter().all(|state| state == "waiting"),
        "{states:?}"
    );
}

/// platform/admission#Every waiting entry of one room
#[tokio::test]
async fn every_waiting_entry_of_a_room_named_is_admitted_and_no_other() {
    let rooms = Rooms::open().await;
    rooms.wait(0..40).await;

    let admitted = rooms
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", rooms.examination),
            &rooms.administrator,
            &json!({ "room": "Lab 2" }),
        )
        .await;
    assert_eq!(
        admitted.json::<Value>()["admitted"],
        20,
        "{}",
        admitted.text()
    );
    let states = rooms.states().await;
    assert!(
        states[..20].iter().all(|state| state == "admitted"),
        "{states:?}"
    );
    assert!(
        states[20..].iter().all(|state| state == "waiting"),
        "{states:?}"
    );
}

/// platform/assignments#Administrator with no assignment
#[tokio::test]
async fn an_administrator_is_bound_by_no_assignment() {
    let rooms = Rooms::open().await;
    rooms
        .instance
        .patch(
            "/v1/organization",
            &rooms.administrator,
            &json!({ "photo_retention_days": 30 }),
        )
        .await;
    rooms.wait(20..21).await;
    let examination = rooms.examination;
    let (lab_3, _) = rooms.entries[20];
    let record = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/examinations/{examination}/entries?limit=100"),
        )
        .await
        .json::<Value>()["data"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|listed| listed["id"] == lab_3.to_string())
        .and_then(|listed| listed["candidate_record"].as_str())
        .expect("the record")
        .to_owned();
    let stored = rooms
        .instance
        .with_session(
            Method::PUT,
            &format!("/v1/candidate-records/{record}/photo"),
            &rooms.administrator,
        )
        .header(CONTENT_TYPE, "image/png")
        .body(include_bytes!("../../../../content/planets/images/mars.png").to_vec())
        .send_checked()
        .await;
    assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());

    let admitted = rooms
        .send(
            &rooms.administrator,
            Method::POST,
            &format!("/v1/examinations/{examination}/entries/{lab_3}/admission"),
        )
        .await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    let photo = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/examinations/{examination}/entries/{lab_3}/photo"),
        )
        .await;
    assert_eq!(photo.status(), StatusCode::OK, "{}", photo.text());
    let codes = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/examinations/{examination}/access-codes?limit=100"),
        )
        .await;
    assert_eq!(
        codes.json::<Value>()["data"].as_array().map(Vec::len),
        Some(40)
    );
    let administrator: StaffMemberId = staff_member_id(&rooms.instance, "rina@example.org")
        .await
        .parse()
        .expect("a staff member");
    let viewed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records
         WHERE action = 'entry.view_photo' AND resource = $1 AND actor_id = $2",
    )
    .bind(lab_3.to_string())
    .bind(administrator.uuid())
    .fetch_one(&rooms.instance.database.pool)
    .await
    .expect("a count");
    assert_eq!(viewed, 1);
}

/// platform/assignments#Results of every room
/// platform/score-reports#Absent candidate of another room
#[tokio::test]
async fn the_results_role_is_bound_by_no_assignment_and_frees_no_invigilator() {
    let rooms = Rooms::open().await;
    let results = rooms
        .instance
        .staff_session(rooms.organization, "tuti@example.org", &[Role::Results])
        .await;
    let both = rooms
        .instance
        .staff_session(
            rooms.organization,
            "wayan@example.org",
            &[Role::Invigilator, Role::Results],
        )
        .await;
    let assigned = rooms
        .assign(
            "wayan@example.org",
            &json!([{ "examination": rooms.examination, "room": "Lab 2" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let path = format!("/v1/examinations/{}/entries?limit=100", rooms.examination);
    let listed = async |session: &str| {
        let answer = rooms.send(session, Method::GET, &path).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.json::<Value>()["data"].as_array().map(Vec::len)
    };

    assert_eq!(listed(&results).await, Some(40));
    assert_eq!(listed(&both).await, Some(20));

    // Of a room the assignments leave out, the document of the reports lists
    // who made an attempt, as the list of results does, and nobody else, also
    // where they are withdrawn.
    let (database, made) = (&rooms.instance.database, &rooms.entries[20..21]);
    database
        .issue_reports(rooms.organization, rooms.examination)
        .await;
    rank_by_scores(&database.pool, made, &[4.0]).await;
    sqlx::query("UPDATE entries SET state = 'withdrawn' WHERE entry_id = $1")
        .bind(rooms.entries[21].0.uuid())
        .execute(&database.pool)
        .await
        .expect("an absent candidate is withdrawn");
    let without_report = async |session: &str| {
        let answer = reports_of(&rooms.instance, session, rooms.examination, None).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        let missing = score_reports::listed(&Read::each(answer.body()));
        let absent = missing
            .iter()
            .filter(|[.., reason]| reason == "Tidak mengerjakan");
        (absent.count(), missing.len())
    };
    assert_eq!(without_report(&results).await, (38, 40));
    assert_eq!(without_report(&both).await, (20, 21));
}

/// platform/assignments#Examination without rooms
#[tokio::test]
async fn an_examination_without_rooms_binds_no_one() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 30).await;
    let invigilator = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    for (_, code) in &entries {
        instance.enter(&code).await;
    }

    let codes = instance
        .get(
            &format!("/v1/examinations/{examination}/access-codes?limit=100"),
            &invigilator,
        )
        .await;
    assert_eq!(
        codes.json::<Value>()["data"].as_array().map(Vec::len),
        Some(30)
    );
    let admitted = instance
        .post(
            &format!("/v1/examinations/{examination}/admission"),
            &invigilator,
            None,
        )
        .await;
    assert_eq!(
        admitted.json::<Value>()["admitted"],
        30,
        "{}",
        admitted.text()
    );
}

#[tokio::test]
async fn an_observation_of_a_room_holds_its_entries_alone() {
    let rooms = Rooms::open().await;
    let examination = rooms.examination;
    let path = format!("/v1/examinations/{examination}/observation?room=Lab%202&limit=100");

    let observed = rooms.send(&rooms.administrator, Method::GET, &path).await;

    let observed: Value = observed.json();
    assert_eq!(observed["data"].as_array().map(Vec::len), Some(20));
}

/// platform/assignments#Entries of one room
#[tokio::test]
async fn the_counts_of_an_observation_are_of_the_reader_s_rooms_alone() {
    let rooms = Rooms::open().await;
    // A closed examination asks no kernel for open attempts.
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&rooms.instance.database.pool)
        .await
        .expect("the examination is closed");

    let counts = format!("/v1/examinations/{}/observation/counts", rooms.examination);
    let counts = rooms.read(&rooms.sari, &counts).await;

    assert_eq!(counts["absent"], 20, "{counts}");
}

/// platform/examinations#Two rooms of a closed examination
#[tokio::test]
async fn who_did_not_take_a_closed_examination_is_counted_in_the_rooms_of_the_reader() {
    let rooms = Rooms::open().await;
    let not_taken = [0, 1, 20].map(|place: usize| rooms.entries[place].0.uuid());
    // Attempts and the close ask a kernel, which this suite runs without.
    for statement in [
        "UPDATE entries SET state = 'completed' WHERE entry_id <> ALL($1)",
        "UPDATE entries SET state = 'refused' WHERE entry_id = ($1::uuid[])[1]",
        "UPDATE examinations SET state = 'closed' WHERE cardinality($1::uuid[]) > 0",
    ] {
        sqlx::query(statement)
            .bind(&not_taken[..])
            .execute(&rooms.instance.database.pool)
            .await
            .expect("the examination held and closed");
    }
    let examination = format!("/v1/examinations/{}", rooms.examination);

    for (session, count) in [(&rooms.administrator, 3), (&rooms.sari, 2)] {
        let read = rooms.instance.read(&examination, session).await;
        assert_eq!(read["entries_not_taken"], count);
        let mut listed = 0;
        for state in ["absent", "refused"] {
            let entries = format!("{examination}/entries?state={state}");
            let entries = rooms.instance.read(&entries, session).await;
            listed += entries["data"].as_array().map_or(0, Vec::len);
        }
        assert_eq!(listed, count);
    }
}

/// platform/entries#Two of the absent in a make-up examination
#[tokio::test]
async fn the_entries_of_who_did_not_take_another_examination_are_listed_in_the_rooms_of_the_reader()
{
    let rooms = Rooms::open().await;
    let pool = &rooms.instance.database.pool;
    let make_up = ExaminationId::generate();
    sqlx::query(
        "INSERT INTO examinations
         SELECT (jsonb_populate_record(made, jsonb_build_object(
                     'examination_id', $1::text, 'delivery_id', $1::text))).*
         FROM examinations AS made",
    )
    .bind(make_up.uuid().to_string())
    .execute(pool)
    .await
    .expect("a make-up examination");
    let entries = [0, 1, 20].map(|place: usize| rooms.entries[place].0.uuid());
    for statement in [
        "INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id)
         SELECT organization_id, gen_random_uuid(), $2, candidate_record_id
         FROM entries WHERE entry_id = ANY($1)",
        "UPDATE entries SET state = 'completed'
         WHERE entry_id = ($1::uuid[])[1] AND examination_id <> $2",
    ] {
        sqlx::query(statement)
            .bind(&entries[..])
            .bind(make_up.uuid())
            .execute(pool)
            .await
            .expect("three entries, one of a candidate who took the first");
    }
    let first = rooms.examination;
    let path = format!("/v1/examinations/{make_up}/entries");

    for (session, every, absent) in [(&rooms.administrator, 3, 2), (&rooms.sari, 3, 1)] {
        for (query, count) in [("", every), (&*format!("?absent_from={first}"), absent)] {
            let listed = rooms.read(session, &format!("{path}{query}")).await;
            let listed = listed["data"].as_array().map(Vec::len);
            assert_eq!(listed, Some(count), "{query}");
        }
    }
    let refused = format!("{path}?absent_from=1");
    let refused = rooms.send(&rooms.sari, Method::GET, &refused).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// platform/examinations#Readers of an examination with two rooms
#[tokio::test]
async fn an_examination_tells_how_many_entries_its_reader_covers() {
    let rooms = Rooms::open().await;
    let invigilator = &[Role::Invigilator];
    let of_no_room =
        (rooms.instance).staff_session(rooms.organization, "tono@example.org", invigilator);
    let of_no_room = of_no_room.await;
    let path = format!("/v1/examinations/{}", rooms.examination);
    for (session, entries, covers_every) in [
        (&rooms.administrator, 40, true),
        (&rooms.sari, 20, false),
        (&of_no_room, 0, false),
    ] {
        let read = rooms.read(session, &path).await;
        assert_eq!(read["entries"], entries);
        assert_eq!(read["covers_every_entry"], covers_every);
    }
}

/// platform/examinations#Entry that waits in another room
#[tokio::test]
async fn what_awaits_an_invigilator_are_the_entries_that_wait_in_her_rooms() {
    let rooms = Rooms::open().await;
    let waiting = async |session: &str, awaiting: bool| -> Vec<Value> {
        let path = format!("/v1/examinations?awaiting={awaiting}");
        let listed = rooms.read(session, &path).await;
        let listed = listed["data"].as_array().expect("the examinations");
        (listed.iter().map(|each| each["entries_waiting"].clone())).collect()
    };
    let nothing: [Value; 0] = [];

    rooms.wait(20..21).await;
    assert_eq!(waiting(&rooms.sari, true).await, nothing);
    assert_eq!(waiting(&rooms.sari, false).await, [0]);

    rooms.wait(0..2).await;
    assert_eq!(waiting(&rooms.sari, true).await, [2]);
    assert_eq!(waiting(&rooms.sari, false).await, nothing);
    assert_eq!(waiting(&rooms.administrator, true).await, [3]);
}

/// platform/entries#Candidate moved to a room
#[tokio::test]
async fn a_move_enters_the_candidate_in_a_room_of_the_mover_s_assignments() {
    let rooms = Rooms::open().await;
    // A make-up examination with a candidate in "Lab 3"; publishing asks a
    // kernel, which this suite runs without.
    let make_up = ExaminationId::from(Uuid::from_u128(8));
    sqlx::raw_sql(
        "INSERT INTO examinations SELECT (jsonb_populate_record(examinations,
             '{ \"examination_id\": \"00000000-0000-0000-0000-000000000008\", \"delivery_id\": \"dlv_8\" }')).*
             FROM examinations;
         INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id, room)
             SELECT organization_id, gen_random_uuid(), '00000000-0000-0000-0000-000000000008',
                    candidate_record_id, room
             FROM entries WHERE room = 'Lab 3' LIMIT 1;",
    )
    .execute(&rooms.instance.database.pool)
    .await
    .expect("the make-up examination");
    let assigned = rooms
        .assign(
            "sari@example.org",
            &json!([
                { "examination": rooms.examination, "room": "Lab 2" },
                { "examination": make_up, "room": "Lab 2" },
            ]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let entry = rooms.entries[0].0;

    let refused = rooms.move_entry(entry, &make_up, "Lab 3").await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    let entered = rooms.move_entry(entry, &make_up, "Lab 2").await;

    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());
    let entered: Value = entered.json();
    assert_eq!(entered["withdrawn"]["state"], "withdrawn");
    assert_eq!(entered["added"]["room"], "Lab 2");
    assert!(entered["added"]["access_code"].is_string(), "{entered}");
}

/// platform/entries#Entry in the room of somebody else
#[tokio::test]
async fn an_invigilator_takes_nothing_along_from_an_entry_of_another_room() {
    let rooms = Rooms::open().await;
    let pool = &rooms.instance.database.pool;
    // Two more examinations of the same test: in the first the candidate of
    // the 21st entry, who sat in "Lab 3", is the only one in Sari's room.
    let [seen, make_up] = [8, 9].map(|place| ExaminationId::from(Uuid::from_u128(place)));
    for examination in [seen, make_up] {
        sqlx::query(
            "INSERT INTO examinations
             SELECT (jsonb_populate_record(made, jsonb_build_object(
                         'examination_id', $1::text, 'delivery_id', $1::text))).*
             FROM examinations AS made LIMIT 1",
        )
        .bind(examination.uuid().to_string())
        .execute(pool)
        .await
        .expect("another examination");
    }
    sqlx::query(
        "INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id, room)
         SELECT organization_id, gen_random_uuid(), $1, candidate_record_id,
                CASE entry_id WHEN $2 THEN 'Lab 2' ELSE 'Lab 3' END
         FROM entries",
    )
    .bind(seen.uuid())
    .bind(rooms.entries[20].0.uuid())
    .execute(pool)
    .await
    .expect("the entries, one in the room of the invigilator");
    let assigned = [rooms.examination, seen, make_up]
        .map(|examination| json!({ "examination": examination, "room": "Lab 2" }));
    let assigned = rooms.assign("sari@example.org", &json!(assigned)).await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let listed = format!("/v1/examinations/{seen}/entries");
    let record = rooms.read(&rooms.sari, &listed).await["data"][0]["candidate_record"].clone();
    let enter = async |from: ExaminationId| {
        rooms
            .instance
            .post(
                &format!("/v1/examinations/{make_up}/entries"),
                &rooms.sari,
                &json!({ "candidate_records": [record], "room": "Lab 2", "take_along_from": from }),
            )
            .await
    };

    let refused = enter(rooms.examination).await;
    let entered = enter(seen).await;

    assert_eq!(
        refused.status(),
        StatusCode::FORBIDDEN,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());
}

/// platform/assignments#Entries of one room
#[tokio::test]
async fn an_examination_tells_an_invigilator_of_their_rooms_and_the_hours_of_those_alone() {
    let rooms = Rooms::open().await;
    let path = format!("/v1/examinations/{}", rooms.examination);
    let window = rooms.read(&rooms.administrator, &path).await;
    let [lab_2, lab_3] = ["Lab 2", "Lab 3"].map(|room| {
        json!({ "name": room, "opens_at": window["opens_at"], "closes_at": window["closes_at"] })
    });
    rooms.name_rooms(&json!([&lab_3, &lab_2])).await;
    let in_no_room = rooms.entries[39].0;
    let given = rooms
        .give_room(&rooms.administrator, in_no_room, &Value::Null)
        .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    let read = rooms.read(&rooms.sari, &path).await;

    let mut seen = lab_2;
    seen["entries"] = json!(20);
    seen["without_attempt"] = json!(20);
    assert_eq!(read["rooms"], json!([seen]));
    let none = json!({ "entries": 0, "without_attempt": 0 });
    assert_eq!(read["without_room"], none);
}

/// platform/assignments#Entries of one room
/// platform/assignments#Candidate records of another room
#[tokio::test]
async fn the_lists_of_a_room_s_invigilator_hold_its_entries_alone() {
    let rooms = Rooms::open().await;
    let examination = rooms.examination;
    let without_entry = rooms
        .instance
        .post(
            "/v1/candidate-records",
            &rooms.administrator,
            &json!({ "name": "Eko Prasetyo", "reference": "2027-0100" }),
        )
        .await
        .json::<Value>()["id"]
        .clone();

    let listed = rooms
        .send(
            &rooms.sari,
            Method::GET,
            &format!("/v1/examinations/{examination}/entries?limit=100"),
        )
        .await
        .json::<Value>();
    let ids: Vec<String> = listed["data"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["id"].as_str().expect("an entry").to_owned())
        .collect();
    let lab_2: Vec<String> = rooms.entries[..20]
        .iter()
        .map(|(entry, _)| entry.to_string())
        .collect();
    assert_eq!(ids.len(), 20);
    assert!(ids.iter().all(|id| lab_2.contains(id)));
    for list in ["access-codes", "observation"] {
        let path = format!("/v1/examinations/{examination}/{list}?limit=100");
        let read: Value = rooms.send(&rooms.sari, Method::GET, &path).await.json();
        assert_eq!(read["data"].as_array().map(Vec::len), Some(20), "{list}");
    }

    let of_lab_2: Vec<Value> = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!("/v1/examinations/{examination}/entries?room=Lab%202&limit=100"),
        )
        .await
        .json::<Value>()["data"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["candidate_record"].clone())
        .collect();
    let records: Vec<Value> = rooms
        .send(&rooms.sari, Method::GET, "/v1/candidate-records?limit=100")
        .await
        .json::<Value>()["data"]
        .as_array()
        .expect("records")
        .iter()
        .map(|record| record["id"].clone())
        .collect();
    assert_eq!(records.len(), 21, "{records:?}");
    assert!(records.contains(&without_entry));
    assert!(
        records
            .iter()
            .filter(|record| **record != without_entry)
            .all(|record| of_lab_2.contains(record))
    );
    let count = async |filter: &str| {
        let path = format!("/v1/candidate-records?{filter}&limit=100");
        let listed = rooms.read(&rooms.sari, &path).await;
        listed["data"].as_array().map(Vec::len)
    };
    assert_eq!(count("lacks_photo=true").await, Some(20));
    for (room, found) in [("Lab%202", 1), ("Lab%203", 0)] {
        let path = format!("/v1/examinations/{examination}/entries?room={room}&limit=1");
        let of_room = rooms.read(&rooms.administrator, &path).await;
        let reference = of_room["data"][0]["reference"]
            .as_str()
            .expect("a reference");
        assert_eq!(
            count(&format!("reference={reference}")).await,
            Some(found),
            "{room}"
        );
    }

    // Once no entry has a room, the examination binds no one.
    for (entry, _) in &rooms.entries {
        rooms
            .give_room(&rooms.administrator, *entry, &Value::Null)
            .await;
    }
    let every = rooms
        .send(&rooms.sari, Method::GET, "/v1/candidate-records?limit=100")
        .await
        .json::<Value>();
    assert_eq!(every["data"].as_array().map(Vec::len), Some(41));
}

/// platform/entries#Room of 101 characters
/// platform/assignments#Entry taken into another room
/// platform/assignments#Candidate sent to another room
#[tokio::test]
async fn a_room_is_given_within_the_assignments_and_its_bounds() {
    let rooms = Rooms::open().await;
    let (lab_2, _) = rooms.entries[0];
    let (lab_3, _) = rooms.entries[20];

    let long = rooms
        .give_room(&rooms.administrator, lab_2, &json!("L".repeat(101)))
        .await;
    assert_eq!(long.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(long.json::<Value>()["errors"][0]["field"], "/room");
    let taken = rooms.give_room(&rooms.sari, lab_3, &json!("Lab 2")).await;
    assert_eq!(taken.status(), StatusCode::FORBIDDEN);
    assert_eq!(taken.json::<Value>()["code"], "not_assigned");
    let entry = format!("/v1/examinations/{}/entries/{lab_3}", rooms.examination);
    let entry = rooms.read(&rooms.administrator, &entry).await;
    let record = entry["candidate_record"].as_str().expect("a record");
    let record = format!("/v1/candidate-records/{record}");
    let record = rooms.read(&rooms.administrator, &record).await;
    let listed = json!({ "reference": record["reference"], "room": "Lab 2" });
    let by_list = rooms
        .instance
        .post(
            &format!("/v1/examinations/{}/entries/import", rooms.examination),
            &rooms.sari,
            &json!({ "candidates": [listed] }),
        )
        .await;
    assert_eq!(by_list.status(), StatusCode::FORBIDDEN);
    assert_eq!(by_list.json::<Value>()["code"], "not_assigned");
    let sent = rooms.give_room(&rooms.sari, lab_2, &json!("Lab 3")).await;
    assert_eq!(sent.status(), StatusCode::OK, "{}", sent.text());
    assert_eq!(sent.json::<Value>()["room"], "Lab 3");
    let unmoved = rooms
        .send(
            &rooms.administrator,
            Method::GET,
            &format!(
                "/v1/examinations/{}/entries?room=Lab%203&limit=100",
                rooms.examination
            ),
        )
        .await;
    assert_eq!(
        unmoved.json::<Value>()["data"].as_array().map(Vec::len),
        Some(21)
    );

    let record = rooms
        .instance
        .post(
            "/v1/candidate-records",
            &rooms.administrator,
            &json!({ "name": "Eko Prasetyo", "reference": "2027-0100" }),
        )
        .await
        .json::<Value>()["id"]
        .clone();
    let into_another = rooms
        .instance
        .post(
            &format!("/v1/examinations/{}/entries", rooms.examination),
            &rooms.sari,
            &json!({ "candidate_records": [record], "room": "Lab 3" }),
        )
        .await;
    assert_eq!(into_another.status(), StatusCode::FORBIDDEN);
    assert_eq!(into_another.json::<Value>()["code"], "not_assigned");
    let into_hers = rooms
        .instance
        .post(
            &format!("/v1/examinations/{}/entries", rooms.examination),
            &rooms.sari,
            &json!({ "candidate_records": [record], "room": "Lab 2" }),
        )
        .await;
    assert_eq!(into_hers.status(), StatusCode::OK, "{}", into_hers.text());
    assert_eq!(into_hers.json::<Value>()["added"][0]["room"], "Lab 2");
}

/// platform/assignments#First room of an examination
/// platform/assignments#First room given by who is assigned to the examination
#[tokio::test]
async fn the_first_room_of_an_examination_is_given_by_who_is_assigned_to_it() {
    let rooms = Rooms::open().await;
    let created = draft(&rooms.instance, &rooms.administrator).await;
    let examination = format!("/v1/examinations/{created}");
    let entries = format!("{examination}/entries");
    let record = rooms.record_in("Lab 2").await;
    let post = async |path: &str, body: Value| rooms.instance.post(path, &rooms.sari, &body).await;
    let patch =
        async |path: &str, change: Value| rooms.instance.patch(path, &rooms.sari, &change).await;

    let in_a_room = json!({ "candidate_records": [record], "room": "Lab 9" });
    let entering = post(&entries, in_a_room).await;
    let entered: Value = post(&entries, json!({ "candidate_records": [record] }))
        .await
        .json_with(StatusCode::OK);
    let entry = entered["added"][0]["id"].as_str().expect("an identifier");
    let entry = format!("{entries}/{entry}");
    let listed = json!({ "reference": "2027-0100", "name": "Eko Prasetyo", "room": "Lab 9" });
    for refused in [
        entering,
        post(
            &format!("{entries}/import"),
            json!({ "candidates": [listed] }),
        )
        .await,
        rooms
            .move_entry(rooms.entries[1].0, &created, "Lab 9")
            .await,
        patch(&entry, json!({ "room": "Lab 9" })).await,
        (rooms.instance)
            .change_rooms(
                &examination,
                &rooms.sari,
                &json!({ "from": null, "to": [{ "room": "Lab 9", "entries": 5 }] }),
            )
            .await,
    ] {
        assert_eq!(
            refused.status(),
            StatusCode::FORBIDDEN,
            "{}",
            refused.text()
        );
        assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    }
    let changed = patch(&examination, json!({ "title": "Algebra 1" })).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let assigned = rooms
        .assign(
            "sari@example.org",
            &json!([{ "examination": created, "room": null }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let given = patch(&entry, json!({ "room": "Lab 9" })).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let changed = patch(&examination, json!({ "title": "Algebra 2" })).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// platform/assignments#Assignment of who creates an examination
/// platform/assignments#Examination with rooms built by who created it
#[tokio::test]
async fn whoever_creates_an_examination_gives_it_its_first_room() {
    let rooms = Rooms::open().await;
    let (instance, sari) = (&rooms.instance, &rooms.sari);
    let recorded = audit_trail(instance).await.len();

    let own = draft(instance, sari).await;
    let by_her = |action: &str, resource: &str| -> (String, String, String) {
        ["staff_member", action, resource].map(str::to_owned).into()
    };
    let herself = staff_member_id(instance, "sari@example.org").await;
    assert_eq!(
        audit_trail(instance).await.split_off(recorded),
        [
            by_her("examination.create", &own),
            by_her("staff.update", &herself)
        ]
    );
    let of_lab_2 = json!({ "examination": rooms.examination, "room": "Lab 2" });
    let of_her_own = json!({ "examination": own, "room": null });
    assert_eq!(
        rooms.assignments_of(sari).await,
        [of_lab_2.to_string(), of_her_own.to_string()].into()
    );

    let examination = format!("/v1/examinations/{own}");
    let entries = format!("{examination}/entries");
    let record = rooms.record_in("Lab 2").await;
    let listed = json!([
        { "reference": "2027-0100", "name": "Eko Prasetyo", "room": "Lab 9" },
        { "reference": "2027-0101", "name": "Mega Lestari" },
    ]);
    let in_a_room = json!({ "candidate_records": [record], "room": "Lab 9" });
    let import = format!("{entries}/import");
    for answered in [
        instance.post(&entries, sari, &in_a_room).await,
        instance
            .post(&import, sari, &json!({ "candidates": listed }))
            .await,
        rooms.move_entry(rooms.entries[1].0, &own, "Lab 9").await,
    ] {
        assert_eq!(answered.status(), StatusCode::OK, "{}", answered.text());
    }
    let page = rooms.read(sari, &format!("{entries}?limit=100")).await;
    let held = page["data"].as_array().expect("entries");
    let mut seated: Vec<&Value> = held.iter().map(|entry| &entry["room"]).collect();
    seated.sort_by_key(|room| room.is_null());
    assert_eq!(
        seated,
        [
            &json!("Lab 9"),
            &json!("Lab 9"),
            &json!("Lab 9"),
            &Value::Null
        ]
    );
    let mega = held.iter().find(|entry| entry["room"].is_null());
    let mega = mega.and_then(|entry| entry["id"].as_str());
    let mega = format!("{entries}/{}", mega.expect("an entry without a room"));
    for (path, change) in [
        (&mega, json!({ "room": "Lab 9" })),
        (&examination, json!({ "title": "Algebra 1" })),
    ] {
        let changed = instance.patch(path, sari, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }
}

/// platform/assignments#Assignment of a creator taken back
#[tokio::test]
async fn a_creator_s_assignment_that_is_taken_back_is_not_given_again_by_a_repeat() {
    let rooms = Rooms::open().await;
    let (instance, sari) = (&rooms.instance, &rooms.sari);
    let create = async || -> String {
        let created = instance
            .with_session(Method::POST, "/v1/examinations", sari)
            .header("Idempotency-Key", "algebra")
            .json(&algebra(&json!({})))
            .send_checked()
            .await
            .json_with(StatusCode::CREATED);
        created["id"].as_str().expect("an identifier").to_owned()
    };
    let own = create().await;
    let record = rooms.record_in("Lab 2").await;
    let entered = instance
        .post(
            &format!("/v1/examinations/{own}/entries"),
            sari,
            &json!({ "candidate_records": [record], "room": "Lab 9" }),
        )
        .await;
    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());

    let of_lab_2 = json!({ "examination": rooms.examination, "room": "Lab 2" });
    let taken_back = rooms.assign("sari@example.org", &json!([of_lab_2])).await;
    assert_eq!(taken_back.status(), StatusCode::OK, "{}", taken_back.text());
    assert_eq!(create().await, own);
    assert_eq!(
        rooms.assignments_of(sari).await,
        [of_lab_2.to_string()].into()
    );
    let refused = instance
        .patch(
            &format!("/v1/examinations/{own}"),
            sari,
            &json!({ "title": "Algebra 1" }),
        )
        .await;
    assert_eq!(
        refused.status(),
        StatusCode::FORBIDDEN,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json::<Value>()["code"], "not_assigned");
}

/// platform/assignments#Examination created by who is bound by no assignment
#[tokio::test]
async fn an_examination_of_an_administrator_or_a_platform_credential_assigns_nobody() {
    let (instance, session) = signed_in(&[Role::Administrator, Role::Invigilator]).await;
    let issued = instance
        .platform_credential(&session, &["examinations:write"])
        .await;

    draft(&instance, &session).await;
    instance
        .request(Method::POST, "/v1/examinations")
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .json(&algebra(&json!({})))
        .send_checked()
        .await
        .json_with(StatusCode::CREATED);

    let staff = instance.read("/v1/staff-members", &session).await;
    let assigned: Vec<&Value> = staff["data"]
        .as_array()
        .expect("staff members")
        .iter()
        .map(|member| &member["assignments"])
        .collect();
    assert_eq!(assigned, [&json!([])]);
}

/// An instance of one organisation, and a staff session of its coordinator,
/// who holds 999 assignments.
async fn coordinator_of_999() -> (Instance, String) {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let ani = instance
        .staff_session(organization, "ani@example.org", &[Role::Coordinator])
        .await;
    let held: Vec<Value> = (1..=999)
        .map(|room| json!({ "examination": examination, "room": format!("Room {room}") }))
        .collect();
    let member = staff_member_id(&instance, "ani@example.org").await;
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            &administrator,
            &json!({ "assignments": held }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    (instance, ani)
}

/// platform/assignments#Examination created by who holds the most assignments
#[tokio::test]
async fn a_creator_is_assigned_to_no_more_than_1000() {
    let (instance, ani) = coordinator_of_999().await;

    let first = draft(&instance, &ani).await;
    draft(&instance, &ani).await;

    let me = instance.read("/v1/me", &ani).await;
    let assignments = me["assignments"].as_array().expect("assignments");
    assert_eq!(assignments.len(), 1000);
    let whole: Vec<&Value> = assignments
        .iter()
        .filter(|assignment| assignment["room"].is_null())
        .map(|assignment| &assignment["examination"])
        .collect();
    assert_eq!(whole, [&json!(first)]);
}

/// platform/assignments#Examination created by who holds the most assignments
///
/// Neither creation is done before the other has begun: they are of two tests,
/// since creations of one wait for each other.
#[tokio::test]
async fn two_creations_at_once_assign_their_creator_to_no_more_than_1000() {
    let (instance, ani) = coordinator_of_999().await;
    let create = async |test: &str| {
        let stated = algebra(&json!({ "test": test }));
        let created = instance.post("/v1/examinations", &ani, &stated).await;
        assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    };
    let pool = &instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE audit_records IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the audit trail held");

    tokio::join!(
        create("tst_01m92pkxq2ebc9va3d6mefk9v4"),
        create("tst_01m92pkxq2ebc9va3d6mefk9v5"),
        async {
            wait_for_locks(pool, 2).await;
            held.commit().await.expect("the audit trail is let go");
        }
    );

    let me = instance.read("/v1/me", &ani).await;
    let assignments = me["assignments"].as_array().expect("assignments");
    assert_eq!(assignments.len(), 1000);
}

/// Each request of a room's invigilator on an entry waits for the change of
/// its room that is under way, and is refused once the entry sits in
/// another.
#[tokio::test]
async fn an_entry_moved_to_another_room_meanwhile_is_not_acted_on() {
    let rooms = Rooms::open().await;
    rooms.wait(0..1).await;
    let (entry, _) = rooms.entries[0];
    let pool = &rooms.instance.database.pool;
    for act in ["admission", "refusal", "access-code"] {
        let mut moving = pool.begin().await.expect("a transaction");
        sqlx::query("UPDATE entries SET room = 'Lab 3' WHERE entry_id = $1")
            .bind(entry.uuid())
            .execute(&mut *moving)
            .await
            .expect("the entry moved");
        let path = format!(
            "/v1/examinations/{}/entries/{entry}/{act}",
            rooms.examination
        );

        let (refused, ()) = tokio::join!(rooms.send(&rooms.sari, Method::POST, &path), async {
            wait_for_locks(pool, 1).await;
            moving.commit().await.expect("the move commits");
        });

        assert_eq!(
            refused.status(),
            StatusCode::FORBIDDEN,
            "{act}: {}",
            refused.text()
        );
        assert_eq!(refused.json::<Value>()["code"], "not_assigned");
        let back = rooms
            .give_room(&rooms.administrator, entry, &json!("Lab 2"))
            .await;
        assert_eq!(back.status(), StatusCode::OK, "{}", back.text());
    }
    assert_eq!(rooms.states().await[0], "waiting");
}

/// platform/api-conventions#Room typed with a combining accent
#[tokio::test]
async fn a_room_spelled_with_a_combining_accent_is_the_same_room() {
    let rooms = Rooms::open().await;
    let assigned = rooms
        .assign(
            "sari@example.org",
            &json!([{ "examination": rooms.examination, "room": "Sal\u{f3}n 1" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let (entry, _) = rooms.entries[0];
    let given = rooms
        .give_room(&rooms.administrator, entry, &json!("Salo\u{301}n 1"))
        .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    // The last with a soft hyphen and a no-break space.
    for query in [
        "",
        "?room=Sal%C3%B3n%201",
        "?room=Salo%CC%81n%201",
        "?room=Sal%C2%AD%C3%B3n%C2%A01",
    ] {
        for list in ["entries", "observation"] {
            let path = format!("/v1/examinations/{}/{list}{query}", rooms.examination);
            let listed = rooms.send(&rooms.sari, Method::GET, &path).await;
            assert_eq!(
                listed.json::<Value>()["data"].as_array().map(Vec::len),
                Some(1),
                "{path}"
            );
        }
    }
}

/// platform/entries#Candidate added on the day
#[tokio::test]
async fn a_room_s_invigilator_is_answered_the_code_of_an_entry_added_to_her_room_alone() {
    let rooms = Rooms::open().await;
    let add = async |reference: &str, room: Option<&str>| -> Value {
        let record = rooms
            .instance
            .post(
                "/v1/candidate-records",
                &rooms.administrator,
                &json!({ "name": "Eko Prasetyo", "reference": reference }),
            )
            .await
            .json::<Value>()["id"]
            .clone();
        let added = rooms
            .instance
            .post(
                &format!("/v1/examinations/{}/entries", rooms.examination),
                &rooms.sari,
                &match room {
                    Some(room) => json!({ "candidate_records": [record], "room": room }),
                    None => json!({ "candidate_records": [record] }),
                },
            )
            .await;
        assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
        added.json::<Value>()["added"][0].clone()
    };

    let in_hers = add("2027-0100", Some("Lab 2")).await;
    let in_none = add("2027-0101", None).await;

    assert!(in_hers["access_code"].is_string(), "{in_hers}");
    assert_eq!(in_none.get("access_code"), None, "{in_none}");
    assert!(in_none["entry_number"].is_i64(), "{in_none}");
}

/// platform/assignments#Examination closed from one room
/// platform/assignments#Examination of every room deleted
///
/// The kernel of this suite answers nothing, so that a refusal made after it
/// was asked would answer with 503.
#[tokio::test]
async fn a_room_s_invigilator_neither_changes_publishes_closes_nor_deletes_the_examination() {
    let rooms = Rooms::open().await;
    let path = format!("/v1/examinations/{}", rooms.examination);
    let refuse = async |method: Method, path: &str| {
        let answered = rooms.send(&rooms.sari, method.clone(), path).await;
        assert_eq!(
            answered.status(),
            StatusCode::FORBIDDEN,
            "{method} {path}: {}",
            answered.text()
        );
        assert_eq!(answered.json::<Value>()["code"], "not_assigned");
    };

    for change in [
        json!({ "title": "Hers" }),
        json!({ "ends_at": "2030-01-01T00:00:00Z" }),
    ] {
        let changed = rooms.instance.patch(&path, &rooms.sari, &change).await;
        assert_eq!(changed.status(), StatusCode::FORBIDDEN, "{change}");
        assert_eq!(changed.json::<Value>()["code"], "not_assigned");
    }
    refuse(Method::POST, &format!("{path}/close")).await;
    let kept: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM examinations WHERE state = 'published')
              + (SELECT count(*) FROM kernel_requests)",
    )
    .fetch_one(&rooms.instance.database.pool)
    .await
    .expect("the examination");
    assert_eq!(kept, 1, "published, and nothing asked of the kernel");
    // A draft with rooms, stored without the API, whose publication asks a
    // kernel.
    sqlx::query("UPDATE examinations SET state = 'draft', delivery_id = NULL")
        .execute(&rooms.instance.database.pool)
        .await
        .expect("a draft");
    refuse(Method::POST, &format!("{path}/publication")).await;
    refuse(Method::DELETE, &path).await;

    let assigned = rooms
        .assign(
            "sari@example.org",
            &json!([{ "examination": rooms.examination, "room": null }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let changed = rooms
        .instance
        .patch(&path, &rooms.sari, &json!({ "title": "Hers" }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let deleted = rooms.send(&rooms.sari, Method::DELETE, &path).await;
    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
}

/// platform/assignments#Last room removed
/// platform/assignments#Room removed while another entry states one
#[tokio::test]
async fn an_invigilator_of_a_room_does_not_remove_the_last_room() {
    let rooms = Rooms::open().await;
    let entries = format!("/v1/examinations/{}/entries", rooms.examination);
    let (last, _) = rooms.entries[0];
    sqlx::query("UPDATE examinations SET state = 'draft', delivery_id = NULL")
        .execute(&rooms.instance.database.pool)
        .await
        .expect("a draft");
    let listed = async || {
        let listed: Value = rooms
            .send(&rooms.sari, Method::GET, &format!("{entries}?limit=100"))
            .await
            .json();
        listed["data"].as_array().expect("entries").len()
    };
    for (entry, _) in &rooms.entries[2..] {
        let removed = rooms
            .give_room(&rooms.administrator, *entry, &Value::Null)
            .await;
        assert_eq!(removed.status(), StatusCode::OK, "{}", removed.text());
    }

    assert_eq!(listed().await, 2);
    let (other, _) = rooms.entries[1];
    let removed = rooms.give_room(&rooms.sari, other, &Value::Null).await;
    assert_eq!(removed.status(), StatusCode::OK, "{}", removed.text());
    assert_eq!(listed().await, 1);
    let removed = rooms.give_room(&rooms.sari, last, &Value::Null).await;
    let deleted = rooms
        .send(&rooms.sari, Method::DELETE, &format!("{entries}/{last}"))
        .await;
    for refused in [removed, deleted] {
        assert_eq!(
            refused.status(),
            StatusCode::FORBIDDEN,
            "{}",
            refused.text()
        );
        assert_eq!(refused.json::<Value>()["code"], "not_assigned");
    }
    assert_eq!(listed().await, 1);
}

/// Two removals at once, of the two entries that state a room, leave one of
/// them.
#[tokio::test]
async fn two_removals_at_once_do_not_remove_every_room() {
    let rooms = Rooms::open().await;
    for (entry, _) in &rooms.entries[2..] {
        rooms
            .give_room(&rooms.administrator, *entry, &Value::Null)
            .await;
    }
    let [(first, _), (second, _), ..] = &rooms.entries[..] else {
        unreachable!("40 entries")
    };
    // Both wait for the examination, whichever is first.
    let mut held = rooms
        .instance
        .database
        .pool
        .begin()
        .await
        .expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the examination held");
    let (one, other, ()) = tokio::join!(
        rooms.give_room(&rooms.sari, *first, &Value::Null),
        rooms.give_room(&rooms.sari, *second, &Value::Null),
        async {
            wait_for_locks(&rooms.instance.database.pool, 2).await;
            held.commit().await.expect("the examination is let go");
        }
    );

    let mut statuses = [one.status(), other.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::FORBIDDEN]);
}

/// platform/assignments#First rooms given at once
#[tokio::test]
async fn a_candidate_given_the_first_rooms_of_two_examinations_at_once_is_read_in_them_alone() {
    let rooms = Rooms::open().await;
    let administrator = &rooms.administrator;
    let post = async |path: &str, body: Value| -> Value {
        let answer = rooms.instance.post(path, administrator, &body).await;
        assert!(answer.status().is_success(), "{}", answer.text());
        answer.json()
    };
    let citra = json!({ "name": "Citra Dewi", "reference": "2027-0142" });
    let citra = post("/v1/candidate-records", citra).await["id"].clone();
    let mut entries = Vec::new();
    for _ in 0..2 {
        let examination = draft(&rooms.instance, administrator).await;
        let path = format!("/v1/examinations/{examination}/entries");
        let added = post(&path, json!({ "candidate_records": [citra] })).await;
        let entry = added["added"][0]["id"].as_str().expect("an entry");
        entries.push(format!("{path}/{entry}"));
    }
    let listed = async || {
        let path = "/v1/candidate-records?starts_with=citra";
        rooms.read(&rooms.sari, path).await["data"][0]["id"].clone()
    };
    assert_eq!(listed().await, citra);

    // Each has given its entry the room before either is done.
    let pool = &rooms.instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE audit_records IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the audit trail held");
    let room = json!({ "room": "Lab 3" });
    let (one, other, ()) = tokio::join!(
        rooms.instance.patch(&entries[0], administrator, &room),
        rooms.instance.patch(&entries[1], administrator, &room),
        async {
            wait_for_locks(pool, 2).await;
            held.commit().await.expect("the audit trail is let go");
        }
    );
    assert_eq!([one.status(), other.status()], [StatusCode::OK; 2]);
    assert_eq!(listed().await, Value::Null);
}

/// Waits until a connection to the database of `pool` waits for one that
/// waits itself.
async fn wait_for_a_chain_of_locks(pool: &PgPool) {
    let chained = "SELECT EXISTS (SELECT FROM pg_stat_activity AS last,
                                         unnest(pg_blocking_pids(last.pid)) AS middle
                                  WHERE last.datname = current_database()
                                    AND cardinality(pg_blocking_pids(middle)) > 0)";
    let waiting = async {
        while !sqlx::query_scalar::<_, bool>(chained)
            .fetch_one(pool)
            .await
            .expect("the locks are read")
        {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), waiting)
        .await
        .expect("one waits for another that waits");
}

/// An erasure holds the examinations its candidate was in when it began. In
/// one that the candidate was entered in since, it takes the only room away
/// while another is given, and waits for that one before it looks for rooms.
#[tokio::test]
async fn a_room_given_while_an_erasure_takes_the_only_other_binds_the_candidates() {
    let rooms = Rooms::open().await;
    let administrator = &rooms.administrator;
    let post = async |path: &str, body: Value| -> Value {
        let answer = rooms.instance.post(path, administrator, &body).await;
        assert!(answer.status().is_success(), "{}", answer.text());
        answer.json()
    };
    let citra = json!({ "name": "Citra Dewi", "reference": "2027-0142" });
    let citra = post("/v1/candidate-records", citra).await["id"].clone();
    let erased = json!({ "name": "Dewa Putra", "reference": "2027-0143" });
    let erased = post("/v1/candidate-records", erased).await["id"].clone();
    let examination = draft(&rooms.instance, administrator).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let added = post(&entries, json!({ "candidate_records": [citra] })).await;
    let entry = added["added"][0]["id"].as_str().expect("an entry");
    let listed = async || {
        let path = "/v1/candidate-records?starts_with=citra";
        rooms.read(&rooms.sari, path).await["data"][0]["id"].clone()
    };
    assert_eq!(listed().await, citra);

    let pool = &rooms.instance.database.pool;
    let mut record = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM candidate_records WHERE reference = '2027-0143' FOR KEY SHARE")
        .execute(&mut *record)
        .await
        .expect("the record held");
    let path = format!("/v1/candidate-records/{}", erased.as_str().expect("an id"));
    let (erasure, given) = tokio::join!(rooms.send(administrator, Method::DELETE, &path), async {
        wait_for_locks(pool, 1).await;
        let only = json!({ "candidate_records": [erased], "room": "Lab 2" });
        post(&entries, only).await;
        let mut audit = pool.begin().await.expect("a transaction");
        sqlx::query("LOCK TABLE audit_records IN EXCLUSIVE MODE")
            .execute(&mut *audit)
            .await
            .expect("the audit trail held");
        let entry = format!("{entries}/{entry}");
        let room = json!({ "room": "Lab 3" });
        let (given, ()) = tokio::join!(rooms.instance.patch(&entry, administrator, &room), async {
            wait_for_locks(pool, 2).await;
            record.commit().await.expect("the record is let go");
            wait_for_a_chain_of_locks(pool).await;
            audit.commit().await.expect("the audit trail is let go");
        });
        given
    });
    assert_eq!(erasure.status(), StatusCode::ACCEPTED, "{}", erasure.text());
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    assert_eq!(listed().await, Value::Null);
}

/// platform/entries#Session cancelled
#[tokio::test]
async fn everyone_of_a_room_is_given_another_but_who_has_begun_there() {
    let rooms = Rooms::open().await;
    let instance = &rooms.instance;
    let pool = &instance.database.pool;
    let (_, code) = &rooms.entries[0];
    // Two have begun, one of whom is withdrawn since, as is one who has not,
    // and another is just starting.
    for (places, statement) in [
        (
            1..=2,
            "WITH made AS (
                 INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
                 SELECT organization_id, 'att_' || entry_id, entry_id, now() FROM entries
                 WHERE entry_id = ANY($1)
                 RETURNING entry_id, attempt_id)
             UPDATE entries AS entry SET attempt_id = made.attempt_id FROM made
             WHERE entry.entry_id = made.entry_id",
        ),
        (
            2..=3,
            "UPDATE entries SET state = 'withdrawn' WHERE entry_id = ANY($1)",
        ),
        (
            4..=4,
            "UPDATE entries SET starting_until = now() + interval '5 minutes'
             WHERE entry_id = ANY($1)",
        ),
    ] {
        let entries: Vec<_> = (rooms.entries[places].iter())
            .map(|(entry, _)| entry.uuid())
            .collect();
        sqlx::query(statement)
            .bind(entries)
            .execute(pool)
            .await
            .expect("the entries as they stand");
    }
    let examination = format!("/v1/examinations/{}", rooms.examination);
    let recorded = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'entry.set_room'")
            .fetch_one(pool)
            .await
            .expect("the audit records")
    };
    let before = recorded().await;

    // The first answer is lost, and the request is sent again.
    let mut answers = Vec::new();
    for _ in 0..2 {
        let answer = instance
            .with_session(
                Method::POST,
                &format!("{examination}/room-change"),
                &rooms.administrator,
            )
            .header("Idempotency-Key", "session-cancelled")
            .header(IF_MATCH, "*")
            .json(&json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": 16 }] }))
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answers.push(answer.json::<Value>());
    }

    assert_eq!(
        answers,
        [
            json!({ "changed": 16, "left": 2 }),
            json!({ "changed": 0, "left": 2 })
        ]
    );
    assert_eq!(recorded().await - before, 16);
    let read = rooms
        .send(&rooms.administrator, Method::GET, &examination)
        .await;
    assert_eq!(
        read.json::<Value>()["rooms"],
        json!([
            { "name": "Lab 2", "entries": 2, "without_attempt": 0 },
            { "name": "Lab 3", "entries": 36, "without_attempt": 36 },
        ])
    );
    let entered = instance.enter(code).await;
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
    assert_eq!(
        entered.json::<Value>()["candidate_entry"]["room"],
        json!("Lab 3")
    );
}

/// platform/invigilation#Session that is over while another writes
/// platform/invigilation#Room signed while another writes
/// platform/invigilation#Incident in a room already signed
/// platform/assignments#Report of another room
#[tokio::test]
async fn a_room_that_is_over_is_signed_by_its_staff_whatever_happens_in_another() {
    let rooms = Rooms::open().await;
    let examination = format!("/v1/examinations/{}", rooms.examination);
    let report = format!("{examination}/report");
    let read = async |session: &str, path: &str| rooms.send(session, Method::GET, path).await;
    let refused = |answer: &Answer| {
        assert!(answer.status().is_client_error(), "{}", answer.text());
        answer.json::<Value>()["code"].clone()
    };
    let sign = async |session: &str, room: &str| {
        rooms
            .instance
            .sign_report(rooms.examination, session, Some(room))
            .await
    };
    let record = async |of: &str, incident: Value| {
        let recorded = rooms
            .instance
            .post(
                &format!("{examination}{of}/incidents"),
                &rooms.administrator,
                &incident,
            )
            .await;
        assert_eq!(recorded.status(), StatusCode::CREATED);
    };
    let incident_in = async |place: usize| {
        let phone = json!({ "text": "A phone found under a desk" });
        record(&format!("/entries/{}", rooms.entries[place].0), phone).await;
    };
    // While its candidates may still start, and while one of them waits.
    let lab_2 = format!("{report}?room=Lab%202");
    assert_eq!(
        refused(&read(&rooms.sari, &lab_2).await),
        "room_not_finished"
    );
    rooms.wait(0..1).await;
    let window = rooms.read(&rooms.administrator, &examination).await;
    let opens_at = window["opens_at"].as_str().expect("an opening");
    let over = OffsetDateTime::parse(opens_at, &Rfc3339).expect("a time") + time::Duration::SECOND;
    let hours = json!([{
        "name": "Lab 2",
        "opens_at": opens_at,
        "closes_at": over.format(&Rfc3339).expect("a time"),
    }]);
    rooms.name_rooms(&hours).await;
    assert_eq!(
        refused(&read(&rooms.sari, &lab_2).await),
        "room_not_finished"
    );
    let refusal = format!("{examination}/entries/{}/refusal", rooms.entries[0].0);
    let turned_away = rooms.instance.post(&refusal, &rooms.sari, None).await;
    assert_eq!(turned_away.status(), StatusCode::OK);
    record("", json!({ "text": "Fire alarm" })).await;

    let signed = sign(&rooms.sari, "Lab 2").await;

    assert_eq!(signed.status(), StatusCode::OK, "{}", signed.text());
    let signed: Value = signed.json();
    assert_eq!(signed["room"], "Lab 2");
    assert_eq!(signed["attendance"].as_array().map(Vec::len), Some(20));
    assert_eq!(signed["happenings"].as_array().map(Vec::len), Some(2));
    assert_eq!(signed["happenings"][0]["type"], "entry.refused");
    assert_eq!(signed["happenings"][1]["incident"]["text"], "Fire alarm");
    assert_eq!(signed["signatures"][0]["room"], "Lab 2");
    for path in [format!("{report}?room=Lab%203"), report.clone()] {
        assert_eq!(refused(&read(&rooms.sari, &path).await), "not_assigned");
    }
    let unknown = format!("{report}?room=Lab2");
    assert_eq!(
        refused(&read(&rooms.administrator, &unknown).await),
        "not_found"
    );
    assert_eq!(
        refused(&sign(&rooms.administrator, "Lab 3").await),
        "room_not_finished"
    );

    incident_in(20).await;
    record("", json!({ "text": "Power cut", "room": "Lab 3" })).await;
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&rooms.instance.database.pool)
        .await
        .expect("the examination closed");
    // The last holds what the first did, and records nothing.
    for room in ["Lab 3", "Lab 2", "Lab 3"] {
        let signed = sign(&rooms.administrator, room).await;
        assert_eq!(signed.status(), StatusCode::OK, "{}", signed.text());
    }
    let standing = async |path: &str| -> Vec<Value> {
        let of: Value = read(&rooms.administrator, path).await.json();
        (of["signatures"].as_array().expect("signatures").iter())
            .map(|signature| json!([signature["room"], signature["current"]]))
            .collect()
    };
    let of_all = |lab_2: bool| {
        ["Lab 2", "Lab 3", "Lab 2"].map(|room| json!([room, room == "Lab 3" || lab_2]))
    };
    assert_eq!(standing(&report).await, of_all(true));
    assert_eq!(
        standing(&lab_2).await,
        [json!(["Lab 2", true]), json!(["Lab 2", true])]
    );
    incident_in(1).await;
    assert_eq!(standing(&report).await, of_all(false));
}

/// What the assignments of a staff member decide of an operation on an
/// examination with rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// It reaches every room, and needs an assignment that names none.
    Whole,
    /// It needs an assignment that covers its entry, or the room it names.
    Entry,
    /// It needs an assignment that covers any entry.
    AnyEntry,
    /// It acts on the entries covered, or lists them, and is refused to
    /// nobody.
    Covered,
    /// It is bound by no assignment.
    Unbound,
    /// No role of [`BOUND`] gives its scope.
    Lacking,
}

/// The reach of each operation whose path names an examination.
const REACHES: [(Reach, &[(&str, &str)]); 6] = [
    (
        Reach::Whole,
        &[
            ("PATCH", ""),
            ("DELETE", ""),
            ("POST", "/publication"),
            ("POST", "/close"),
            ("POST", "/room-change"),
            ("POST", "/incidents"),
            ("GET", "/report"),
            ("POST", "/report/signatures"),
        ],
    ),
    (
        Reach::Entry,
        &[
            ("POST", "/entries"),
            ("POST", "/entries/import"),
            ("GET", "/entries/{entry}"),
            ("PATCH", "/entries/{entry}"),
            ("DELETE", "/entries/{entry}"),
            ("POST", "/entries/{entry}/access-code"),
            ("POST", "/entries/{entry}/admission"),
            ("POST", "/entries/{entry}/incidents"),
            ("POST", "/entries/{entry}/move"),
            ("GET", "/entries/{entry}/observation"),
            ("GET", "/entries/{entry}/photo"),
            ("GET", "/entries/{entry}/record"),
            ("POST", "/entries/{entry}/refusal"),
            ("POST", "/entries/{entry}/reinstatement"),
            ("POST", "/entries/{entry}/resumption"),
            ("POST", "/entries/{entry}/suspension"),
            ("POST", "/entries/{entry}/termination"),
            ("POST", "/entries/{entry}/time"),
            ("POST", "/entries/{entry}/withdrawal"),
        ],
    ),
    (
        Reach::AnyEntry,
        &[
            ("GET", "/start-code"),
            ("POST", "/start-code"),
            ("GET", "/safe-exam-browser-quit-password"),
        ],
    ),
    (
        Reach::Covered,
        &[
            ("GET", "/entries"),
            ("GET", "/access-codes"),
            ("POST", "/admission"),
            ("GET", "/incidents"),
            ("GET", "/observation"),
            ("GET", "/observation/counts"),
            ("POST", "/suspension"),
            ("POST", "/resumption"),
            ("POST", "/time"),
        ],
    ),
    (
        Reach::Unbound,
        &[
            ("GET", ""),
            ("GET", "/safe-exam-browser-configuration"),
            ("GET", "/marking-progress"),
            ("GET", "/own-marks"),
            ("GET", "/markers"),
            ("PUT", "/markers"),
            ("POST", "/items/{item_key}/next-response"),
            ("POST", "/items/{item_key}/next-adjudication"),
        ],
    ),
    (
        Reach::Lacking,
        &[
            ("GET", "/markers/comparison"),
            ("GET", "/results"),
            ("GET", "/results/answers"),
            ("GET", "/results/export"),
            ("POST", "/results/reports"),
            ("GET", "/release"),
            ("POST", "/release"),
            ("POST", "/hold"),
            ("POST", "/entries/{entry}/termination-lifting"),
            ("GET", "/corrected-content"),
            ("GET", "/annulments/{item}"),
            ("POST", "/key-confirmation"),
            ("POST", "/rescoring"),
            ("GET", "/rescoring/changes"),
            ("POST", "/cohort-scoring"),
            ("PUT", "/entries/{entry}/outcomes/{outcome}"),
        ],
    ),
];

/// Each staff operation whose path names an examination, with its reach:
/// what only reads first, and what closes or deletes the examination last.
fn operations_on_an_examination() -> Vec<(Operation, Reach)> {
    let mut reaches: BTreeMap<(String, String), Reach> = REACHES
        .into_iter()
        .flat_map(|(reach, named)| {
            named.iter().map(move |(method, path)| {
                let template = format!("/v1/examinations/{{examination}}{path}");
                (((*method).to_owned(), template), reach)
            })
        })
        .collect();
    let mut operations: Vec<(Operation, Reach)> = staff_operations()
        .into_iter()
        .filter(|operation| operation.template.contains("{examination}"))
        .map(|operation| {
            let named = (operation.method.to_string(), operation.template.clone());
            let reach = reaches
                .remove(&named)
                .unwrap_or_else(|| panic!("{named:?} has no reach"));
            (operation, reach)
        })
        .collect();
    assert_eq!(reaches, BTreeMap::new(), "the API has none of these");
    operations.sort_by_key(|(operation, reach)| {
        (*reach == Reach::Whole, operation.method != Method::GET)
    });
    operations
}

/// What a request on an examination names.
#[derive(Debug, Clone, Copy)]
struct On<'a> {
    examination: ExaminationId,
    entry: EntryId,
    /// The room an addition of entries gives them.
    room: Option<&'a str>,
    /// The examination a move leads to.
    moved_to: &'a str,
}

/// The `code` of the answer to `operation` on `on` with `session`, null when
/// it is no refusal, and its text.
async fn code_and_text(
    instance: &Instance,
    session: &str,
    operation: &Operation,
    on: On<'_>,
) -> (Value, String) {
    let Operation {
        method, template, ..
    } = operation;
    let path = filled(template, |name| match name {
        "examination" => on.examination.to_string(),
        "entry" => on.entry.to_string(),
        _ => identifier_of_none(name),
    });
    let mut body = body(method, template, &identifier_of_none("record"));
    if let Some(body) = &mut body {
        if let (Some(room), true) = (on.room, template.ends_with("/entries")) {
            body["room"] = json!(room);
        }
        if let (Some(room), true) = (on.room, template.ends_with("/entries/import")) {
            body["candidates"][0]["room"] = json!(room);
        }
        if template.ends_with("/move") {
            body["examination"] = json!(on.moved_to);
        }
    }
    let request = instance
        .with_session(method.clone(), &path, session)
        .header(IF_MATCH, "*");
    let answer = with_body(request, method, body.as_ref())
        .send_checked()
        .await;
    let text = answer.text().to_owned();
    let code = serde_json::from_str::<Value>(&text)
        .map_or(Value::Null, |answered| answered["code"].clone());
    (code, text)
}

/// The roles that assignments bind, and those that give nothing of the whole
/// of an examination.
const BOUND: [Role; 4] = [
    Role::Author,
    Role::Coordinator,
    Role::Invigilator,
    Role::Marker,
];

/// An operation added to the API without a reach fails here.
///
/// platform/assignments#Operations within the assignments
/// platform/assignments#Operations on an examination within the assignments
/// platform/assignments#Operations on the whole of an examination
/// platform/assignments#Entry of another room
/// platform/entries#Entry read outside the assignments
#[tokio::test]
async fn each_operation_on_an_examination_with_rooms_reaches_what_the_assignments_cover() {
    let rooms = Rooms::open().await;
    let instance = &rooms.instance;
    sqlx::query("UPDATE examinations SET start_code_minutes = 15")
        .execute(&instance.database.pool)
        .await
        .expect("the start code stated");
    let held = instance
        .patch(
            "/v1/organization",
            &rooms.administrator,
            &json!({ "photo_retention_days": 30 }),
        )
        .await;
    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    let elsewhere = instance
        .staff_session(rooms.organization, "eka@example.org", &BOUND)
        .await;
    let of_lab_2 = instance
        .staff_session(rooms.organization, "dewi@example.org", &BOUND)
        .await;
    let assigned = rooms
        .assign(
            "dewi@example.org",
            &json!([{ "examination": rooms.examination, "room": "Lab 2" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let moved_to = draft(instance, &rooms.administrator).await;
    let (lab_2, lab_3) = rooms.entries.split_at(20);
    let mut of_their_own = lab_2.iter().cycle();

    for (operation, reach) in operations_on_an_examination() {
        let named = format!("{} {}", operation.method, operation.template);
        let send = async |session: &str, entry: EntryId, room: &str| {
            let on = On {
                examination: rooms.examination,
                entry,
                room: Some(room),
                moved_to: &moved_to,
            };
            code_and_text(instance, session, &operation, on).await
        };
        let (own, _) = *of_their_own.next().expect("an entry of Lab 2");
        let (in_none, _) = send(&elsewhere, own, "Lab 2").await;
        let (in_another, text) = send(&of_lab_2, lab_3[0].0, "Lab 3").await;
        let refused = |code: &Value| code == "not_assigned";
        assert_eq!(
            (refused(&in_none), refused(&in_another)),
            match reach {
                Reach::Whole | Reach::Entry => (true, true),
                Reach::AnyEntry => (true, false),
                Reach::Covered | Reach::Unbound | Reach::Lacking => (false, false),
            },
            "{named}: {in_none}, {in_another}"
        );
        for code in [in_none, in_another] {
            assert_eq!(
                code == "missing_scope",
                reach == Reach::Lacking,
                "{named}: {code}"
            );
        }
        if reach == Reach::Covered {
            let named_there = text.contains("Lab 3")
                || lab_3
                    .iter()
                    .any(|(entry, _)| text.contains(&entry.to_string()));
            assert!(!named_there, "{named}: {text}");
        }
        if reach == Reach::Entry {
            let (code, _) = send(&of_lab_2, own, "Lab 2").await;
            assert!(!refused(&code), "{named} in their own room");
        }
    }
}

/// platform/assignments#Staff bound by no assignment
#[tokio::test]
async fn no_operation_on_an_examination_without_rooms_asks_for_an_assignment() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 40).await;
    let session = instance
        .staff_session(organization, "eka@example.org", &BOUND)
        .await;
    let moved_to = draft(&instance, &session).await;

    for ((operation, _), (entry, _)) in operations_on_an_examination()
        .into_iter()
        .zip(entries.iter().cycle())
    {
        let on = On {
            examination,
            entry: *entry,
            room: None,
            moved_to: &moved_to,
        };
        let (code, _) = code_and_text(&instance, &session, &operation, on).await;
        assert_ne!(
            code, "not_assigned",
            "{} {}",
            operation.method, operation.template
        );
    }
}

/// The reach of each operation sent the identifier of a candidate record or
/// of a group, on the entries of that record or of the group's members.
const REACHES_OF_CANDIDATES: [(Reach, &[(&str, &str)]); 4] = [
    (
        Reach::Entry,
        &[
            ("GET", "/v1/candidate-records/{record}"),
            ("GET", "/v1/candidate-records/{record}/additional-times"),
            ("PATCH", "/v1/candidate-records/{record}"),
            ("PUT", "/v1/candidate-records/{record}/photo"),
            ("DELETE", "/v1/candidate-records/{record}/photo"),
            ("POST", "/v1/examinations/{examination}/entries"),
            ("DELETE", "/v1/groups/{group}"),
            ("POST", "/v1/groups/{group}/members"),
            ("DELETE", "/v1/groups/{group}/members/{record}"),
        ],
    ),
    (Reach::Covered, &[("GET", "/v1/candidate-records")]),
    (
        Reach::Unbound,
        &[
            ("GET", "/v1/groups/{group}"),
            ("PATCH", "/v1/groups/{group}"),
        ],
    ),
    (
        Reach::Lacking,
        &[
            ("DELETE", "/v1/candidate-records/{record}"),
            ("GET", "/v1/candidate-records/{record}/export"),
            ("GET", "/v1/candidate-records/{record}/results"),
        ],
    ),
];

/// Whether a request of `operation` holds the identifier of a candidate
/// record or of a group, as `description` says.
fn names_candidates(description: &Value, operation: &Operation) -> bool {
    let method = operation.method.as_str().to_lowercase();
    let described = &description["paths"][&operation.template][method];
    let mut unread = vec![&described["parameters"], &described["requestBody"]];
    let mut read = BTreeSet::new();
    while let Some(value) = unread.pop() {
        if let Some(reference) = value["$ref"].as_str() {
            let schema = reference.rsplit('/').next().expect("a schema");
            if ["CandidateRecordId", "GroupId"].contains(&schema) {
                return true;
            }
            if read.insert(schema) {
                unread.push(&description["components"]["schemas"][schema]);
            }
        }
        match value {
            Value::Array(values) => unread.extend(values),
            Value::Object(members) => unread.extend(members.values()),
            _ => {}
        }
    }
    false
}

/// The `code` and the text of the answer to each request of `operation` on
/// the candidate record `record`, or on the group `group`, with `session`,
/// whose own examination is `examination`.
async fn codes_and_texts(
    instance: &Instance,
    session: &str,
    operation: &Operation,
    (record, group, examination): (&str, &str, &str),
) -> Vec<(Value, String)> {
    let Operation {
        method, template, ..
    } = operation;
    let mut path = filled(template, |name| match name {
        "record" => record.to_owned(),
        "group" => group.to_owned(),
        "examination" => examination.to_owned(),
        _ => identifier_of_none(name),
    });
    if template == "/v1/candidate-records" {
        path = format!("{path}?group={group}");
    }
    let mut bodies = vec![body(method, template, record)];
    if template.ends_with("/entries") {
        bodies.push(Some(json!({ "group": group })));
    }
    let mut answers = Vec::new();
    for body in &bodies {
        let mut request = instance.with_session(method.clone(), &path, session);
        if *method == Method::PATCH {
            request = request.header(IF_MATCH, "*");
        }
        if *method == Method::PUT {
            request = request
                .header(CONTENT_TYPE, "image/jpeg")
                .body(telephone_photo(64, 48, 1));
        }
        let answer = with_body(request, method, body.as_ref())
            .send_checked()
            .await;
        let text = answer.text().to_owned();
        let code = serde_json::from_str::<Value>(&text)
            .map_or(Value::Null, |answered| answered["code"].clone());
        answers.push((code, text));
    }
    answers
}

/// An operation that is sent a candidate record or a group and has no reach
/// fails here.
///
/// platform/assignments#Operations within the assignments
/// platform/assignments#Lists within the assignments
#[tokio::test]
async fn each_operation_sent_a_candidate_of_another_room_reaches_what_the_assignments_cover() {
    let rooms = Rooms::open().await;
    let instance = &rooms.instance;
    let session = instance
        .staff_session(rooms.organization, "dewi@example.org", &BOUND)
        .await;
    let assigned = rooms
        .assign(
            "dewi@example.org",
            &json!([{ "examination": rooms.examination, "room": "Lab 2" }]),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let own = rooms.record_in("Lab 2").await;
    let other = rooms.record_in("Lab 3").await;
    let of_own = rooms.group("Year 12", &[&own]).await;
    let of_other = rooms.group("Year 13", &[&other]).await;
    let examination = draft(instance, &session).await;
    let mut reaches: BTreeMap<(&str, &str), Reach> = REACHES_OF_CANDIDATES
        .into_iter()
        .flat_map(|(reach, named)| named.iter().map(move |named| (*named, reach)))
        .collect();
    let description = description();
    let operations = staff_operations();

    for operation in &operations {
        if !names_candidates(&description, operation) {
            continue;
        }
        let named = (operation.method.as_str(), operation.template.as_str());
        let reach = reaches
            .remove(&named)
            .unwrap_or_else(|| panic!("{named:?} has no reach"));

        let of_another = (other.as_str(), of_other.as_str(), examination.as_str());
        for (code, text) in codes_and_texts(instance, &session, operation, of_another).await {
            let expected = match reach {
                Reach::Entry => json!("not_assigned"),
                Reach::Lacking => json!("missing_scope"),
                _ => Value::Null,
            };
            assert_eq!(code, expected, "{named:?}: {text}");
            assert!(!text.contains(&other), "{named:?}: {text}");
        }
        let of_theirs = (own.as_str(), of_own.as_str(), examination.as_str());
        for (code, text) in codes_and_texts(instance, &session, operation, of_theirs).await {
            assert_ne!(code, "not_assigned", "{named:?}: {text}");
        }
    }
    assert_eq!(reaches, BTreeMap::new(), "the API has none of these");
}

/// platform/assignments#Candidate of another room entered in one's own draft
#[tokio::test]
async fn a_candidate_of_another_room_is_not_entered_in_an_examination_of_ones_own() {
    let rooms = Rooms::open().await;
    let other = rooms.record_in("Lab 3").await;
    let examination = draft(&rooms.instance, &rooms.sari).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let record = format!("/v1/candidate-records/{other}");
    let known = rooms.read(&rooms.administrator, &record).await;

    for (path, asked) in [
        (entries.clone(), json!({ "candidate_records": [other] })),
        (
            format!("{entries}/import"),
            json!({ "candidates": [{ "reference": known["reference"] }] }),
        ),
    ] {
        let refused = rooms.instance.post(&path, &rooms.sari, &asked).await;
        let refused = refused.json_with(StatusCode::FORBIDDEN);
        assert_eq!(refused["code"], "not_assigned", "{path}");
    }

    let listed = rooms.send(&rooms.sari, Method::GET, &entries).await;
    assert_eq!(listed.json::<Value>()["data"], json!([]));
    let read = rooms.send(&rooms.sari, Method::GET, &record).await;
    assert_eq!(read.status(), StatusCode::FORBIDDEN);
}

/// The same group adds nobody, and is refused to nobody, where the
/// examination holds each member's entry already.
///
/// platform/assignments#Group with a candidate of another room
#[tokio::test]
async fn a_group_that_holds_a_candidate_of_another_room_is_refused_whole_naming_nobody() {
    let rooms = Rooms::open().await;
    let own = rooms.record_in("Lab 2").await;
    let other = rooms.record_in("Lab 3").await;
    let group = rooms.group("Year 12", &[&own, &other]).await;
    let examination = draft(&rooms.instance, &rooms.sari).await;
    let enter = async |examination: &str| {
        let entries = format!("/v1/examinations/{examination}/entries");
        rooms
            .instance
            .post(&entries, &rooms.sari, &json!({ "group": group }))
            .await
    };

    let refused = enter(&examination).await;
    let entered_already = enter(&rooms.examination.to_string()).await;

    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let problem = refused.json::<Value>();
    assert_eq!(problem["code"], "not_assigned");
    assert_eq!(problem["errors"][0]["field"], "/group");
    for record in [&own, &other] {
        assert!(!refused.text().contains(record), "{}", refused.text());
    }
    let entries = format!("/v1/examinations/{examination}/entries");
    let listed = rooms.send(&rooms.sari, Method::GET, &entries).await;
    assert_eq!(listed.json::<Value>()["data"], json!([]));
    assert_eq!(entered_already.status(), StatusCode::OK);
    assert_eq!(entered_already.json::<Value>()["added"], json!([]));
}
