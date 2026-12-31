//! The kernel the tests configure the assessment platform with, the staff
//! members they create, enrol, and sign in, the audit trail they read, an
//! examination published without a kernel, and a question and a passage.

use std::process::Output;

use provatia_authoring::questions::look::Look;
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::typed::{Accepted, Typed};
use provatia_authoring::questions::{Answers, Asked, Common, Question};
use provatia_kernel_client::DeliveryId;
use provatia_platform::access::Role;
use provatia_platform::candidates::{self, NewCandidateRecord};
use provatia_platform::database::organization_transaction;
use provatia_platform::endpoints::DESCRIPTION;
use provatia_platform::examinations::window::Window;
use provatia_platform::examinations::{
    self, CandidatesRead, ExaminationSettings, access_codes, entries,
};
use provatia_platform::id::{EntryId, ExaminationId, OrganizationId, StaffMemberId, TestId};
use provatia_qti::Identifier;
use provatia_service::transactions::Transaction;
use provatia_service_testing::database_now;
use reqwest::Url;
use serde_json::{Value, json};
use sqlx::{PgPool, SqlSafeStr};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::instance::{Enrolled, Instance, PlatformDatabase, sealing_key};

/// The kernel these tests configure the assessment platform with: none,
/// since no request reaches it, in a domain reserved to be invalid.
pub(crate) const KERNEL: &str = "http://kernel.invalid";

/// An instance with an organisation, and a staff session in it of a staff
/// member with `roles`.
pub(crate) async fn signed_in(roles: &[Role]) -> (Instance, String) {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", roles)
        .await;
    (instance, session)
}

/// Runs `staff create-administrator` on the database of `instance`.
pub(crate) fn create_administrator(
    instance: &Instance,
    organization: OrganizationId,
    email_address: &str,
) -> Output {
    provatia_service_testing::output(
        instance
            .database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .args([
                "staff",
                "create-administrator",
                "--organization",
                &organization.to_string(),
                "--email-address",
                email_address,
                "--display-name",
                "Rina Halim",
            ]),
    )
    .expect("the assessment platform runs and exits")
}

/// Runs `staff reset` for the staff member with `email_address` on the
/// database of `instance`.
pub(crate) fn reset_by_command(instance: &Instance, email_address: &str) -> Output {
    provatia_service_testing::output(
        instance
            .database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .args(["staff", "reset", "--email-address", email_address]),
    )
    .expect("the assessment platform runs and exits")
}

/// The secret of the invitation link of an administrator created with
/// `email_address` in a new organisation of `instance`.
pub(crate) async fn invitation(instance: &Instance, email_address: &str) -> String {
    let organization = instance.database.store_organization("Northfield").await;
    let output = create_administrator(instance, organization, email_address);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let link = Url::parse(stdout.trim()).expect("an invitation link");
    link.fragment().expect("the link's secret").to_owned()
}

/// An administrator with `email_address` in a new organisation of
/// `instance`, created by the operator's command and enrolled through the
/// invitation it printed.
pub(crate) async fn enrolled_administrator(instance: &Instance, email_address: &str) -> Enrolled {
    let secret = invitation(instance, email_address).await;
    instance.enroll(&secret, email_address).await
}

/// The audit records of the database of `instance`, as actor, action, and
/// resource, in the order they were recorded.
pub(crate) async fn audit_trail(instance: &Instance) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT actor, action, resource FROM audit_records ORDER BY recorded_at, audit_record_id",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit trail")
}

/// The published description.
pub(crate) fn description() -> Value {
    serde_json::from_str(&DESCRIPTION).expect("the description is JSON")
}

/// A transaction of the only organisation of `instance`, and the
/// organisation's identifier.
pub(crate) async fn transaction_of_the_organization(
    instance: &Instance,
) -> (Transaction, OrganizationId) {
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let organization = OrganizationId::from(organization);
    let transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    (transaction, organization)
}

/// Runs `statement`, with `value` bound as `$1`, on `pool` as the table
/// owner for `organization`, as a test moves a row's times, which no grant
/// of the application lets it.
pub(crate) async fn as_owner(
    pool: &PgPool,
    organization: OrganizationId,
    statement: impl SqlSafeStr,
    value: &str,
) {
    let mut transaction = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT set_config('provatia_platform.organization', $1, true)")
        .bind(organization.uuid().to_string())
        .execute(&mut *transaction)
        .await
        .expect("the organisation is set");
    sqlx::query(statement)
        .bind(value)
        .execute(&mut *transaction)
        .await
        .expect("the statement runs");
    transaction.commit().await.expect("the transaction commits");
}

/// The count of `organization`'s rows `statement` returns.
pub(crate) async fn count(
    pool: &PgPool,
    organization: OrganizationId,
    statement: &'static str,
) -> i64 {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query_scalar(statement)
        .fetch_one(&mut *transaction)
        .await
        .expect("the rows are counted")
}

/// Lets the codes of the last 10 time steps be accepted again for the staff
/// member with `email_address`, as 5 minutes passing would, longer than a
/// test may wait.
pub(crate) async fn move_codes_back(instance: &Instance, email_address: &str) {
    sqlx::query(
        "UPDATE staff_members SET totp_last_step = totp_last_step - 10 WHERE email_address = $1",
    )
    .bind(email_address)
    .execute(&instance.database.pool)
    .await
    .expect("the codes moved back");
}

/// The password hash stored for the staff member with `email_address`.
pub(crate) async fn stored_hash(instance: &Instance, email_address: &str) -> Option<String> {
    sqlx::query_scalar("SELECT password_hash FROM staff_members WHERE email_address = $1")
        .bind(email_address)
        .fetch_one(&instance.database.pool)
        .await
        .expect("the staff member")
}

/// The identifier of the staff member with `email_address`, as the API
/// writes it.
pub(crate) async fn staff_member_id(instance: &Instance, email_address: &str) -> String {
    let id: Uuid =
        sqlx::query_scalar("SELECT staff_member_id FROM staff_members WHERE email_address = $1")
            .bind(email_address)
            .fetch_one(&instance.database.pool)
            .await
            .expect("the staff member");
    StaffMemberId::from(id).to_string()
}

/// An instance, a client of the kernel at `kernel`, with the examination of
/// [`publish`], which is there before the instance starts, so that its events
/// are followed at once and not within 10 seconds.
pub(crate) async fn published_entries(
    kernel: &str,
    count: usize,
) -> (
    Instance,
    OrganizationId,
    ExaminationId,
    Vec<(EntryId, String)>,
) {
    let database = PlatformDatabase::create().await;
    let (organization, examination, entries) = publish(&database, count).await;
    let instance = Instance::on(database, kernel).await;
    (instance, organization, examination, entries)
}

/// As [`published_entries`], on `instance`.
pub(crate) async fn published_on(
    instance: Instance,
    count: usize,
) -> (
    Instance,
    OrganizationId,
    ExaminationId,
    Vec<(EntryId, String)>,
) {
    let (organization, examination, entries) = publish(&instance.database, count).await;
    (instance, organization, examination, entries)
}

/// States, in the examination of `entries`, a rank by `SCORE` with a cut of 1
/// place, and gives each entry a completed attempt with the final score of
/// `scores` at its position. A result is made in a kernel, which this suite
/// runs without.
pub(crate) async fn rank_by_scores(pool: &PgPool, entries: &[(EntryId, String)], scores: &[f64]) {
    sqlx::query("UPDATE examinations SET rank = $1")
        .bind(json!({
            "outcomes": ["SCORE"],
            "shown_to_candidates": false,
            "cut": { "places": 1, "multiple": 1, "label": "1 × kebutuhan" },
        }))
        .execute(pool)
        .await
        .expect("the rank stated");
    for (number, ((entry, _), score)) in entries.iter().zip(scores).enumerate() {
        sqlx::query(
            "WITH made AS (
                 UPDATE entries SET state = 'completed', attempt_id = $3
                 WHERE entry_id = $1 RETURNING organization_id, entry_id, attempt_id)
             INSERT INTO entry_attempts
                 (organization_id, attempt_id, entry_id, started_at, completed_at, finalized_at,
                  result_revision, numeric_outcomes, outcomes_digest)
             SELECT organization_id, attempt_id, entry_id, now(), now(), now(), 1, $2, '\\x01'
             FROM made",
        )
        .bind(entry.uuid())
        .bind(json!({ "SCORE": score }))
        .bind(format!("att_01m92pkxv0e2gsdxbq5m1vj{number:03}"))
        .execute(pool)
        .await
        .expect("the attempt made");
    }
}

/// `entries`, each with a number, from their count down.
fn numbered_down(entries: &[EntryId]) -> Vec<(EntryId, i32)> {
    let count = i32::try_from(entries.len()).expect("a count");
    entries.iter().copied().zip((1..=count).rev()).collect()
}

/// "Planets, January", open from a minute before `now` for an hour, whose
/// candidates read their score.
fn january(now: OffsetDateTime) -> ExaminationSettings {
    let title = "Planets, January".parse().expect("a title");
    let test = (TestId::from(Uuid::from_u128(2)), 1);
    let (opens_at, closes_at) = (now - time::Duration::MINUTE, now + time::Duration::HOUR);
    let window = Window::new(opens_at, closes_at, None).expect("a window");
    let mut settings = ExaminationSettings::new(title, test, window);
    settings.candidates_read = CandidatesRead::Score;
    settings
}

/// Stores in `database` an organisation with an examination open now,
/// published, with `count` entries, each with the identifier and the access
/// code returned, and numbered from `count` down in the order of their
/// references, as a draw may number them. It is stored without the API, whose
/// publication asks a kernel, which this suite runs without.
pub(crate) async fn publish(
    database: &PlatformDatabase,
    count: usize,
) -> (OrganizationId, ExaminationId, Vec<(EntryId, String)>) {
    let organization = database.store_organization("Northfield").await;
    let key = sealing_key();
    let now = database_now(&database.pool).await;
    let mut transaction = organization_transaction(&database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let examination = examinations::insert(&mut transaction, organization, &january(now))
        .await
        .expect("the examination");
    let mut records = Vec::with_capacity(count);
    // The first is Budi Santoso, 2027-0042, of the example data.
    for number in 42..42 + count {
        let record = candidates::insert(
            &mut transaction,
            organization,
            &NewCandidateRecord {
                name: &"Budi Santoso".parse().expect("a name"),
                reference: &format!("2027-{number:04}").parse().expect("a reference"),
                pnp_document: None,
            },
        )
        .await
        .expect("the candidate record");
        records.push(record.id);
    }
    let entries: Vec<EntryId> = entries::insert(
        &mut transaction,
        organization,
        examination.id,
        &records,
        None,
    )
    .await
    .expect("the entries")
    .into_iter()
    .map(|entry| entry.id)
    .collect();
    let codes: Vec<_> = entries
        .iter()
        .map(|entry| access_codes::issue(&key, organization, *entry))
        .collect();
    entries::update_access_code(&mut transaction, &codes)
        .await
        .expect("the access codes");
    entries::update_numbers(&mut transaction, &numbered_down(&entries))
        .await
        .expect("the entry numbers");
    examinations::update_delivery(
        &mut transaction,
        examination.id,
        &DeliveryId::from("dlv_01m92pkxq2ebc9va3d6mefk9v4".to_owned()),
        None,
    )
    .await
    .expect("the examination published");
    transaction.commit().await.expect("the examination stored");
    let opened = entries
        .into_iter()
        .zip(codes)
        .map(|(entry, code)| {
            let opened = key
                .open(
                    &code.sealed,
                    &access_codes::sealing_context(organization, entry),
                )
                .expect("the code opens");
            (
                entry,
                String::from_utf8(opened).expect("a code of ASCII symbols"),
            )
        })
        .collect();
    (organization, examination.id, opened)
}

/// The QTI identifier `text`.
pub(crate) fn identifier(text: &str) -> Identifier {
    text.parse().expect("an identifier")
}

/// The question "Which?", whose answer "Mars" is typed.
pub(crate) fn question() -> Question {
    Question {
        common: Common {
            title: "Mars".to_owned(),
            language: Some("en".parse().expect("a language")),
            passage: None,
            sounds: Vec::new(),
            videos: Vec::new(),
            help: Vec::new(),
            instructions: None,
            explanation: None,
            questions: None,
        },
        asked: Asked {
            text: "<p>Which?</p>".parse().expect("a text"),
            points: Some(Points::ONE),
            look: Look::default(),
        },
        answers: Answers::Typed(Typed {
            accepted: Accepted::Text(vec!["Mars".to_owned()]),
            wrong_costs: Points::ZERO,
        }),
    }
}

/// The passage "Which?".
pub(crate) fn passage() -> Passage {
    Passage {
        title: "Mars".to_owned(),
        language: Some("en".parse().expect("a language")),
        text: "<p>Which?</p>".parse().expect("a text"),
        sounds: Vec::new(),
        videos: Vec::new(),
        help: Vec::new(),
    }
}
