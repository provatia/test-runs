//! Start codes: a coordinator releases an examination's start code from 30
//! minutes before its opening until its close, an invigilator reads it,
//! and the code changes every period counted from the release.

use provatia_platform::access::Role;
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_service_testing::database_now;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Answer, Instance, SendChecked, sealing_key, wait_for_locks};
use crate::support::{KERNEL, audit_trail, published_entries};

/// A published examination open now, of 2 entries, whose start code
/// changes every 15 minutes, with a coordinator and an invigilator.
struct Released {
    instance: Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    coordinator: String,
    invigilator: String,
    codes: Vec<String>,
}

impl Released {
    async fn open() -> Self {
        let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
        // The examination is stored without the API, whose publication asks a
        // kernel, which this suite runs without.
        sqlx::query("UPDATE examinations SET start_code_minutes = 15")
            .execute(&instance.database.pool)
            .await
            .expect("the start code stated");
        let coordinator = instance
            .staff_session(organization, "dewi@example.org", &[Role::Coordinator])
            .await;
        let invigilator = instance
            .staff_session(organization, "sari@example.org", &[Role::Invigilator])
            .await;
        Self {
            instance,
            organization,
            examination,
            coordinator,
            invigilator,
            codes: entries.into_iter().map(|(_, code)| code).collect(),
        }
    }

    /// The answer to `method` on the start code with `session`.
    async fn start_code(&self, method: Method, session: &str) -> Answer {
        self.instance
            .with_session(
                method,
                &format!("/v1/examinations/{}/start-code", self.examination),
                session,
            )
            .send_checked()
            .await
    }

    /// Moves the examination's times, and the release, `by` earlier, as
    /// that time passing would, which no test may wait for.
    async fn pass(&self, by: time::Duration) {
        for statement in [
            "UPDATE examinations
             SET opens_at = opens_at - make_interval(secs => $1),
                 closes_at = closes_at - make_interval(secs => $1)",
            "UPDATE start_codes SET released_at = released_at - make_interval(secs => $1)",
        ] {
            sqlx::query(statement)
                .bind(by.as_seconds_f64())
                .execute(&self.instance.database.pool)
                .await
                .expect("the times moved");
        }
    }
}

/// The time `value` writes.
fn time_of(value: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(value.as_str().expect("a time"), &Rfc3339).expect("an RFC 3339 time")
}

/// platform/access#Start code released by an invigilator
/// platform/admission#Code read before its release
/// platform/admission#Code released before the examination
/// platform/access#Write scope of coordination
#[tokio::test]
async fn a_coordinator_releases_a_code_of_6_symbols_that_an_invigilator_reads_as_it_changes() {
    let released = Released::open().await;

    let before = released
        .start_code(Method::GET, &released.invigilator)
        .await;
    let by_invigilator = released
        .start_code(Method::POST, &released.invigilator)
        .await;
    let first = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    let again = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    let read = released
        .start_code(Method::GET, &released.invigilator)
        .await;

    assert_eq!(before.status(), StatusCode::CONFLICT);
    assert_eq!(before.json::<Value>()["code"], "start_code_not_released");
    assert_eq!(by_invigilator.status(), StatusCode::FORBIDDEN);
    let refused: Value = by_invigilator.json();
    assert_eq!(refused["code"], "missing_scope");
    assert!(
        refused["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("coordination:write")),
        "{refused}"
    );
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let first: Value = first.json();
    let code = first["code"].as_str().expect("a code");
    assert_eq!(code.len(), 6);
    assert!(
        code.bytes()
            .all(|symbol| b"0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(&symbol))
    );
    let changes_at = time_of(&first["changes_at"]);
    let now = database_now(&released.instance.database.pool).await;
    assert!(
        changes_at > now + time::Duration::minutes(14)
            && changes_at <= now + time::Duration::minutes(15)
    );
    assert_eq!(again.json::<Value>(), first);
    assert_eq!(read.json::<Value>(), first);
    let recorded: Vec<_> = audit_trail(&released.instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "examination.release_start_code")
        .collect();
    assert_eq!(
        recorded,
        [(
            "staff_member".to_owned(),
            "examination.release_start_code".to_owned(),
            released.examination.to_string()
        )]
    );
    let by_coordinator: bool = sqlx::query_scalar(
        "SELECT actor_id = (SELECT staff_member_id FROM staff_members
                            WHERE email_address = 'dewi@example.org')
         FROM audit_records WHERE action = 'examination.release_start_code'",
    )
    .fetch_one(&released.instance.database.pool)
    .await
    .expect("the release's record");
    assert!(by_coordinator);

    released.pass(time::Duration::minutes(16)).await;
    let later: Value = released
        .start_code(Method::GET, &released.invigilator)
        .await
        .json();

    assert_ne!(later["code"], first["code"]);
    assert_eq!(
        time_of(&later["changes_at"]),
        changes_at - time::Duration::minutes(16) + time::Duration::minutes(15)
    );
}

/// platform/admission#Code asked for after the end of admission
/// platform/admission#Releasing a start code
#[tokio::test]
async fn a_code_is_released_from_30_minutes_before_the_opening_until_the_close() {
    let released = Released::open().await;
    // The examination opens in 31 minutes, then in 29.
    released.pass(-time::Duration::minutes(32)).await;
    let early = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    released.pass(time::Duration::minutes(2)).await;
    let in_time = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    // It closed a second ago.
    released
        .pass(time::Duration::minutes(90) + time::Duration::SECOND)
        .await;
    let late = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    sqlx::query("UPDATE examinations SET start_code_minutes = NULL")
        .execute(&released.instance.database.pool)
        .await
        .expect("the start code removed");
    released.pass(-time::Duration::HOUR).await;
    let none = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    // A draft in its window with a start code, which no request makes of
    // an examination published.
    sqlx::query(
        "UPDATE examinations SET state = 'draft', delivery_id = NULL, start_code_minutes = 15",
    )
    .execute(&released.instance.database.pool)
    .await
    .expect("a draft");
    let draft = released
        .start_code(Method::POST, &released.coordinator)
        .await;

    for refused in [&early, &late, &none, &draft] {
        assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
        assert_eq!(refused.json::<Value>()["code"], "start_code_closed");
    }
    assert_eq!(in_time.status(), StatusCode::OK, "{}", in_time.text());
}

/// Each release has found no secret, or waits, before either draws one.
#[tokio::test]
async fn two_releases_at_once_draw_one_code() {
    let released = Released::open().await;
    let pool = &released.instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the examination held");
    let release = || released.start_code(Method::POST, &released.coordinator);

    let (one, other, ()) = tokio::join!(release(), release(), async {
        wait_for_locks(pool, 2).await;
        held.commit().await.expect("the examination is let go");
    });

    let one = one.json_with(StatusCode::OK);
    assert_eq!(one["code"], other.json_with(StatusCode::OK)["code"]);
}

/// platform/access#Coordinator of an examination
#[tokio::test]
async fn a_coordinator_releases_the_code_and_admits_but_reads_no_results() {
    let released = Released::open().await;
    let entered = released.instance.enter(&released.codes[0]).await;
    assert_eq!(entered.status(), StatusCode::CREATED);

    let release = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    let admitted = released
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", released.examination),
            &released.coordinator,
            None,
        )
        .await;
    let results = released
        .instance
        .get(
            &format!("/v1/examinations/{}/results", released.examination),
            &released.coordinator,
        )
        .await;

    assert_eq!(release.status(), StatusCode::OK);
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    assert_eq!(admitted.json::<Value>()["admitted"], 1);
    assert_eq!(results.status(), StatusCode::FORBIDDEN);
    assert!(
        results.json::<Value>()["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:read"))
    );
}

/// services/secrets#Copy of the database
#[tokio::test]
async fn no_row_holds_a_start_code_secret_that_can_be_read() {
    let released = Released::open().await;
    let release = released
        .start_code(Method::POST, &released.coordinator)
        .await;
    assert_eq!(release.status(), StatusCode::OK);

    let sealed: Vec<u8> = sqlx::query_scalar("SELECT sealed_secret FROM start_codes")
        .fetch_one(&released.instance.database.pool)
        .await
        .expect("the start code's row");

    let context = [
        b"start_code".as_slice(),
        released.organization.uuid().as_bytes(),
        released.examination.uuid().as_bytes(),
    ]
    .concat();
    let secret = sealing_key()
        .open(&sealed, &context)
        .expect("the secret opens under the key");
    assert_eq!(secret.len(), 32);
    assert!(!sealed.windows(secret.len()).any(|bytes| bytes == secret));
}
