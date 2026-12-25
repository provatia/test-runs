//! The entry token a request carries, which authorises what the browser of a
//! candidate asks for, and the refusal of one from outside Safe Exam Browser.

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use provatia_api::{BearerError, bearer_token};
use provatia_service::log;
use provatia_service::telemetry::RequestContext;
use provatia_service::transactions::Transaction;
use serde_json::json;
use sqlx::PgConnection;

use super::entry_tokens::{self, ENTRY_TOKEN_LIFETIME, EntryToken, Standing};
use crate::api::problem::{ApiError, Code};
use crate::database::organization_transaction;
use crate::examinations::entries::{self, Entry, EntryState};
use crate::examinations::{self, Examination};
use crate::id::OrganizationId;
use crate::invigilation::interventions::PersistentIntervention;
use crate::kernel::TenantError;
use crate::safe_exam_browser::Hashes;
use crate::state::ApiState;

/// The realm of the challenge an endpoint that takes an entry token
/// answers a refusal with.
const REALM: &str = "entry_token";

/// The entry token a request carries, which authorises it.
pub(crate) struct Bearer {
    /// The token's secret.
    pub(crate) secret: String,
    /// The organisation of its entry.
    pub(crate) organization: OrganizationId,
    /// The token.
    pub(crate) token: EntryToken,
    /// Its entry, read with it while the token waits or is admitted.
    pub(super) entry: Option<Entry>,
}

impl Bearer {
    /// The entry token `presented`, of a request with `hashes`, checked in
    /// a transaction of its organisation, in which the request goes on, so
    /// that it is refused before it does anything.
    ///
    /// # Errors
    ///
    /// Refuses a secret of no entry token, or of one that has ended; and a
    /// request from outside Safe Exam Browser of a token that waits or is
    /// admitted to an examination taken in it, suspending its attempt.
    pub(crate) async fn begin(
        state: &ApiState,
        presented: Presented,
        hashes: &Hashes,
    ) -> Result<(Self, Transaction), ApiError> {
        let organization = presented.organization;
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let token = presented.token(&mut transaction).await?;
        let entry = match token.standing {
            Standing::Waiting | Standing::Admitted => {
                entries::load(&mut transaction, token.entry).await?
            }
            Standing::Reading | Standing::Refused | Standing::Completed | Standing::Replaced => {
                None
            }
        };
        if let Some(entry) = &entry
            && matches!(entry.state, EntryState::Waiting | EntryState::Admitted)
            && let Some(examination) =
                examinations::load(&mut transaction, entry.examination).await?
            && outside_safe_exam_browser(token, (entry, &examination), hashes)
        {
            // The suspension takes connections of its own.
            transaction.commit().await?;
            let refused = (entry, &examination);
            return Err(refuse_outside_safe_exam_browser(state, organization, refused).await);
        }
        let bearer = Self {
            secret: presented.secret,
            organization,
            token,
            entry,
        };
        Ok((bearer, transaction))
    }
}

/// The entry token a request carries, before the database is asked
/// whether it is one: its secret, and the organisation the secret names.
pub(crate) struct Presented {
    /// The token's secret.
    pub(super) secret: String,
    /// The organisation of its entry.
    pub(super) organization: OrganizationId,
    /// The request's observation, which the token's entry is recorded in.
    context: Option<Arc<RequestContext>>,
}

impl<S: Send + Sync> FromRequestParts<S> for Presented {
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        std::future::ready(Self::of(parts))
    }
}

impl Presented {
    /// The entry token of the request of `parts`.
    fn of(parts: &Parts) -> Result<Self, ApiError> {
        let secret = bearer_token(&parts.headers).ok_or_else(|| unauthenticated(None))?;
        let organization = entry_tokens::organization_of(secret)
            .ok_or_else(|| unauthenticated(Some(BearerError::InvalidToken)))?;
        Ok(Self {
            secret: secret.to_owned(),
            organization,
            context: parts.extensions.get().cloned(),
        })
    }

    /// The entry token, which authorises a request until it ends, read in
    /// `transaction`, which acts for its organisation.
    ///
    /// # Errors
    ///
    /// Refuses a secret of no entry token, or of one that has ended.
    async fn token(&self, transaction: &mut PgConnection) -> Result<EntryToken, ApiError> {
        let token = self.token_or_end(transaction).await?;
        if token.standing.end().is_some() {
            return Err(unauthenticated(Some(BearerError::InvalidToken)));
        }
        Ok(token)
    }

    /// As [`Self::token`], one that has ended too, which may be told how it
    /// ended and nothing else.
    ///
    /// # Errors
    ///
    /// Refuses a secret of no entry token.
    pub(super) async fn token_or_end(
        &self,
        transaction: &mut PgConnection,
    ) -> Result<EntryToken, ApiError> {
        let token = entry_tokens::load(transaction, &self.secret)
            .await?
            .ok_or_else(|| unauthenticated(Some(BearerError::InvalidToken)))?;
        if let Some(context) = &self.context {
            context.set_actor(token.entry);
        }
        Ok(token)
    }
}

/// Whether a request of `token`, whose entry is `entry` of `examination`,
/// with `hashes`, is refused: the examination is taken in Safe Exam
/// Browser, the request came from another browser, and the entry waits or
/// is admitted with the token.
pub(super) fn outside_safe_exam_browser(
    token: EntryToken,
    (entry, examination): (&Entry, &Examination),
    hashes: &Hashes,
) -> bool {
    matches!(token.standing, Standing::Waiting | Standing::Admitted)
        && matches!(entry.state, EntryState::Waiting | EntryState::Admitted)
        && examination.safe_exam_browser
        && !hashes.verified(examination)
}

/// The refusal of a request of the entry token of `entry`, of
/// `examination` of `organization`, from outside Safe Exam Browser, which
/// suspends the entry's open attempt, if it has one; the attempt keeps the
/// responses saved before (`specs/platform/safe-exam-browser` "Attempt
/// suspended outside Safe Exam Browser"). The refusal stands whatever the
/// suspension meets: a failure is logged, and the queue asks the kernel
/// again for one it stored.
pub(super) async fn refuse_outside_safe_exam_browser(
    state: &ApiState,
    organization: OrganizationId,
    (entry, examination): (&Entry, &Examination),
) -> ApiError {
    let refusal = ApiError::safe_exam_browser_required(
        "the examination is taken in Safe Exam Browser, and the request came from another \
         browser; the attempt is suspended until an invigilator resumes it",
        None,
    );
    let Some(attempt) = entry.attempt.as_ref().filter(|_| entry.open_attempt) else {
        return refusal;
    };
    let suspended = async {
        let pool = state.pool();
        let mut transaction = organization_transaction(pool, organization).await?;
        let of = (examination.id, entry.id, attempt);
        let suspension =
            PersistentIntervention::suspension(&mut transaction, organization, of).await?;
        transaction.commit().await?;
        let client = state
            .kernel
            .client(pool, &state.secret_keys, organization)
            .await?;
        suspension.carry_out(pool, &client, organization).await
    }
    .await;
    if let Err::<(), TenantError>(error) = suspended {
        log::error(
            "an attempt refused outside Safe Exam Browser could not be suspended",
            [
                ("attempt", json!(attempt.as_str())),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
    if let Some(delivery) = &examination.delivery {
        state.readings.forget(delivery);
    }
    refusal
}

/// The refusal of a request without an entry token that has not ended,
/// with `error` when it carried a bearer token.
pub(super) fn unauthenticated(error: Option<BearerError>) -> ApiError {
    ApiError::new(
        Code::Unauthenticated,
        format!(
            "the request needs an Authorization header of the form Bearer <entry token>, with \
             a token issued for an access code within the last {} hours that no refusal, \
             readmission, or later access code has ended",
            ENTRY_TOKEN_LIFETIME.as_secs() / 3600
        ),
    )
    .with_challenge(REALM, error)
}
