//! Ending the sessions and sections of CAT engines once attempts and deliveries
//! end.

use std::time::Duration;

use provatia_test_cat_engine::{Injection, Operation, Received, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::adaptive::{
    CatKernel, adaptive_attempt, adaptive_delivery, adaptive_section, adaptive_tenant,
    answer_and_move, delivery_request, due_now, engine_credentials, imported_test, presented,
    queued_end_sessions, two_stages,
};
use crate::support::{CANDIDATE, end_now, intervene, poll};

/// The ending call of `database`, once it has failed `failures` times in a
/// row: how many times it has, and how long after its first failure it is due.
async fn failed_ending(database: &PgPool, failures: i32) -> (i32, Option<time::Duration>) {
    let (failed, first_failed, due) = poll(
        async || {
            sqlx::query_as::<_, (i32, Option<OffsetDateTime>, OffsetDateTime)>(
                "SELECT failures, first_failed_at, due_at FROM cat_engine_calls
                 WHERE attempt_id IS NULL",
            )
            .fetch_optional(database)
            .await
            .expect("the call is read")
            .unwrap_or((0, None, OffsetDateTime::UNIX_EPOCH))
        },
        |(failed, ..)| *failed >= failures,
    )
    .await;
    (failed, first_failed.map(|first| due - first))
}

/// The number of rows of `table`, a table of the kernel's, in `database`,
/// once `ready` holds for it.
async fn row_count(database: &PgPool, table: &'static str, ready: impl Fn(&i64) -> bool) -> i64 {
    poll(
        async || {
            // The table's name is one of the kernel's, never a value.
            let count = sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
            sqlx::query_scalar::<_, i64>(count)
                .fetch_one(database)
                .await
                .expect("the rows are counted")
        },
        ready,
    )
    .await
}

/// The test of interpretation INT-070 of the conformance suite.
/// kernel/adaptive-delivery#Section ended by the engine
#[tokio::test]
async fn a_section_the_engine_ends_has_no_end_session_as_the_attempt_moves_on() {
    let ending = TestCatEngine::start().await;
    let next = TestCatEngine::start().await;
    let (first, second) = (["Q1", "Q2"], ["R1", "R2"]);
    let mut one_stage = adaptive_section("S1", ending.url().as_str(), &first);
    one_stage.settings = Some(SectionSettings {
        pool: vec!["Q1".to_owned(), "Q2".to_owned()],
        stages: vec![vec!["Q1".to_owned()]],
        outcomes: Vec::new(),
        ..two_stages(&first)
    });
    let sections = [
        one_stage,
        adaptive_section("S2", next.url().as_str(), &second),
    ];
    let attempt = adaptive_attempt(&[&ending, &next], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;

    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "R1");
    // End Session would have been queued with the stage that ended the
    // section, which the attempt took before it presented R1.
    assert_eq!(queued_end_sessions(&attempt.tenant.database()).await, 0);
    assert_eq!(
        ending.received_for(Operation::EndSession),
        Vec::<Received>::new(),
        "no request names the session the engine ended"
    );
    assert_eq!(attempt.follow(None, 0).await["state"], "in_progress");
}

/// kernel/adaptive-delivery#Attempt terminated inside a section
///
/// It is ended too where the stored position is none of the test's, so that
/// the kernel cannot tell from the attempt which section it is in.
#[tokio::test]
async fn an_attempt_terminated_inside_a_section_has_its_engine_session_ended() {
    for is_position_lost in [false, true] {
        let engine = TestCatEngine::start().await;
        let pool = ["Q1", "Q2", "Q3"];
        let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
        let attempt = adaptive_attempt(&[&engine], &sections, None).await;
        assert_eq!(presented(&attempt, None).await["position"], "Q1");
        if is_position_lost {
            sqlx::query(
                "UPDATE attempts
                 SET test_session = jsonb_set(test_session, '{state,position}', '9')",
            )
            .execute(&attempt.tenant.database())
            .await
            .expect("the position is changed");
            let refused = attempt.item().await;
            assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
        }
        let terminated = intervene(&attempt.tenant.client, &attempt.id, "termination", None).await;
        assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());

        let ended = engine.received_until(Operation::EndSession, 1).await;
        assert_eq!(ended.len(), 1, "{ended:?}");
        assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
        assert!(ended[0].session.is_some());
    }
}

/// An erasure of a candidate whose attempt is inside an adaptive section
/// ends the attempt's engine session.
#[tokio::test]
async fn erasing_a_candidate_inside_a_section_ends_the_engine_session() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let erased = attempt
        .tenant
        .client
        .post_json("/v1/erasures", &json!({ "candidate": CANDIDATE }), None)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());

    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
}

/// kernel/adaptive-delivery#Delivery closed
#[tokio::test]
async fn a_closed_delivery_ends_its_sections_once_its_last_open_attempt_completes() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    assert_eq!(
        row_count(&attempt.tenant.database(), "cat_engine_calls", |_| true).await,
        0,
        "no End Section while an attempt is open"
    );
    assert_eq!(
        engine.received_for(Operation::EndSection),
        Vec::<Received>::new()
    );
    let terminated = intervene(client, &attempt.id, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());

    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    let created = engine.received_for(Operation::GetSection);
    assert_eq!(
        (&ended[0].section, ended[0].status),
        (&created[0].section, StatusCode::NO_CONTENT),
        "the section the delivery created"
    );
}

#[tokio::test]
async fn a_delivery_without_an_open_attempt_ends_its_sections_at_its_end() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2"];
    let tenant = adaptive_tenant().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&tenant.client, &[&engine], &sections).await;
    let ends_at = (OffsetDateTime::now_utc() + Duration::from_hours(1))
        .format(&Rfc3339)
        .expect("a time is written as RFC 3339");
    let changed = tenant
        .client
        .merge_patch(
            &format!("/v1/deliveries/{delivery}"),
            &json!({ "ends_at": ends_at }),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    end_now(&tenant.database(), &delivery).await;
    assert_eq!(
        engine.received_until(Operation::EndSection, 1).await.len(),
        1
    );
}

/// kernel/adaptive-delivery#Delivery deleted without being closed
#[tokio::test]
async fn a_delivery_deleted_without_being_closed_ends_its_sections() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2"];
    let tenant = adaptive_tenant().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&tenant.client, &[&engine], &sections).await;
    let deleted = tenant
        .client
        .delete(&format!("/v1/deliveries/{delivery}"))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());

    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
}

/// The test of interpretation INT-070 of the conformance suite.
#[tokio::test]
async fn an_ending_call_for_what_the_engine_no_longer_knows_is_sent_once() {
    let engine = TestCatEngine::start().await;
    let endings = [Operation::EndSession, Operation::EndSection];
    for ending in endings {
        engine.inject(ending, [Injection::Status(StatusCode::NOT_FOUND)]);
    }
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let client = &attempt.tenant.client;
    let terminated = intervene(client, &attempt.id, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());

    let queued = row_count(&attempt.tenant.database(), "cat_engine_calls", |calls| {
        *calls == 0
    })
    .await;
    assert_eq!(queued, 0);
    for ending in endings {
        assert_eq!(engine.received_for(ending).len(), 1, "{ending:?}");
    }
}

/// kernel/adaptive-delivery#Closed delivery deleted
#[tokio::test]
async fn a_closed_delivery_deleted_ends_its_sections_once() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2"];
    let tenant = adaptive_tenant().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&tenant.client, &[&engine], &sections).await;
    let closed = tenant.client.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    assert_eq!(
        engine.received_until(Operation::EndSection, 1).await.len(),
        1
    );
    let deleted = tenant
        .client
        .delete(&format!("/v1/deliveries/{delivery}"))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());

    let database = tenant.database();
    assert_eq!(
        row_count(&database, "adaptive_sections", |count| *count == 0).await,
        0
    );
    assert_eq!(
        row_count(&database, "cat_engine_calls", |count| *count == 0).await,
        0
    );
    assert_eq!(engine.received_for(Operation::EndSection).len(), 1);
}

/// kernel/adaptive-delivery#Delivery refused after its section was created
#[tokio::test]
async fn a_delivery_refused_after_its_first_section_was_created_ends_that_section() {
    let accepting = TestCatEngine::start().await;
    let refusing = TestCatEngine::start().await;
    refusing.inject_always(
        Operation::CreateSection,
        Injection::Status(StatusCode::INTERNAL_SERVER_ERROR),
    );
    let (first, second) = (["Q1", "Q2"], ["R1", "R2"]);
    let sections = [
        adaptive_section("S1", accepting.url().as_str(), &first),
        adaptive_section("S2", refusing.url().as_str(), &second),
    ];
    let tenant = adaptive_tenant().await;
    let test = imported_test(&tenant.client, &sections).await;
    let credentials = [
        engine_credentials(accepting.url().as_str(), &accepting),
        engine_credentials(refusing.url().as_str(), &refusing),
    ];
    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &delivery_request(&test, &credentials),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed"))
    );

    let ended = accepting.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    let created = accepting.received_for(Operation::GetSection);
    assert_eq!(
        (&ended[0].section, ended[0].status),
        (&created[0].section, StatusCode::NO_CONTENT)
    );
    assert_eq!(
        refusing.received_for(Operation::EndSection),
        Vec::<Received>::new()
    );
    assert_eq!(
        tenant.client.get("/v1/deliveries").await.json()["data"],
        json!([])
    );
}

/// kernel/adaptive-delivery#Engine that refuses End Section
#[tokio::test]
async fn an_end_section_refused_for_the_retry_period_is_given_up_and_logged() {
    let engine = TestCatEngine::start().await;
    engine.inject_always(
        Operation::EndSection,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    // Each call is answered once released, so no failure follows another
    // before the test reads it.
    engine.hold(Operation::EndSection);
    let mut kernel = CatKernel::start().await;
    let pool = ["Q1", "Q2"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&kernel.client, &[&engine], &sections).await;
    let closed = kernel.client.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let database = kernel.database();
    for failures in 1..=7 {
        let count = usize::try_from(failures).expect("a count");
        assert_eq!(
            engine
                .received_until(Operation::EndSection, count)
                .await
                .len(),
            count
        );
        engine.release(Operation::EndSection);
        let (failed, wait) = failed_ending(&database, failures).await;
        assert_eq!(failed, failures);
        if failures == 1 {
            assert_eq!(wait, Some(time::Duration::SECOND));
        }
        due_now(&database).await;
    }
    // The first failure was 10 minutes ago, as the clock would have it.
    sqlx::query(
        "UPDATE cat_engine_calls
         SET first_failed_at = $1 - interval '10 minutes', due_at = $1",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(&database)
    .await
    .expect("the call is moved back");
    assert_eq!(
        engine.received_until(Operation::EndSection, 8).await.len(),
        8
    );
    engine.release(Operation::EndSection);

    assert_eq!(
        row_count(&database, "cat_engine_calls", |count| *count == 0).await,
        0,
        "the call is given up"
    );
    let records = kernel.stop().await;
    assert_eq!(
        engine.received_for(Operation::EndSection).len(),
        8,
        "none is sent after the retry period"
    );
    let errors: Vec<&Value> = records
        .iter()
        .filter(|record| record["level"] == "error")
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        (&errors[0]["engine"], &errors[0]["call"]),
        (&json!(engine.url().as_str()), &json!("End Section"))
    );
}

/// kernel/adaptive-delivery#End Session failing once
#[tokio::test]
async fn an_end_session_failing_once_is_sent_again_and_nothing_is_logged_as_an_error() {
    let engine = TestCatEngine::start().await;
    engine.inject(
        Operation::EndSession,
        [Injection::Status(StatusCode::SERVICE_UNAVAILABLE)],
    );
    engine.hold(Operation::EndSession);
    let mut kernel = CatKernel::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&kernel.client, &[&engine], &sections).await;
    let (attempt, _) = kernel
        .client
        .start_attempt_with(&delivery, &json!({ "candidate": CANDIDATE }))
        .await;
    let database = kernel.database();
    row_count(&database, "attempt_engine_sessions", |count| *count == 1).await;
    let terminated = intervene(&kernel.client, &attempt, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    assert_eq!(terminated.json()["state"], "completed");

    engine.received_until(Operation::EndSession, 1).await;
    engine.release(Operation::EndSession);
    let failed = failed_ending(&database, 1).await;
    assert_eq!(failed, (1, Some(time::Duration::SECOND)));
    engine.release(Operation::EndSession);
    let ended = engine.received_until(Operation::EndSession, 2).await;
    let statuses: Vec<StatusCode> = ended.iter().map(|request| request.status).collect();
    assert_eq!(
        statuses,
        [StatusCode::SERVICE_UNAVAILABLE, StatusCode::NO_CONTENT]
    );
    assert_eq!(
        row_count(&database, "cat_engine_calls", |count| *count == 0).await,
        0
    );
    let records = kernel.stop().await;
    let errors: Vec<&Value> = records
        .iter()
        .filter(|record| record["level"] == "error")
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(
        records.iter().any(|record| record["level"] == "warning"
            && record["variable"] == "PROVATIA_ALLOW_INSECURE_CAT_ENGINES"),
        "the kernel warns that it calls insecure addresses"
    );
}
