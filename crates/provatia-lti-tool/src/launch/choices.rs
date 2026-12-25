//! The choices of learners who have completed an attempt and may complete
//! another, each kept under a random identifier that its page posts to.

use std::time::Duration;

use provatia_kernel_client::AttemptId;
use reqwest::Url;
use sqlx::PgPool;

use super::LearnerLaunch;
use super::attempts::LaunchedAttempt;
use crate::binding::Binding;
use crate::database::{directory_transaction, registration_transaction};
use crate::id::RegistrationId;
use crate::pages::strings::Locale;

/// How long a learner has to choose, as long as a login waits for its launch:
/// a choice older than this is refused and deleted.
const LIFETIME: Duration = Duration::from_mins(10);

/// A choice between a further attempt and the answers of the latest.
#[derive(Debug)]
pub(super) struct Choice {
    /// The launch that asked.
    pub(super) launch: LearnerLaunch,
    /// The latest attempt the learner completed.
    pub(super) attempt: AttemptId,
    /// The language of the learner's pages.
    pub(super) locale: Locale,
    /// The attempt the choice started, once it has.
    pub(super) started: Option<AttemptId>,
}

/// Deletes the choices of every learning platform older than [`LIFETIME`].
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete_expired(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    sqlx::query("DELETE FROM launch_choices WHERE created_at < now() - make_interval(secs => $1)")
        .bind(LIFETIME.as_secs_f64())
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await
}

/// Stores under `id` that the learner of `launch` is asked in `locale` after
/// `attempt`, unless its candidate was erased meanwhile.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn insert(
    pool: &PgPool,
    id: &str,
    launch: &LearnerLaunch,
    attempt: &AttemptId,
    locale: Locale,
) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, launch.registration_id).await?;
    sqlx::query(
        "INSERT INTO launch_choices
             (choice_id, registration_id, attempt_id, delivery_id, attempt_limit, deployment_id, line_item, locale)
         SELECT $1, $2, attempt_id, $4, $5, $6, $7, $8 FROM attempts WHERE attempt_id = $3",
    )
    .bind(id)
    .bind(launch.registration_id.0)
    .bind(attempt.as_str())
    .bind(launch.binding.delivery.as_str())
    .bind(launch.binding.stored_attempt_limit()?)
    .bind(&launch.launched.deployment_id)
    .bind(launch.launched.line_item.as_ref().map(Url::as_str))
    .bind(locale)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The choice `id`, if it is stored and younger than [`LIFETIME`].
///
/// # Errors
///
/// Returns a failure of the database, or a stored line item or attempt limit
/// that is none.
pub(super) async fn load(pool: &PgPool, id: &str) -> Result<Option<Choice>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let registration: Option<i64> = sqlx::query_scalar(
        "SELECT registration_id FROM launch_choices
         WHERE choice_id = $1 AND created_at >= now() - make_interval(secs => $2)",
    )
    .bind(id)
    .bind(LIFETIME.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let Some(registration) = registration else {
        return Ok(None);
    };
    let mut transaction = registration_transaction(pool, RegistrationId(registration)).await?;
    let row: Option<ChoiceRow> = sqlx::query_as(
        "SELECT c.registration_id, c.attempt_id, c.delivery_id, c.attempt_limit, c.deployment_id,
                a.subject, c.line_item, c.locale, c.started_attempt_id
         FROM launch_choices c JOIN attempts a USING (attempt_id) WHERE c.choice_id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    row.map(ChoiceRow::into_choice).transpose()
}

/// Stores that the choice `id`, of a launch through the learning platform of
/// `registration_id`, started `attempt`.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn update_started(
    pool: &PgPool,
    id: &str,
    registration_id: RegistrationId,
    attempt: &AttemptId,
) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    sqlx::query("UPDATE launch_choices SET started_attempt_id = $2 WHERE choice_id = $1")
        .bind(id)
        .bind(attempt.as_str())
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await
}

/// A choice as its row and that of its attempt read.
#[derive(sqlx::FromRow)]
struct ChoiceRow {
    registration_id: i64,
    attempt_id: String,
    delivery_id: String,
    attempt_limit: Option<i32>,
    deployment_id: String,
    subject: String,
    line_item: Option<String>,
    locale: Locale,
    started_attempt_id: Option<String>,
}

impl ChoiceRow {
    fn into_choice(self) -> Result<Choice, sqlx::Error> {
        let line_item = self.line_item.as_deref().map(Url::parse).transpose();
        Ok(Choice {
            launch: LearnerLaunch {
                registration_id: RegistrationId(self.registration_id),
                binding: Binding::from_stored(self.delivery_id, self.attempt_limit)?,
                launched: LaunchedAttempt {
                    deployment_id: self.deployment_id,
                    subject: self.subject,
                    line_item: line_item.map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                },
            },
            attempt: AttemptId::from(self.attempt_id),
            locale: self.locale,
            started: self.started_attempt_id.map(AttemptId::from),
        })
    }
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::DeliveryId;
    use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};

    use super::*;

    /// lti/launches#Page left open
    #[tokio::test]
    async fn a_choice_ends_after_ten_minutes_and_with_its_attempt() {
        let tool = Installation::start("http://kernel.invalid").await;
        let pool = &tool.database.pool;
        tool.register_platform("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000").await;
        sqlx::query(
            "INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
             SELECT attempt, registration_id, 'learner-1', now()
             FROM registrations, unnest(ARRAY['att_1', 'att_2']) AS attempt",
        )
        .execute(pool)
        .await
        .expect("the attempts");
        let registration_id = sqlx::query_scalar("SELECT registration_id FROM registrations")
            .fetch_one(pool)
            .await
            .expect("the registration");
        let launch = LearnerLaunch {
            registration_id: RegistrationId(registration_id),
            binding: Binding {
                delivery: DeliveryId::from("dlv_1".to_owned()),
                attempt_limit: None,
            },
            launched: LaunchedAttempt {
                deployment_id: DEPLOYMENT_ID.to_owned(),
                subject: "learner-1".to_owned(),
                line_item: None,
            },
        };
        // The candidate of the last was erased before the page was made.
        for (id, attempt) in [
            ("expired", "att_1"),
            ("open", "att_1"),
            ("erased", "att_2"),
            ("late", "att_3"),
        ] {
            let attempt = AttemptId::from(attempt.to_owned());
            insert(pool, id, &launch, &attempt, Locale::English)
                .await
                .expect("the choice");
        }
        for statement in [
            "DELETE FROM attempts WHERE attempt_id = 'att_2'",
            "UPDATE launch_choices SET created_at = now() - CASE choice_id
                 WHEN 'expired' THEN interval '11 minutes' ELSE interval '9 minutes' END",
        ] {
            sqlx::query(statement)
                .execute(pool)
                .await
                .expect("a change");
        }

        let mut held = Vec::new();
        for id in ["expired", "open", "erased", "late"] {
            let choice = load(pool, id).await.expect("the choice is read");
            held.push(choice.map(|choice| choice.launch.launched.subject));
        }
        assert_eq!(held, [None, Some("learner-1".to_owned()), None, None]);
        delete_expired(pool).await.expect("the deletion");
        let left: Vec<String> = sqlx::query_scalar("SELECT choice_id FROM launch_choices")
            .fetch_all(pool)
            .await
            .expect("the choices");
        assert_eq!(left, ["open"]);
    }
}
