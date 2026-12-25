//! What an instance does while the clock of its database is off its
//! own, as when the two run on computers that keep different time.

use std::net::TcpListener;
use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::admission;
use provatia_platform::database::organization_transaction;
use provatia_platform::expiry;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Instance, PlatformDatabase, SendChecked};
use crate::support::{KERNEL, published_on};

/// How far the database's clock is off the instance's.
const SHIFTS: [&str; 2] = ["60 s", "-60 s"];

/// platform/invigilation#Incident recorded by an invigilator
#[tokio::test]
async fn an_incident_that_states_no_time_names_the_attempt_open_as_it_is_recorded() {
    for shift in SHIFTS {
        let database = PlatformDatabase::create_with_clock_off(shift).await;
        let (instance, organization, examination, entries) =
            published_on(Instance::on(database, KERNEL).await, 1).await;
        let session = instance
            .staff_session(organization, "rina@example.org", &[Role::Invigilator])
            .await;
        // An attempt is made in a kernel, which this suite runs without.
        sqlx::raw_sql(
            "UPDATE entries SET state = 'admitted', attempt_id = 'att_01m92pkxv0e2gsdxbq5m1vj0hw';
             INSERT INTO entry_attempts
                 (organization_id, attempt_id, entry_id, started_at, admitted_at, completed_at)
             SELECT organization_id, 'att_01m92pkxq2ebc9va3d6mefk9v4', entry_id,
                    now() - interval '1 hour', now() - interval '1 hour', now() - interval '30 s'
             FROM entries;
             INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
             SELECT organization_id, attempt_id, entry_id, now() FROM entries",
        )
        .execute(&instance.database.pool)
        .await
        .expect("the attempts are recorded");
        let path = format!(
            "/v1/examinations/{examination}/entries/{}/incidents",
            entries[0].0
        );

        let recorded = instance
            .with_session(Method::POST, &path, &session)
            .json(&json!({ "text": "Nosebleed" }))
            .send_checked()
            .await;

        assert_eq!(recorded.status(), StatusCode::CREATED, "{shift}");
        let recorded: Value = recorded.json();
        assert_eq!(
            recorded["attempt"], "att_01m92pkxv0e2gsdxbq5m1vj0hw",
            "{shift}"
        );
        assert_eq!(recorded["occurred_at"], recorded["recorded_at"], "{shift}");
    }
}

/// platform/operations#Old events deleted
#[tokio::test]
async fn an_event_is_kept_90_days_by_the_clock_that_gave_its_time() {
    // The instance runs a day ahead of its database.
    let database = PlatformDatabase::create_with_clock_off("-1 day").await;
    let organization = database.store_organization("Northfield").await;
    // An event is deleted after 90 days, longer than a test may wait.
    sqlx::query(
        "INSERT INTO events (organization_id, type, occurred_at, actor, resource, state)
         SELECT organization_id, 'candidate.created', now() - interval '89 days 12 hours',
                'operator', 'cnd_1', '{}'
         FROM organizations",
    )
    .execute(&database.pool)
    .await
    .expect("the event is recorded");

    expiry::delete_expired(&database.pool, organization)
        .await
        .expect("the expired records are deleted");

    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(&database.pool)
        .await
        .expect("the events are counted");
    assert_eq!(kept, 1);
}

/// platform/examinations#Change during the start
#[tokio::test]
async fn a_start_holds_the_additional_seconds_while_the_kernel_is_asked() {
    for shift in SHIFTS {
        // The system accepts connections into the listener's backlog, so the
        // start is sent and never answered.
        let silent = TcpListener::bind("127.0.0.1:0").expect("a port");
        let kernel = format!("http://{}", silent.local_addr().expect("an address"));
        let database = PlatformDatabase::create_with_clock_off(shift).await;
        let (instance, organization, examination, entries) =
            published_on(Instance::on(database, &kernel).await, 1).await;
        let (entry, access_code) = &entries[0];
        let session = instance
            .staff_session(organization, "rina@example.org", &[Role::Administrator])
            .await;
        let entered = instance
            .request(Method::POST, "/v1/entry")
            .json(&json!({ "access_code": access_code }))
            .send_checked()
            .await;
        let entered: Value = entered.json();
        let entry_token = entered["entry_token"].as_str().expect("an entry token");
        let mut transaction = organization_transaction(&instance.database.pool, organization)
            .await
            .expect("a transaction of the organisation");
        admission::admit(&mut transaction, &[*entry])
            .await
            .expect("the entry is admitted");
        // A kernel holds the units of time of the test, and would name them.
        sqlx::query("UPDATE entries SET additional_seconds = '{\"P1\": 1800}'")
            .execute(&mut *transaction)
            .await
            .expect("the entry has additional time");
        transaction.commit().await.expect("the entry is changed");
        let path = format!("/v1/examinations/{examination}/entries/{entry}");
        let change = async {
            while !is_held(&instance).await {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            instance
                .patch(
                    &path,
                    &session,
                    &json!({ "additional_seconds": { "P1": 600 } }),
                )
                .await
        };
        let start = instance
            .request(Method::POST, "/v1/entry/attempts")
            .header(AUTHORIZATION, format!("Bearer {entry_token}"))
            .send_checked();

        let changed = tokio::select! {
            answered = start => panic!("the kernel is asked still: {}", answered.text()),
            changed = change => changed,
        };

        assert_eq!(changed.status(), StatusCode::CONFLICT, "{shift}");
        assert_eq!(
            changed.json::<Value>()["code"],
            "attempt_started",
            "{shift}"
        );
    }
}

/// Whether a start holds the additional seconds of the entry of `instance`,
/// by whichever clock.
async fn is_held(instance: &Instance) -> bool {
    sqlx::query_scalar("SELECT starting_until IS NOT NULL FROM entries")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the entry is read")
}
