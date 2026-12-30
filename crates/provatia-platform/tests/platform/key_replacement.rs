//! The key the stored secrets are sealed under, replaced by another while
//! the platform serves.

use std::process::{Child, Output, Stdio};
use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::candidates::photos;
use provatia_platform::configuration::{SECOND_SECRET_KEY, SECRET_KEY as FIRST};
use provatia_platform::database::{DATABASE, organization_transaction};
use provatia_platform::examinations::{access_codes, entries};
use provatia_platform::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use provatia_platform::score_reports::keys;
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service_testing::http_client;
use reqwest::StatusCode;
use reqwest::header::COOKIE;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Postgres};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::examinations::algebra;
use crate::instance::{
    Answer, PlatformDatabase, SECRET_KEY as OLD, SendChecked, Served, sealing_key,
};
use crate::support::{KERNEL, invitation, published_entries};

const EXECUTABLE: &str = env!("CARGO_BIN_EXE_provatia-platform");
/// The key that takes the place of [`OLD`]: 32 bytes of 9.
const NEW: &str = "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=";
/// How long a test waits for the command to seal what is not held.
const DEADLINE: Duration = Duration::from_secs(30);

/// The key of [`NEW`].
fn new_key() -> SealingKey {
    SealingKey::new([9; 32])
}

/// An installation whose secrets are sealed under [`OLD`], one of each kind
/// at least, with an examination of 4 entries, each with its access code.
struct Installation {
    database: PlatformDatabase,
    organization: OrganizationId,
    examination: ExaminationId,
    coordinator: String,
    codes: Vec<(EntryId, String)>,
    /// The path of the quit password of another examination, a draft, and
    /// the answer that gives it.
    quit_password: (String, String),
}

impl Installation {
    async fn sealed_under_the_old_key() -> Self {
        let (instance, organization, examination, codes) = published_entries(KERNEL, 4).await;
        let coordinator = instance
            .staff_session(organization, "dewi@example.org", &[Role::Coordinator])
            .await;
        let invited = invitation(&instance, "ani@example.org").await;
        assert_eq!(
            instance
                .set_password(&invited, crate::instance::PASSWORD)
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            instance.start_enrollment(&invited).await.status(),
            StatusCode::OK
        );
        sqlx::query("UPDATE examinations SET start_code_minutes = 15")
            .execute(&instance.database.pool)
            .await
            .expect("the start code stated");
        let released = instance
            .post(
                &format!("/v1/examinations/{examination}/start-code"),
                &coordinator,
                None,
            )
            .await;
        assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
        let in_browser = instance
            .post(
                "/v1/examinations",
                &coordinator,
                &algebra(&json!({ "safe_exam_browser": true })),
            )
            .await;
        assert_eq!(in_browser.status(), StatusCode::CREATED);
        let quit_password_path = format!(
            "/v1/examinations/{}/safe-exam-browser-quit-password",
            in_browser.json::<Value>()["id"]
                .as_str()
                .expect("an identifier")
        );
        let drawn = instance.get(&quit_password_path, &coordinator).await;
        assert_eq!(drawn.status(), StatusCode::OK, "{}", drawn.text());
        let record: Uuid = sqlx::query_scalar("SELECT candidate_record_id FROM entries LIMIT 1")
            .fetch_one(&instance.database.pool)
            .await
            .expect("a candidate record");
        let mut transaction = organization_transaction(&instance.database.pool, organization)
            .await
            .expect("a transaction");
        photos::upsert(
            &mut transaction,
            &sealing_key(),
            organization,
            record.into(),
            b"photo",
            30,
        )
        .await
        .expect("the photo");
        keys::insert(
            &mut transaction,
            &sealing_key(),
            organization,
            OffsetDateTime::now_utc(),
        )
        .await
        .expect("the report key");
        transaction.commit().await.expect("the secrets are stored");
        // As the first command that is given the key does.
        DATABASE
            .open_sealed(instance.database.url(), &sealing_key())
            .await
            .expect("the key is recorded");
        Self {
            database: instance.into_database(),
            organization,
            examination,
            coordinator,
            codes,
            quit_password: (quit_password_path, drawn.text().to_owned()),
        }
    }

    /// The platform served with the keys `variables`.
    async fn serve(&self, variables: &[(&str, &str)]) -> Served {
        Served::start(&self.database, EXECUTABLE, KERNEL, variables).await
    }

    /// `replace-key`, running with [`NEW`] in the place of [`OLD`].
    fn replace_key(&self) -> Child {
        self.database
            .command(EXECUTABLE, KERNEL)
            .arg("replace-key")
            .env(FIRST, NEW)
            .env(SECOND_SECRET_KEY, OLD)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the command starts")
    }

    /// Locks the first entry, as a request that changes it does.
    async fn hold_an_entry(&self) -> sqlx::Transaction<'static, Postgres> {
        let mut held = self.database.pool.begin().await.expect("a transaction");
        sqlx::query("SELECT FROM entries WHERE entry_id = $1 FOR UPDATE")
            .bind(self.codes[0].0.uuid())
            .execute(&mut *held)
            .await
            .expect("the entry is held");
        held
    }

    /// Waits until the values left under [`OLD`] are `count`.
    async fn left_once(&self, count: i64) {
        let started = std::time::Instant::now();
        while values_under(&self.database.pool, &sealing_key()).await != count {
            assert!(started.elapsed() < DEADLINE, "the command seals the rest");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// The answer of `served` to the coordinator's reading of `path`.
    async fn shown(&self, served: &Served, path: &str) -> Answer {
        let shown = http_client()
            .get(served.url().join(path).expect("a path"))
            .header(
                COOKIE,
                format!("__Host-provatia-staff-session={}", self.coordinator),
            )
            .send_checked()
            .await;
        assert_eq!(shown.status(), StatusCode::OK, "{}", shown.text());
        shown
    }

    /// Checks that `served` accepts each code of `entries`, and shows every
    /// one and the quit password to the coordinator.
    async fn check_codes(&self, served: &Served, entries: &[(EntryId, String)]) {
        let codes = format!("/v1/examinations/{}/access-codes", self.examination);
        let shown = self.shown(served, &codes).await;
        for (_, code) in &self.codes {
            assert!(shown.text().contains(code.as_str()), "{code}");
        }
        let (path, drawn) = &self.quit_password;
        assert_eq!(self.shown(served, path).await.text(), drawn);
        for (_, code) in entries {
            let entered = http_client()
                .post(served.url().join("/v1/entry").expect("a path"))
                .json(&json!({ "access_code": code }))
                .send_checked()
                .await;
            assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
        }
    }
}

/// The columns of the database that hold bytes, each with its table.
async fn columns_of_bytes(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND data_type = 'bytea' AND table_name <> 'sealing_key'
         ORDER BY table_name, column_name",
    )
    .fetch_all(pool)
    .await
    .expect("the columns")
}

/// How many values of `table`'s column `column` are sealed under the first
/// of `keys`.
async fn count_under(pool: &PgPool, keys: &SealingKeys, table: &str, column: &str) -> i64 {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE substring({column} FROM 1 FOR 8) = $1"
    )))
    .bind(keys.first().id().as_slice())
    .fetch_one(pool)
    .await
    .expect("the values are counted")
}

/// How many values of the whole database are sealed under the first of
/// `keys`.
async fn values_under(pool: &PgPool, keys: &SealingKeys) -> i64 {
    let mut count = 0;
    for (table, column) in columns_of_bytes(pool).await {
        count += count_under(pool, keys, &table, &column).await;
    }
    count
}

/// What `output` printed, of a command that succeeded.
fn printed(output: &Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// services/secrets#Key replaced while the assessment platform serves
#[tokio::test]
async fn a_key_is_replaced_while_instances_that_seal_under_either_serve() {
    let mut installation = Installation::sealed_under_the_old_key().await;
    let pool = installation.database.pool.clone();
    // One entry's code is issued by the instance that is ahead.
    let mut transaction = organization_transaction(&pool, installation.organization)
        .await
        .expect("a transaction");
    let entry = installation.codes[1].0;
    let ahead = access_codes::issue(&new_key().into(), installation.organization, entry);
    entries::update_access_code(&mut transaction, std::slice::from_ref(&ahead))
        .await
        .expect("the access code");
    transaction.commit().await.expect("the code is stored");
    installation.codes[1].1 = ahead.access_code;
    let before = values_under(&pool, &sealing_key()).await;
    let served = [
        installation
            .serve(&[(FIRST, NEW), (SECOND_SECRET_KEY, OLD)])
            .await,
        installation
            .serve(&[(FIRST, OLD), (SECOND_SECRET_KEY, NEW)])
            .await,
    ];
    for instance in &served {
        installation
            .check_codes(instance, &installation.codes)
            .await;
    }

    let held = installation.hold_an_entry().await;
    let command = installation.replace_key();
    installation.left_once(1).await;
    for instance in &served {
        installation
            .check_codes(instance, &installation.codes[1..])
            .await;
    }
    held.rollback().await.expect("the entry is let go");
    let output = command.wait_with_output().expect("the command ends");

    assert_eq!(
        printed(&output),
        format!("sealed again: {before}\nleft under the second key: 0\n")
    );
    assert_eq!(values_under(&pool, &sealing_key()).await, 0);
    for instance in &served {
        installation
            .check_codes(instance, &installation.codes)
            .await;
    }
    for (table, column) in [
        ("organizations", "api_credential"),
        ("staff_members", "totp_secret"),
        ("sign_in_links", "totp_secret"),
        ("candidate_photos", "photo"),
        ("report_keys", "private_key"),
        ("start_codes", "sealed_secret"),
        ("quit_passwords", "sealed_password"),
        ("entries", "access_code"),
    ] {
        let sealed = count_under(&pool, &new_key().into(), table, column).await;
        assert!(sealed > 0, "{table}.{column}");
    }
}

/// services/secrets#Replacement interrupted
#[tokio::test]
async fn a_replacement_that_is_killed_leaves_every_secret_readable_and_goes_on() {
    let installation = Installation::sealed_under_the_old_key().await;
    let held = installation.hold_an_entry().await;
    let mut command = installation.replace_key();
    installation.left_once(1).await;
    command.kill().expect("the command is killed");
    command.wait().expect("the command ends");
    held.rollback().await.expect("the entry is let go");

    let served = installation
        .serve(&[(FIRST, NEW), (SECOND_SECRET_KEY, OLD)])
        .await;
    installation.check_codes(&served, &installation.codes).await;
    let again = [(); 2].map(|()| {
        let output = installation.replace_key().wait_with_output();
        printed(&output.expect("the command ends"))
    });

    assert_eq!(
        again,
        [1, 0].map(|sealed| format!("sealed again: {sealed}\nleft under the second key: 0\n"))
    );
}

/// services/secrets#Second key taken away too soon
#[tokio::test]
async fn the_new_key_serves_alone_only_once_the_old_one_is_replaced() {
    let installation = Installation::sealed_under_the_old_key().await;
    let alone = [(FIRST, NEW)];
    let refused = installation
        .database
        .command(EXECUTABLE, KERNEL)
        .arg("serve")
        .envs(alone)
        .output()
        .expect("the command ends");
    let error = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{error}");
    assert!(error.contains(FIRST), "{error}");
    assert!(!error.contains(NEW), "{error}");

    let output = installation.replace_key().wait_with_output();
    printed(&output.expect("the command ends"));
    let served = installation.serve(&alone).await;
    installation.check_codes(&served, &installation.codes).await;
}

/// platform/operations#Photos sealed under a lost key
#[tokio::test]
async fn the_photos_that_only_a_lost_key_opens_are_deleted_as_another_is_recorded() {
    let installation = Installation::sealed_under_the_old_key().await;
    let pool = &installation.database.pool;
    let another: Uuid = sqlx::query_scalar(
        "SELECT candidate_record_id FROM entries
         WHERE candidate_record_id NOT IN (SELECT candidate_record_id FROM candidate_photos)
         LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .expect("another candidate record");
    let another = CandidateRecordId::from(another);
    let mut transaction = organization_transaction(pool, installation.organization)
        .await
        .expect("a transaction");
    photos::upsert(
        &mut transaction,
        &new_key().into(),
        installation.organization,
        another,
        b"photo",
        30,
    )
    .await
    .expect("the photo");
    transaction.commit().await.expect("the photo is stored");

    let output = installation
        .database
        .command(EXECUTABLE, KERNEL)
        .arg("replace-lost-key")
        .env(FIRST, NEW)
        .output()
        .expect("the command ends");
    let served = installation.serve(&[(FIRST, NEW)]).await;
    let shown = installation.shown(&served, "/v1/candidate-records").await;

    assert_eq!(
        printed(&output),
        "recorded\naccess codes drawn anew: 4\nphotos deleted: 1\n"
    );
    let shown = shown.json::<Value>();
    let records = shown["data"].as_array().expect("the candidate records");
    let with_photo: Vec<&Value> = (records.iter())
        .filter(|record| record["has_photo"] == true)
        .map(|record| &record["id"])
        .collect();
    assert_eq!(with_photo, [&json!(another)]);
}

/// A value that names the key without opening under it, as one a disk
/// damaged, keeps no replacement from its end.
#[tokio::test]
async fn a_replacement_ends_beside_a_value_that_does_not_open() {
    let installation = Installation::sealed_under_the_old_key().await;
    sqlx::query("UPDATE candidate_photos SET photo = substring(photo FROM 1 FOR 30)")
        .execute(&installation.database.pool)
        .await
        .expect("the photo is damaged");

    let output = installation.replace_key().wait_with_output();

    let printed = printed(&output.expect("the command ends"));
    assert!(
        printed.ends_with("left under the second key: 1\nno key opens what is left\n"),
        "{printed}"
    );
}
