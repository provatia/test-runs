//! The rooms of an examination: those it names beside those its entries
//! state, a room renamed, and candidates divided among the rooms.

use std::collections::BTreeMap;

use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::header::IF_MATCH;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::entries::records;
use crate::examinations::{draft, invalid_fields};
use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{KERNEL, audit_trail, published_entries, signed_in, staff_member_id};

/// A published examination that is open, with an administrator.
struct Published {
    instance: Instance,
    administrator: String,
    /// The path of the examination.
    path: String,
    entries: Vec<(EntryId, String)>,
}

impl Published {
    /// One of `count` entries, each in `room`, or in none.
    async fn with_entries(count: usize, room: Option<&str>) -> Self {
        let (instance, organization, examination, entries) = published_entries(KERNEL, count).await;
        sqlx::query("UPDATE entries SET room = $1")
            .bind(room)
            .execute(&instance.database.pool)
            .await
            .expect("the room of the entries");
        let administrator = instance
            .staff_session(organization, "rina@example.org", &[Role::Administrator])
            .await;
        Self {
            instance,
            administrator,
            path: format!("/v1/examinations/{examination}"),
            entries,
        }
    }

    /// The examination, which the administrator gives the rooms `named`.
    async fn name_rooms(&self, named: &Value) -> Value {
        let change = json!({ "rooms": named });
        (self.instance)
            .patch(&self.path, &self.administrator, &change)
            .await
            .json_with(StatusCode::OK)
    }

    /// The examination, as the administrator reads it.
    async fn read(&self) -> Value {
        self.instance.read(&self.path, &self.administrator).await
    }

    /// The answer to the administrator's `division`, made on the examination
    /// as it is read now.
    async fn divide(&self, division: &Value) -> Answer {
        (self.instance)
            .change_rooms(&self.path, &self.administrator, division)
            .await
    }

    /// How many entries state each room, or none.
    async fn seated(&self) -> BTreeMap<Option<String>, i64> {
        sqlx::query_as("SELECT room, count(*) FROM entries GROUP BY room")
            .fetch_all(&self.instance.database.pool)
            .await
            .expect("the rooms of the entries")
            .into_iter()
            .collect()
    }

    /// How many audit records of each action were recorded since the first
    /// `before` of the audit trail.
    async fn recorded_since(&self, before: usize) -> BTreeMap<String, usize> {
        let mut recorded = BTreeMap::new();
        for (_, action, _) in audit_trail(&self.instance).await.split_off(before) {
            *recorded.entry(action).or_default() += 1;
        }
        recorded
    }
}

/// A room as an examination answers with it, without hours of its own, of
/// whose `entries` so many have no attempt.
fn room(name: &str, entries: i64, without_attempt: i64) -> Value {
    json!({ "name": name, "entries": entries, "without_attempt": without_attempt })
}

/// platform/examinations#Rooms named before their candidates
/// platform/examinations#Room of a list beside those named
#[tokio::test]
async fn an_examination_answers_the_rooms_it_names_and_after_them_those_its_entries_state() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let examination = format!("/v1/examinations/{}", draft(&instance, &session).await);
    let entries = format!("{examination}/entries");
    let candidates = json!({ "candidate_records": records(&instance, &session, 60).await });
    let entered = instance.post(&entries, &session, &candidates).await;
    assert_eq!(entered.status(), StatusCode::OK, "{}", entered.text());

    let named = json!({ "rooms": [{ "name": "Lab 2" }, { "name": "Lab 1" }, { "name": "Lab 3" }] });
    let named = instance.patch(&examination, &session, &named).await;
    let named = named.json_with(StatusCode::OK);

    let [lab_2, lab_1, lab_3] = ["Lab 2", "Lab 1", "Lab 3"].map(|name| room(name, 0, 0));
    assert_eq!(named["rooms"], json!([lab_2, lab_1, lab_3]));
    let without_room = json!({ "entries": 60, "without_attempt": 60 });
    assert_eq!(named["without_room"], without_room);

    let listed = ["2027-0100", "2027-0101"].map(
        |reference| json!({ "reference": reference, "name": "Eko Prasetyo", "room": "Lab 4" }),
    );
    let import = format!("{entries}/import");
    let listed = json!({ "candidates": listed });
    let imported = instance.post(&import, &session, &listed).await;
    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());

    let read = instance.read(&examination, &session).await;
    let lab_4 = room("Lab 4", 2, 2);
    assert_eq!(read["rooms"], json!([lab_2, lab_1, lab_3, lab_4]));
    assert_eq!(read["without_room"], without_room);
}

/// platform/examinations#Room left out while somebody is in it
#[tokio::test]
async fn a_room_left_out_stays_one_of_the_examination_while_somebody_is_in_it() {
    let published = Published::with_entries(20, Some("Lab 2")).await;
    let window = published.read().await;
    let with_hours = json!({
        "name": "Lab 2", "opens_at": window["opens_at"], "closes_at": window["closes_at"],
    });
    let named = json!([{ "name": "Lab 1" }, with_hours, { "name": "Lab 3" }]);
    let named = published.name_rooms(&named).await;
    assert_eq!(named["rooms"][1]["closes_at"], window["closes_at"]);

    let left = published.name_rooms(&json!([{ "name": "Lab 1" }])).await;

    let expected = json!([room("Lab 1", 0, 0), room("Lab 2", 20, 20)]);
    assert_eq!(left["rooms"], expected);
    // With nobody but who is withdrawn in it, it is none.
    sqlx::query("UPDATE entries SET state = 'withdrawn'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the entries withdrawn");
    assert_eq!(
        published.read().await["rooms"],
        json!([room("Lab 1", 0, 0)])
    );
}

/// A room has the hours of its examination again once a change leaves its own
/// out, or gives them as `null`.
#[tokio::test]
async fn a_room_whose_hours_are_taken_away_has_those_of_the_examination() {
    let published = Published::with_entries(1, Some("Lab 2")).await;
    let window = published.read().await;
    let with_hours = json!([{
        "name": "Lab 2", "opens_at": window["opens_at"], "closes_at": window["closes_at"],
    }]);
    for without in [
        json!({ "name": "Lab 2" }),
        json!({ "name": "Lab 2", "opens_at": null, "closes_at": null }),
    ] {
        let named = published.name_rooms(&with_hours).await;
        assert_eq!(named["rooms"][0]["closes_at"], window["closes_at"]);
        let named = published.name_rooms(&json!([without])).await;
        assert_eq!(named["rooms"], json!([room("Lab 2", 1, 1)]), "{without}");
    }
}

/// platform/audit#Room taken out and another added
/// platform/audit#Room of a list renamed and given hours
#[tokio::test]
async fn the_trail_tells_what_changed_of_each_room_wherever_it_stands() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let examination = format!("/v1/examinations/{}", draft(&instance, &session).await);
    let listed = json!({
        "candidates": [{ "reference": "2027-0100", "name": "Eko Prasetyo", "room": "Lab 9" }],
    });
    let import = format!("{examination}/entries/import");
    let imported = instance.post(&import, &session, &listed).await;
    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    let at = |minute: u8| format!("2047-01-11T08:{minute:02}:00Z");
    let hours = |minute| json!({ "opens_at": at(0), "closes_at": at(minute) });
    let until = |name: &str, minute| {
        let mut room = hours(minute);
        room["name"] = json!(name);
        room
    };
    let [one, two, three, four] =
        [("Lab 1", 10), ("Lab 2", 20), ("Lab 3", 30), ("Lab 4", 40)].map(|(n, m)| until(n, m));
    let mut renamed = until("Lab 9A", 50);
    renamed["renamed_from"] = json!("Lab 9");

    for (rooms, told) in [
        (
            json!([one, two, three]),
            json!([
                { "field": "/rooms/0", "after": hours(10) },
                { "field": "/rooms/1", "after": hours(20) },
                { "field": "/rooms/2", "after": hours(30) },
            ]),
        ),
        (
            json!([two, three, four]),
            json!([
                { "field": "/rooms/0", "before": hours(10) },
                { "field": "/rooms/2", "after": hours(40) },
            ]),
        ),
        (
            json!([renamed, two, three, four]),
            json!([
                { "field": "/rooms/0/name" },
                { "field": "/rooms/0/closes_at", "after": at(50) },
                { "field": "/rooms/0/opens_at", "after": at(0) },
            ]),
        ),
        // Left out, "Lab 9A" stays a room, since a candidate is in it.
        (
            json!([two, three]),
            json!([
                { "field": "/rooms/3", "before": hours(40) },
                { "field": "/rooms/2/closes_at", "before": at(50) },
                { "field": "/rooms/2/opens_at", "before": at(0) },
            ]),
        ),
    ] {
        let change = json!({ "rooms": rooms });
        let changed = instance.patch(&examination, &session, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        let trail = instance
            .read("/v1/audit-records?action=examination.update", &session)
            .await;
        let last = trail["data"].as_array().and_then(|records| records.last());
        assert_eq!(last.expect("a record")["changes"], told, "{rooms}");
    }
}

/// platform/examinations#Room typed wrongly
#[tokio::test]
async fn a_room_renamed_takes_everyone_in_it_and_its_staff_along() {
    let published = Published::with_entries(20, Some("Lab Komuter 1")).await;
    let Published {
        instance,
        administrator,
        path,
        entries,
    } = &published;
    let begun: Vec<_> = (entries[..3].iter())
        .map(|(entry, _)| entry.uuid())
        .collect();
    sqlx::query(
        "WITH made AS (
             INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
             SELECT organization_id, 'att_' || entry_id, entry_id, now() FROM entries
             WHERE entry_id = ANY($1)
             RETURNING entry_id, attempt_id)
         UPDATE entries AS entry SET attempt_id = made.attempt_id FROM made
         WHERE entry.entry_id = made.entry_id",
    )
    .bind(begun)
    .execute(&instance.database.pool)
    .await
    .expect("the attempts begun");
    let examination = path.rsplit('/').next().expect("an identifier");
    let organization = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .map(|organization: uuid::Uuid| organization.into())
        .expect("the organisation");
    let sari = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let member = staff_member_id(instance, "sari@example.org").await;
    let assigned = json!({
        "assignments": [{ "examination": examination, "room": "Lab Komuter 1" }],
    });
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            administrator,
            &assigned,
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    let before = audit_trail(instance).await.len();

    let renamed = json!([{ "name": "Lab Komputer 1", "renamed_from": "Lab Komuter 1" }]);
    let renamed = published.name_rooms(&renamed).await;

    let expected = json!([room("Lab Komputer 1", 20, 17)]);
    assert_eq!(renamed["rooms"], expected);
    assert_eq!(published.read().await["rooms"], expected);
    let me = instance.read("/v1/me", &sari).await;
    assert_eq!(
        me["assignments"],
        json!([{ "examination": examination, "room": "Lab Komputer 1" }])
    );
    assert_eq!(
        published.recorded_since(before).await,
        [("examination.update".to_owned(), 1)].into()
    );
    let (_, printed_before) = &entries[3];
    let entered = instance.enter(printed_before).await;
    let entered = entered.json_with(StatusCode::CREATED);
    assert_eq!(entered["candidate_entry"]["room"], "Lab Komputer 1");
}

/// platform/examinations#Name of another room
#[tokio::test]
async fn a_room_is_renamed_neither_as_another_nor_twice_nor_where_there_is_none() {
    let published = Published::with_entries(2, Some("Lab 2")).await;
    published.name_rooms(&json!([{ "name": "Lab 1" }])).await;
    let held = published.read().await;
    let before = audit_trail(&published.instance).await.len();

    for (rooms, field) in [
        (
            json!([{ "name": "Lab 2", "renamed_from": "Lab 1" }]),
            "/rooms/0/name",
        ),
        (
            json!([{ "name": "Lab 1", "renamed_from": "Lab 2" }]),
            "/rooms/0/name",
        ),
        (
            json!([{ "name": "Lab 1" }, { "name": "Lab 4", "renamed_from": "Lab 3" }]),
            "/rooms/1/renamed_from",
        ),
        (
            json!([
                { "name": "Lab 4", "renamed_from": "Lab 2" },
                { "name": "Lab 5", "renamed_from": "Lab 2" },
            ]),
            "/rooms/1/renamed_from",
        ),
    ] {
        let change = json!({ "rooms": rooms });
        let refused = (published.instance)
            .patch(&published.path, &published.administrator, &change)
            .await;
        assert_eq!(invalid_fields(&refused), [field], "{change}");
    }

    assert_eq!(published.read().await, held);
    assert_eq!(published.recorded_since(before).await, BTreeMap::new());
}

/// platform/examinations#Room renamed after its report was signed
#[tokio::test]
async fn a_signature_stays_under_the_name_that_the_room_had() {
    let published = Published::with_entries(2, Some("Lab 2")).await;
    let window = published.read().await;
    let opens_at = window["opens_at"].as_str().expect("an opening");
    let over = OffsetDateTime::parse(opens_at, &Rfc3339).expect("a time") + time::Duration::SECOND;
    let over = over.format(&Rfc3339).expect("a time");
    let named = |name: &str| json!({ "name": name, "opens_at": opens_at, "closes_at": over });
    let sign = async |room: &str| {
        let examination = published.path.rsplit('/').next().expect("an identifier");
        (published.instance)
            .sign_report(examination, &published.administrator, Some(room))
            .await
            .json_with(StatusCode::OK)
    };
    let signatures = |report: &Value| -> Vec<Value> {
        (report["signatures"].as_array().expect("signatures").iter())
            .map(|signature| json!([signature["room"], signature["current"]]))
            .collect()
    };
    published.name_rooms(&json!([named("Lab 2")])).await;
    sign("Lab 2").await;

    let mut renamed = named("Lab 2A");
    renamed["renamed_from"] = json!("Lab 2");
    published.name_rooms(&json!([renamed])).await;

    let signed = sign("Lab 2A").await;
    assert_eq!(signatures(&signed), [json!(["Lab 2A", true])]);
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&published.instance.database.pool)
        .await
        .expect("the examination closed");
    let report = format!("{}/report", published.path);
    let whole = (published.instance)
        .read(&report, &published.administrator)
        .await;
    let both = [json!(["Lab 2", false]), json!(["Lab 2A", true])];
    assert_eq!(signatures(&whole), both);
}

/// platform/entries#Sixty candidates in three rooms
#[tokio::test]
async fn candidates_without_a_room_are_divided_in_the_order_they_were_entered() {
    let published = Published::with_entries(60, None).await;
    let before = audit_trail(&published.instance).await.len();

    let division = json!({ "from": null, "to": [
        { "room": "Lab 1", "entries": 25 },
        { "room": "Lab 2", "entries": 25 },
        { "room": "Lab 3", "entries": 5 },
    ] });
    let divided = published.divide(&division).await;

    let divided = divided.json_with(StatusCode::OK);
    assert_eq!(divided, json!({ "changed": 55, "left": 5 }));
    let listed = (published.instance)
        .read(
            &format!("{}/entries?limit=100", published.path),
            &published.administrator,
        )
        .await;
    let rooms: Vec<_> = (listed["data"].as_array().expect("entries").iter())
        .map(|entry| entry["room"].as_str())
        .collect();
    let expected = [
        [Some("Lab 1"); 25].as_slice(),
        &[Some("Lab 2"); 25],
        &[Some("Lab 3"); 5],
        &[None; 5],
    ];
    assert_eq!(rooms, expected.concat());
    assert_eq!(
        published.recorded_since(before).await,
        [("entry.set_room".to_owned(), 55)].into()
    );
}

/// platform/entries#Two who divide the same candidates
#[tokio::test]
async fn of_two_who_divide_the_same_candidates_one_divides_them() {
    let published = Published::with_entries(60, None).await;
    let shares = ["Lab 1", "Lab 2", "Lab 3"].map(|room| json!({ "room": room, "entries": 20 }));
    let division = json!({ "from": null, "to": shares });
    let before = audit_trail(&published.instance).await.len();

    let (one, other) = tokio::join!(published.divide(&division), published.divide(&division));

    let (divided, refused) = if one.status() == StatusCode::OK {
        (one, other)
    } else {
        (other, one)
    };
    assert_eq!(
        divided.json_with(StatusCode::OK),
        json!({ "changed": 60, "left": 0 })
    );
    assert_eq!(refused.conflict(), "too_few_entries");
    let twenty = ["Lab 1", "Lab 2", "Lab 3"].map(|room| (Some(room.to_owned()), 20));
    assert_eq!(published.seated().await, twenty.into());
    assert_eq!(
        published.recorded_since(before).await,
        [("entry.set_room".to_owned(), 60)].into()
    );
}

/// platform/entries#Room renamed by a colleague meanwhile
#[tokio::test]
async fn a_division_among_rooms_read_before_a_colleague_renamed_one_is_refused() {
    let published = Published::with_entries(60, None).await;
    let named = json!([{ "name": "Lab 1" }, { "name": "Lab 2" }]);
    published.name_rooms(&named).await;
    let (instance, session) = (&published.instance, &published.administrator);
    let read = instance.tag_of(&published.path, session).await;
    let read = read.expect("the tag of an examination");
    let path = format!("{}/room-change", published.path);
    let divide = async |key: &str| {
        let division = json!({ "from": null, "to": [{ "room": "Lab 1", "entries": 20 }] });
        instance
            .with_session(Method::POST, &path, session)
            .header(IF_MATCH, &read)
            .header("Idempotency-Key", key)
            .json(&division)
            .send_checked()
            .await
    };
    // Who is in the rooms is no part of what was read.
    for (key, left) in [("one", 40), ("another", 20)] {
        let divided = divide(key).await.json_with(StatusCode::OK);
        assert_eq!(divided, json!({ "changed": 20, "left": left }));
    }
    let renamed = json!([{ "name": "Lab 1A", "renamed_from": "Lab 1" }, { "name": "Lab 2" }]);
    published.name_rooms(&renamed).await;

    let refused = divide("third").await;

    let refused = refused.json_with(StatusCode::PRECONDITION_FAILED);
    assert_eq!(refused["code"], "precondition_failed");
    let seated = [(None, 20), (Some("Lab 1A".to_owned()), 40)];
    assert_eq!(published.seated().await, seated.into());
    // What was carried out is answered as that, whatever came after it.
    let repeated = divide("one").await.json_with(StatusCode::OK);
    assert_eq!(repeated, json!({ "changed": 0, "left": 20 }));
}

/// A change of rooms that names none, one twice, the one they are in, or
/// nobody for it is refused, and changes no entry.
#[tokio::test]
async fn a_division_names_each_room_once_and_somebody_for_it() {
    let published = Published::with_entries(2, Some("Lab 2")).await;
    let lab_3 = json!({ "room": "Lab 3", "entries": 1 });
    for (division, field) in [
        (json!({ "to": [lab_3] }), "/from"),
        (json!({ "from": "Lab 2", "to": [] }), "/to"),
        (
            json!({ "from": "Lab 2", "to": [lab_3, lab_3] }),
            "/to/1/room",
        ),
        (
            json!({ "from": "Lab 2", "to": [{ "room": "Lab 2", "entries": 1 }] }),
            "/to/0/room",
        ),
        (
            json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": 0 }] }),
            "/to/0/entries",
        ),
    ] {
        let refused = published.divide(&division).await;
        assert_eq!(invalid_fields(&refused), [field], "{division}");
    }
    let all = [(Some("Lab 2".to_owned()), 2)];
    assert_eq!(published.seated().await, all.into());
}
