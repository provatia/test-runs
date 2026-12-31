//! The additional times of a candidate record, in the examinations that its
//! candidate has not started.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::entries::records;
use crate::examinations::algebra;
use crate::instance::Instance;
use crate::support::{KERNEL, signed_in, staff_member_id};

/// Enters `record` in a new examination titled `title`, in `room`, and
/// returns the identifiers of the examination and of the entry.
async fn enter(
    (instance, session): (&Instance, &str),
    record: &Value,
    title: &str,
    room: &str,
) -> (Value, Value) {
    let stated = algebra(&json!({ "title": title }));
    let created: Value = instance
        .post("/v1/examinations", session, &stated)
        .await
        .json_with(StatusCode::CREATED);
    let examination = created["id"].as_str().expect("an identifier");
    let entries = format!("/v1/examinations/{examination}/entries");
    let entered = json!({ "candidate_records": [record], "room": room });
    let added = instance.post(&entries, session, &entered).await;
    let entry = added.json_with(StatusCode::OK)["added"][0]["id"].clone();
    (created["id"].clone(), entry)
}

/// Runs `statements`. The seconds of an entry are changed so, since a change
/// of them asks a kernel, which this suite runs without.
async fn run(instance: &Instance, statements: &'static str) {
    sqlx::raw_sql(statements)
        .execute(&instance.database.pool)
        .await
        .expect("the rows are changed");
}

/// The additional times of `record`, as `session` lists them.
async fn listed((instance, session): (&Instance, &str), record: &Value) -> Value {
    let record = record.as_str().expect("an identifier");
    let path = format!("/v1/candidate-records/{record}/additional-times");
    instance.read(&path, session).await["data"].clone()
}

/// platform/entries#Time of their own in one of two examinations
/// platform/entries#Time of their own that no start takes any more
#[tokio::test]
async fn a_record_names_the_examinations_not_started_that_give_it_a_time_of_its_own() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let by = (&instance, session.as_str());
    let record = &records(&instance, &session, 1).await[0];
    let (examination, entry) = enter(by, record, "Algebra", "Lab 2").await;
    for title in ["Biology", "Chemistry", "History", "Physics"] {
        enter(by, record, title, "Lab 2").await;
    }
    run(
        &instance,
        r#"
        CREATE TEMPORARY VIEW titled AS
            SELECT entry_id, title FROM entries JOIN examinations USING (examination_id);
        UPDATE entries SET additional_seconds = '{ "P1": 600 }'
            WHERE entry_id IN (SELECT entry_id FROM titled WHERE title <> 'Biology');
        UPDATE entries SET state = 'withdrawn'
            WHERE entry_id IN (SELECT entry_id FROM titled WHERE title = 'Chemistry');
        INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
            SELECT organization_id, 'att_1', entry_id, now() FROM entries
            WHERE entry_id IN (SELECT entry_id FROM titled WHERE title = 'History');
        UPDATE entries SET state = 'admitted', attempt_id = 'att_1'
            WHERE entry_id IN (SELECT entry_id FROM titled WHERE title = 'History');
        UPDATE examinations SET state = 'closed', delivery_id = 'dlv_1' WHERE title = 'Physics';"#,
    )
    .await;

    assert_eq!(
        listed(by, record).await,
        json!([{
            "examination": examination,
            "examination_title": "Algebra",
            "entry": entry,
            "additional_seconds": { "P1": 600 },
        }])
    );
}

/// platform/entries#End before a test that is not described
/// platform/entries#Need told to who may read the candidate record alone
#[tokio::test]
async fn an_end_is_told_where_no_kernel_says_whether_more_time_fits_and_to_who_reads_candidates() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let releasing = instance
        .staff_session(organization, "sari@example.org", &[Role::Results])
        .await;
    let by = (&instance, administrator.as_str());
    let record = &records(&instance, &administrator, 1).await[0];
    for title in ["Algebra", "Biology"] {
        enter(by, record, title, "Lab 2").await;
    }
    run(
        &instance,
        r#"
        UPDATE examinations SET ends_at = closes_at + interval '1 hour' WHERE title = 'Algebra';
        UPDATE candidate_records SET pnp_document =
            '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><time-multiplier>1.5</time-multiplier></additional-testing-time></access-for-all-pnp>';"#,
    )
    .await;

    let times = listed(by, record).await;
    let told: Vec<_> = (times.as_array().expect("the additional times").iter())
        .map(|time| {
            (
                &time["examination_title"],
                &time["additional_seconds"],
                &time["cut_short_at"],
            )
        })
        .collect();
    assert_eq!(
        json!(told),
        json!([["Algebra", {}, "2047-01-11T13:00:00Z"]])
    );
    assert_eq!(listed((&instance, &releasing), record).await, json!([]));
}

/// platform/entries#Time of their own in a room of others
#[tokio::test]
async fn an_invigilator_of_a_room_lists_no_additional_time_of_another_room() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let sari = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let by = (&instance, administrator.as_str());
    let record = &records(&instance, &administrator, 1).await[0];
    let (algebra, of_algebra) = enter(by, record, "Algebra", "Lab 2").await;
    let (physics, of_physics) = enter(by, record, "Physics", "Lab 3").await;
    let member = staff_member_id(&instance, "sari@example.org").await;
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            &administrator,
            &json!({ "assignments": [
                { "examination": algebra, "room": "Lab 2" },
                { "examination": physics, "room": "Lab 2" },
            ] }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    run(
        &instance,
        r#"UPDATE entries SET additional_seconds = '{ "P1": 600 }'"#,
    )
    .await;

    let entries = async |session: &str| -> Vec<Value> {
        let times = listed((&instance, session), record).await;
        let times = times.as_array().expect("the additional times").iter();
        times.map(|time| time["entry"].clone()).collect()
    };
    assert_eq!(
        entries(&administrator).await,
        [of_algebra.clone(), of_physics]
    );
    assert_eq!(entries(&sari).await, [of_algebra]);
}
