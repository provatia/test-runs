//! The use of a tenant, as the operator reads it: the attempts that started in
//! a month, and the bytes stored now.

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::documents::{
    FRAGMENT_TYPE, ITEM_TYPE, TEMPLATE_TYPE, TEST_TYPE, half_credit, item, item_package, item_ref,
    moons, package, test, with_parts,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, OperatorClient, SCOPES, Tenant, TenantClient,
    attempt_uuid, kernel_month, rows_passed_over,
};

/// The shift of a database's clock by which it says `time`, an RFC 3339 time,
/// now.
fn shift_to(time: &str) -> String {
    let time = OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time");
    format!("{} s", (time - OffsetDateTime::now_utc()).whole_seconds())
}

/// A tenant of an installation where it is 15 December 2026.
async fn tenant_in_december() -> Tenant {
    let scopes = [SCOPES.as_slice(), &["events:read"]].concat();
    Tenant::with_clock_off(&scopes, &shift_to("2026-12-15T12:00:00Z")).await
}

/// What the operator reads of the use of `tenant` in `month`.
async fn usage(tenant: &Tenant, month: &str) -> Value {
    let path = format!("/v1/tenants/{}/usage?month={month}", tenant.client.tenant());
    let answer = tenant.operator().await.get(&path).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    answer.json()
}

/// The bytes `tenant` stores.
async fn stored_bytes(tenant: &Tenant) -> i64 {
    usage(tenant, "2026-12").await["stored_bytes"]
        .as_i64()
        .expect("a number of bytes")
}

/// kernel/access#Attempts on both sides of a month's end
#[tokio::test]
async fn the_attempts_of_a_month_are_those_started_in_it_previews_left_out() {
    let tenant = tenant_in_december().await;
    let client = &tenant.client;
    let delivery = client.deliver_planets().await.1;
    let mut attempts = Vec::new();
    for number in 1..=5 {
        let candidate = format!("candidate-{number}");
        attempts.push(client.start_attempt(&delivery, &candidate).await.0);
    }
    let preview = json!({ "candidate": "candidate-6", "preview": true });
    attempts.push(client.start_attempt_with(&delivery, &preview).await.0);
    // Only time dates a start, and a test waits for no month's end.
    for (attempt, started_at) in attempts.iter().zip([
        "2026-11-30T00:00:00Z",
        "2026-11-30T12:00:00Z",
        "2026-11-30T23:59:59.999999Z",
        "2026-12-01T00:00:00Z",
        "2026-12-01T12:00:00Z",
        "2026-11-30T12:00:00Z",
    ]) {
        sqlx::query(
            "UPDATE events SET occurred_at = $2::text::timestamptz WHERE resource_id = $1 AND type = 'attempt.started'",
        )
        .bind(attempt_uuid(attempt))
        .bind(started_at)
        .execute(&tenant.database())
        .await
        .expect("the start is dated");
    }

    let november = usage(&tenant, "2026-11").await;

    assert_eq!(
        november,
        json!({
            "month": "2026-11",
            "attempts_started": 3,
            "stored_bytes": stored_bytes(&tenant).await,
        })
    );
    assert_eq!(usage(&tenant, "2026-12").await["attempts_started"], 2);
    let arguments = ["tenant", "usage", "--tenant", client.tenant()];
    let printed = tenant
        .installation()
        .run(&[arguments.as_slice(), &["--month", "2026-11"]].concat());
    assert_eq!(
        serde_json::from_str::<Value>(&printed).expect("a JSON object is printed"),
        november
    );
}

/// kernel/access#Start sent three times
#[tokio::test]
async fn a_start_sent_three_times_is_one_attempt() {
    let tenant = tenant_in_december().await;
    let delivery = tenant.client.deliver_planets().await.1;
    for status in [StatusCode::CREATED, StatusCode::OK, StatusCode::OK] {
        let started = tenant
            .client
            .post_attempt(&delivery, CANDIDATE, Some("start-1"))
            .await;
        assert_eq!(started.status, status, "{}", started.text());
    }
    assert_eq!(usage(&tenant, "2026-12").await["attempts_started"], 1);
}

/// kernel/access#Recording in two packages
#[tokio::test]
async fn a_recording_in_two_packages_is_stored_once() {
    let tenant = tenant_in_december().await;
    assert_eq!(stored_bytes(&tenant).await, 0);
    let recording = "x".repeat(1_000_000);
    let mut others = 0;
    for title in ["Red planet", "Blue planet"] {
        let half = with_parts(
            &item("half", title, None),
            "../fragments/moons.xml",
            "../rptemplates/half-credit.xml",
        );
        let files = package(&[
            (
                TEST_TYPE,
                "test.xml".to_owned(),
                test("half", &item_ref("I1", "items/half.xml")),
            ),
            (ITEM_TYPE, "items/half.xml".to_owned(), half),
            (FRAGMENT_TYPE, "fragments/moons.xml".to_owned(), moons()),
            (
                TEMPLATE_TYPE,
                "rptemplates/half-credit.xml".to_owned(),
                half_credit(),
            ),
            (
                "webcontent",
                "media/recording.mp3".to_owned(),
                recording.clone(),
            ),
        ]);
        let imported = tenant.client.import(&files).await;
        assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
        others += files.iter().map(|(_, bytes)| bytes.len()).sum::<usize>() - recording.len();
    }
    assert_eq!(
        stored_bytes(&tenant).await,
        i64::try_from(recording.len() + others).expect("few bytes")
    );
}

/// Starts an attempt of `delivery`, a test of an upload, for `candidate`, who
/// uploads a file of `size` bytes and ends the attempt.
async fn upload_and_end(client: &TenantClient, delivery: &str, candidate: &str, size: usize) {
    let attempt = CandidateAttempt::start_through(client, delivery, candidate).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("mars.txt", "text/plain"),
            vec![b'x'; size],
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
}

/// kernel/access#Candidate with a file erased
#[tokio::test]
async fn an_erasure_and_a_deletion_leave_the_attempts_counted_and_lower_the_bytes() {
    let tenant = tenant_in_december().await;
    let client = &tenant.client;
    let uploads = item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#,
    );
    let planets = client.deliver_planets().await.1;
    let uploading = client.deliver(&uploads).await.1;
    let content = stored_bytes(&tenant).await;
    for candidate in [CANDIDATE, "candidate-2", "candidate-3"] {
        client.start_attempt(&planets, candidate).await;
    }
    upload_and_end(client, &uploading, CANDIDATE, 4_000_000).await;
    upload_and_end(client, &uploading, "candidate-2", 1_000).await;
    let used = |bytes: i64| json!({ "month": "2026-12", "attempts_started": 5, "stored_bytes": content + bytes });
    assert_eq!(usage(&tenant, "2026-12").await, used(4_001_000));

    let erased = client
        .post_json("/v1/erasures", &json!({ "candidate": CANDIDATE }), None)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    assert_eq!(client.removals(1).await.len(), 1);
    assert_eq!(usage(&tenant, "2026-12").await, used(1_000));

    let deleted = client.delete(&format!("/v1/deliveries/{uploading}")).await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    let removed = client
        .events("delivery.removed", |events| events.len() == 1)
        .await;
    assert_eq!(removed.len(), 1);
    assert_eq!(usage(&tenant, "2026-12").await, used(0));
}

/// kernel/access#Month that is too long ago
#[tokio::test]
async fn a_month_that_cannot_be_read_is_refused_naming_it() {
    let tenant = tenant_in_december().await;
    let operator = tenant.operator().await;
    let path = format!("/v1/tenants/{}/usage", tenant.client.tenant());
    for (query, detail) in [
        (
            "?month=2026-08",
            "began more than 89 days ago, so its events may be gone",
        ),
        ("?month=2027-01", "has not begun"),
        ("?month=2026-13", "must be a year and a month, as 2026-11"),
        (
            "?month=2026-11-01",
            "must be a year and a month, as 2026-11",
        ),
        ("", "is required"),
    ] {
        let refused = operator.get(&format!("{path}{query}")).await;
        assert_eq!(
            (refused.status, refused.code(), &refused.json()["errors"]),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!([{ "field": "month", "detail": detail }])
            ),
            "{query}"
        );
    }
    assert_eq!(usage(&tenant, "2026-11").await["attempts_started"], 0);
}

/// Events are kept for 90 days, so on the last day a month is read, the
/// events of its first instant are there.
#[tokio::test]
async fn a_month_is_read_until_its_first_day_lies_89_days_back() {
    for (now, is_read) in [
        ("2026-11-29T22:00:00Z", true),
        ("2026-11-30T01:00:00Z", false),
    ] {
        let installation = Installation::with_clock_off(&shift_to(now)).await;
        let tenant = installation.create_tenant(&DatabaseName::main());
        let arguments = ["tenant", "usage", "--tenant", &tenant, "--month", "2026-09"];
        if is_read {
            installation.run(&arguments);
        } else {
            let refusal = installation.run_refused(&arguments);
            assert!(refusal.contains("89 days ago"), "{refusal}");
        }
    }
}

#[tokio::test]
async fn the_use_of_an_unknown_tenant_is_not_found() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let refused = OperatorClient::new(server.url())
        .await
        .get(&format!(
            "/v1/tenants/{}/usage?month=2026-11",
            TenantId::generate()
        ))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// The tenant's other events, however many, are not read.
#[tokio::test]
async fn the_use_of_a_month_reads_no_event_but_its_starts() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let database = tenant.database();
    let id: TenantId = tenant.client.tenant().parse().expect("a tenant identifier");
    // The API would take longer than a test may to record as many.
    sqlx::query(
        "INSERT INTO events (tenant_id, type, occurred_at, actor, resource_type, resource_id, state, preview)
         SELECT $1, type, now() - age, 'kernel', 'attempt', gen_random_uuid(), '{}', preview
         FROM (VALUES ('attempt.started', interval '40 days', false),
                      ('attempt.started', interval '0 days', true),
                      ('attempt.completed', interval '0 days', false)) AS other (type, age, preview),
              generate_series(1, 1000)",
    )
    .bind(id.uuid())
    .execute(&database)
    .await
    .expect("the events are recorded");
    sqlx::query("ANALYZE events")
        .execute(&database)
        .await
        .expect("the statistics are gathered");
    let month = kernel_month(&database).await;
    let (read, statements) = tenant.statements_of(usage(&tenant, &month)).await;
    assert_eq!(read["attempts_started"], 0);
    let passed = rows_passed_over(&statements, 0);
    assert!(passed.is_empty(), "{}", passed.join("\n\n"));
}
