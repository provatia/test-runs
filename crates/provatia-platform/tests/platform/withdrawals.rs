//! Withdrawals and reinstatements after the close of an examination, whose
//! close a kernel is not asked for here: who asks for them, the reason they
//! give, and where it stands.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::entry_states::{Room, conflict};
use crate::instance::{Answer, SendChecked, wait_for_locks};

/// Why the entry of a [`Room`] is withdrawn.
const REASON: &str = "Another person in the recording of 09:14";

/// Closes the examination of `pool`.
async fn close(pool: &PgPool) {
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(pool)
        .await
        .expect("the close");
}

/// The answer to `action` on the entry of `room` with `session` and `body`.
async fn act(room: &Room, session: &str, action: &str, body: &Value) -> Answer {
    room.instance
        .with_session(Method::POST, &room.path(action), session)
        .json(body)
        .send_checked()
        .await
}

/// platform/examinations#Withdrawn by who held the examination
/// platform/examinations#Reason left out
/// platform/admission#Result withdrawn after the candidate read it
#[tokio::test]
async fn after_the_close_who_releases_results_withdraws_and_reinstates_with_a_reason() {
    let room = Room::new().await;
    let pool = &room.instance.database.pool;
    room.admitted(true).await;
    close(pool).await;
    // Who releases results is assigned to no room, and needs no assignment.
    sqlx::query("UPDATE entries SET room = 'Lab 1'")
        .execute(pool)
        .await
        .expect("a room");
    let releases = room
        .instance
        .staff_session(room.organization, "tuti@example.org", &[Role::Results])
        .await;
    let because = json!({ "reason": REASON });

    for (action, reason, left) in [
        ("withdrawal", REASON, "withdrawn"),
        ("reinstatement", "Identity confirmed on 14 May", "completed"),
    ] {
        let because = json!({ "reason": reason });
        let by_invigilator = act(&room, &room.session, action, &because).await;
        assert_eq!(by_invigilator.status(), StatusCode::FORBIDDEN);
        let problem: Value = by_invigilator.json();
        let needed = "the request needs the scope results:release";
        assert_eq!(problem["detail"], needed);

        let silent = room
            .instance
            .with_session(Method::POST, &room.path(action), &releases)
            .send_checked()
            .await;
        for unreasoned in [
            silent,
            act(&room, &releases, action, &json!({})).await,
            act(&room, &releases, action, &json!({ "reason": "" })).await,
            act(
                &room,
                &releases,
                action,
                &json!({ "reason": "x".repeat(501) }),
            )
            .await,
        ] {
            assert_eq!(unreasoned.status(), StatusCode::UNPROCESSABLE_ENTITY);
            let problem: Value = unreasoned.json();
            assert_eq!(problem["errors"][0]["field"], "/reason", "{problem}");
        }

        let made = act(&room, &releases, action, &because).await;
        assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
        assert_eq!(made.json::<Value>()["state"], left);
        if left == "withdrawn" {
            let refused = room.enter().await;
            assert_eq!(conflict(&refused), "entry_withdrawn");
            assert!(!refused.text().contains(REASON), "{}", refused.text());
        }
    }

    // Withdrawn again and asked for twice, it is recorded once more alone.
    act(&room, &releases, "withdrawal", &because).await;
    act(&room, &releases, "withdrawal", &because).await;
    let kept: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT event_type, reason FROM entry_withdrawals ORDER BY occurred_at")
            .fetch_all(pool)
            .await
            .expect("the withdrawals");
    let kept: Vec<(&str, Option<&str>)> = kept
        .iter()
        .map(|(kind, reason)| (kind.as_str(), reason.as_deref()))
        .collect();
    assert_eq!(
        kept,
        [
            ("entry.withdrawn", Some(REASON)),
            ("entry.reinstated", Some("Identity confirmed on 14 May")),
            ("entry.withdrawn", Some(REASON)),
        ]
    );
    let told: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM events WHERE strpos(events::text, $1) > 0)
              + (SELECT count(*) FROM audit_records WHERE strpos(audit_records::text, $1) > 0)",
    )
    .bind(REASON)
    .fetch_one(pool)
    .await
    .expect("the events and the audit trail");
    assert_eq!(told, 0, "the reason stands in an event or an audit record");
}

/// The invigilator's request has read the examination as published, and
/// waits for the close.
///
/// platform/examinations#Closed as the withdrawal arrives
#[tokio::test]
async fn a_withdrawal_the_close_overtakes_is_refused() {
    let room = Room::new().await;
    let pool = &room.instance.database.pool;
    let mut closing = pool.begin().await.expect("a transaction");
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(&mut *closing)
        .await
        .expect("the close");
    let commit = async {
        wait_for_locks(pool, 1).await;
        closing.commit().await.expect("the close");
    };

    let (refused, ()) = tokio::join!(room.act("withdrawal"), commit);

    assert_eq!(conflict(&refused), "examination_changed");
    let state: String = sqlx::query_scalar("SELECT state FROM entries")
        .fetch_one(pool)
        .await
        .expect("the entry");
    assert_eq!(state, "absent");
}
