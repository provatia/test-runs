//! Calls to CAT engines that an instance claimed and did not finish.

use std::time::Duration;

use provatia_test_cat_engine::{Operation, Received, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::support::adaptive::{
    AdaptiveSection, CatKernel, adaptive_attempt, adaptive_delivery, adaptive_section,
    adaptive_tenant, answer_and_move, delivery_request, engine_credentials, imported_test,
    presented, stages_received,
};
use crate::support::{CANDIDATE, attempt_uuid, intervene, poll, server_process};

/// Ends the claim on the call the attempt `attempt` awaits, in `database`,
/// once `engine` has received the call's `count`th request for `operation`,
/// whose answer it holds, as the end of its lease would when its instance
/// stopped; another worker then claims the call.
async fn end_claim(
    (database, attempt): (&PgPool, &str),
    (engine, operation, count): (&TestCatEngine, Operation, usize),
) {
    assert_eq!(engine.received_until(operation, count).await.len(), count);
    let ended = sqlx::query(
        "UPDATE cat_engine_calls SET claimed_until = $2
         WHERE attempt_id = $1 AND claimed_until IS NOT NULL",
    )
    .bind(attempt_uuid(attempt))
    .bind(OffsetDateTime::now_utc())
    .execute(database)
    .await
    .expect("the claim is ended")
    .rows_affected();
    assert_eq!(ended, 1, "a worker holds the call it sent");
}

/// The engine session the attempt `attempt` holds in its one adaptive
/// section, in `database`, once it holds one other than `other`.
async fn held_session(database: &PgPool, attempt: &str, other: Option<&str>) -> Option<String> {
    poll(
        async || {
            sqlx::query_scalar::<_, String>(
                "SELECT engine_session FROM attempt_engine_sessions WHERE attempt_id = $1",
            )
            .bind(attempt_uuid(attempt))
            .fetch_optional(database)
            .await
            .expect("the engine session is read")
        },
        |held| held.is_some() && held.as_deref() != other,
    )
    .await
}

/// Each claim takes one call, however many are due, so that a worker
/// leaves to the others the calls it is not sending. The statistics of the
/// queue, gathered while it held one call, lead PostgreSQL to join the
/// queue with the call a claim selects by selecting that call again for
/// each call of the queue.
#[tokio::test]
async fn a_claim_takes_one_call_however_many_are_due() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let database = tenant.database();
    let url = engine.url().as_str();
    let pools = [["Q1", "Q2"], ["R1", "R2"], ["S1", "S2"], ["T1", "T2"]];
    let identifiers = ["A1", "A2", "A3", "A4"];
    let sections: Vec<AdaptiveSection<'_>> = identifiers
        .iter()
        .zip(&pools)
        .map(|(identifier, pool)| adaptive_section(identifier, url, pool))
        .collect();
    adaptive_delivery(&tenant.client, &[&engine], &sections).await;
    for (index, section) in identifiers.iter().enumerate() {
        // End Section of the section, held, as by an instance that stopped
        // while it held it, until after the moment of the claim below, so
        // that no worker of the running kernel claims it first.
        sqlx::query(
            "INSERT INTO cat_engine_calls (tenant_id, call_id, operation, delivery_id, engine,
                                           credentials, engine_section, due_at, claimed_until)
             SELECT section.tenant_id, $2, 'end_section', section.delivery_id, section.engine,
                    engine.credentials, section.engine_section, $3, $3 + interval '1 hour'
             FROM adaptive_sections AS section
             JOIN delivery_cat_engines AS engine USING (tenant_id, delivery_id, engine)
             WHERE section.section = $1",
        )
        .bind(section)
        .bind(Uuid::now_v7())
        .bind(OffsetDateTime::now_utc())
        .execute(&database)
        .await
        .expect("the call is queued");
        if index == 0 {
            sqlx::query("ANALYZE cat_engine_calls")
                .execute(&database)
                .await
                .expect("the queue's statistics are gathered");
        }
    }
    let claimed: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM provatia_claim_cat_engine_calls(
                  $1 + interval '2 hours', interval '60 seconds', array_fill('another'::text, ARRAY[63]))",
    )
    .bind(OffsetDateTime::now_utc())
    .fetch_one(&database)
    .await
    .expect("a call is claimed");
    assert_eq!(claimed, 1);
}

/// The instance that creates a delivery is killed once the engine has
/// created the section, while it reads the section's item pool: nothing lets
/// go of its claim on the End Section, which ends with its lease.
///
/// kernel/adaptive-delivery#Stop between Create Section and the delivery
#[tokio::test]
async fn a_section_whose_delivery_was_never_stored_is_ended_by_another_instance() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::GetSection);
    let mut kernel = CatKernel::start().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let test = imported_test(&kernel.client, &sections).await;
    let credentials = engine_credentials(engine.url().as_str(), &engine);
    let creation = kernel
        .client
        .request(Method::POST, "/v1/deliveries")
        .json(&delivery_request(&test, &[credentials]));
    let creating = tokio::spawn(creation.send());
    assert_eq!(
        engine.received_until(Operation::GetSection, 1).await.len(),
        1
    );

    kernel.fail_over().await;
    let answer = creating.await.expect("the request ends");
    assert!(answer.is_err(), "the instance is gone: {answer:?}");
    assert_eq!(engine.received_for(Operation::EndSection).len(), 0);
    // Only time ends the claim of the instance that failed over, and a test
    // waits for no fixed time.
    let ended = sqlx::query("UPDATE cat_engine_calls SET claimed_until = $1")
        .bind(OffsetDateTime::now_utc())
        .execute(&kernel.database())
        .await
        .expect("the lease ends");
    assert_eq!(ended.rows_affected(), 1);

    let ending = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ending[0].status, StatusCode::NO_CONTENT);
    let listed = kernel.client.get("/v1/deliveries").await;
    assert_eq!(
        (listed.status, listed.json()["data"].clone()),
        (StatusCode::OK, json!([]))
    );
}

/// kernel/adaptive-delivery#Stop after Create Session
#[tokio::test]
async fn a_create_session_repeated_after_a_stop_leaves_the_first_session_to_end_section() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::CreateSession);
    let mut kernel = CatKernel::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let delivery = adaptive_delivery(&kernel.client, &[&engine], &sections).await;
    let (attempt, _) = kernel
        .client
        .start_attempt_with(&delivery, &json!({ "candidate": CANDIDATE }))
        .await;
    let database = kernel.database();
    assert_eq!(
        engine
            .received_until(Operation::CreateSession, 1)
            .await
            .len(),
        1
    );
    let first = engine.running_sessions();
    assert_eq!(first.len(), 1, "the engine created the first session");
    // The instance stops while the engine holds its answer, which its
    // worker never reads: it releases the call once its grace period ends,
    // and the other instance sends it again. The engine answers the call
    // sent again, which may reach it before the first instance exits, and
    // still holds the first answer.
    engine.clear(Operation::CreateSession);
    kernel.replace().await;

    let held = held_session(&database, &attempt, None)
        .await
        .expect("the attempt holds an engine session");
    assert_ne!(Some(&held), first.first(), "the second session");
    assert_eq!(engine.received_for(Operation::CreateSession).len(), 2);
    let terminated = intervene(&kernel.client, &attempt, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    let closed = kernel.client.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
    // Ending the session and ending the section are calls of their own,
    // sent in no set order.
    let sessions_ended: Vec<Option<String>> = engine
        .received_until(Operation::EndSession, 1)
        .await
        .into_iter()
        .map(|request| request.session)
        .collect();
    assert_eq!(
        sessions_ended,
        [Some(held)],
        "the kernel names only the session it holds"
    );
    assert_eq!(
        engine.running_sessions(),
        Vec::<String>::new(),
        "End Section ended the first session"
    );
    engine.release(Operation::CreateSession);
}

/// An answer changes nothing while another claim holds its call, whose own
/// answer gives the stage: were both taken, the second would stand for the
/// stage after it.
#[tokio::test]
async fn an_answer_that_comes_while_another_claim_holds_the_call_gives_no_stage() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::CreateSession);
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    let database = attempt.tenant.database();
    engine.received_until(Operation::CreateSession, 1).await;
    engine.clear(Operation::CreateSession);
    let claim_until = async |later: Duration| {
        sqlx::query("UPDATE cat_engine_calls SET claimed_until = $1 WHERE attempt_id = $2")
            .bind(OffsetDateTime::now_utc() + later)
            .bind(attempt_uuid(&attempt.id))
            .execute(&database)
            .await
            .expect("the claim is another's");
    };
    claim_until(Duration::from_hours(1)).await;
    engine.release(Operation::CreateSession);
    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "the session it created is not used");
    assert_eq!(attempt.follow(None, 0).await["awaiting_stage"], true);

    claim_until(Duration::ZERO).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
}

/// kernel/adaptive-delivery#Claim lost while Create Session is in flight
#[tokio::test]
async fn a_create_session_answered_after_its_claim_was_lost_ends_the_session_it_created() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::CreateSession);
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    let database = attempt.tenant.database();
    engine.received_until(Operation::CreateSession, 1).await;
    engine.clear(Operation::CreateSession);
    end_claim(
        (&database, &attempt.id),
        (&engine, Operation::CreateSession, 1),
    )
    .await;

    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let held = held_session(&database, &attempt.id, None).await;
    assert_eq!(engine.received_for(Operation::CreateSession).len(), 2);
    engine.release(Operation::CreateSession);
    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_ne!(
        ended[0].session, held,
        "the session the attempt holds stays"
    );
    assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
    assert_eq!(
        engine.running_sessions(),
        held.into_iter().collect::<Vec<_>>(),
        "the attempt continues with the second session"
    );
}

/// kernel/adaptive-delivery#Stop after Submit Results
#[tokio::test]
async fn a_submit_results_repeated_after_a_stop_sends_the_same_results_and_presents_the_stage_once()
{
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    engine.hold(Operation::SubmitResults);
    answer_and_move(&attempt, "Q1").await;
    let database = attempt.tenant.database();
    engine.received_until(Operation::SubmitResults, 1).await;
    engine.clear(Operation::SubmitResults);
    end_claim(
        (&database, &attempt.id),
        (&engine, Operation::SubmitResults, 1),
    )
    .await;

    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let submitted = engine.received_until(Operation::SubmitResults, 2).await;
    assert_eq!(submitted.len(), 2, "{submitted:?}");
    assert_eq!(
        (&submitted[1].session, &submitted[1].body),
        (&submitted[0].session, &submitted[0].body),
        "the same session state and item results"
    );
    // The first worker's answer finds the attempt locked by the test, so
    // the test sees it read the attempt, and then end its transaction.
    let mut lock = database.begin().await.expect("a transaction");
    let holder = server_process(&mut lock).await;
    sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(&attempt.id))
        .execute(&mut *lock)
        .await
        .expect("the attempt is locked");
    engine.release(Operation::SubmitResults);
    let ended = std::sync::atomic::AtomicBool::new(false);
    let worker = crate::support::waiting_for(&database, holder, &ended)
        .await
        .expect("the first worker waits for the attempt");
    lock.commit().await.expect("the lock is released");
    let finished = poll(
        async || {
            sqlx::query_scalar::<_, bool>(
                "SELECT coalesce((SELECT state = 'idle' FROM pg_stat_activity WHERE pid = $1), true)",
            )
            .bind(worker)
            .fetch_one(&database)
            .await
            .expect("the worker's backend is read")
        },
        |idle| *idle,
    )
    .await;
    assert!(finished, "the first worker ends its transaction");
    assert_eq!(
        stages_received(&attempt).await,
        [json!("S1"), json!("S1")],
        "the stage once"
    );
    assert_eq!(answer_and_move(&attempt, "Q2").await["position"], "Q3");
    assert_eq!(
        engine.received_for(Operation::EndSession),
        Vec::<Received>::new()
    );
}
