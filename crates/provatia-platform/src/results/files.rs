//! What every file of the results of an examination keeps to: it holds the
//! scores of one state of the examination, however long it is written
//! (`specs/platform/results` "Scores of one state in a file").

use std::future::ready;

use futures_util::{Stream, StreamExt, stream};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::api::problem::{ApiError, Code};
use crate::database::{Database, organization_transaction};
use crate::examinations::{HeldBack, held_back};
use crate::id::{ExaminationId, OrganizationId};

/// What tells one state of the scores of an examination from another. A score
/// that a person gives changes one result, which a file holds as it was read;
/// whatever changes them all begins or ends one of these.
#[derive(Debug, PartialEq, sqlx::FromRow)]
struct State {
    held_back: Option<HeldBack>,
    /// How many of its rescorings have ended.
    rescorings_ended: Option<i32>,
    /// When the last computation of its cohort scores ended.
    computed_at: Option<OffsetDateTime>,
}

impl State {
    async fn load(
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Self, sqlx::Error> {
        sqlx::query_as(concat!(
            "SELECT ",
            held_back!("examination"),
            " AS held_back, rescorings_ended, computation.ended_at AS computed_at
             FROM examinations AS examination
             LEFT JOIN cohort_computations AS computation USING (organization_id, examination_id)
             WHERE examination_id = $1"
        ))
        .bind(examination)
        .fetch_one(transaction)
        .await
    }
}

/// Refuses a file of the results of `examination`, or a choice made on one,
/// while none of them counts, as `held_back` says, for what ends by itself.
pub(super) fn refuse_passing(
    examination: ExaminationId,
    held_back: Option<HeldBack>,
) -> Result<(), ApiError> {
    let (code, passing) = match held_back {
        Some(HeldBack::Rescoring) => (Code::RescoringInProgress, "it is being rescored"),
        Some(HeldBack::Computing) => (
            Code::CohortScoringInProgress,
            "its cohort scores are being computed",
        ),
        Some(HeldBack::CohortScores) | None => return Ok(()),
    };
    let detail = format!("no result of the examination {examination} counts while {passing}");
    Err(ApiError::new(code, detail))
}

/// A file of the results of an examination that is begun.
#[derive(Debug)]
pub(crate) struct BegunFile {
    database: Database,
    of: (OrganizationId, ExaminationId),
    begun_in: State,
}

impl BegunFile {
    /// One of `examination`, of `organization`, in the state that `transaction`
    /// reads, before anything the kernel holds of its results is.
    ///
    /// # Errors
    ///
    /// Refuses it as [`refuse_passing`] does, or returns the database's error.
    pub(crate) async fn begin(
        transaction: &mut PgConnection,
        database: &Database,
        (organization, examination): (OrganizationId, ExaminationId),
    ) -> Result<Self, ApiError> {
        let begun_in = State::load(transaction, examination).await?;
        refuse_passing(examination, begun_in.held_back)?;
        Ok(Self {
            database: database.clone(),
            of: (organization, examination),
            begun_in,
        })
    }

    /// `parts`, those of the file, and then a failure where the examination is
    /// in another state by their end, so that the answer has no last chunk.
    pub(crate) fn of<Part>(
        self,
        parts: impl Stream<Item = Result<Part, ApiError>>,
    ) -> impl Stream<Item = Result<Part, ApiError>> {
        let ended = stream::once(self.end());
        parts.chain(ended.filter_map(|ended| ready(ended.err().map(Err))))
    }

    async fn end(self) -> Result<(), ApiError> {
        let (organization, examination) = self.of;
        let mut transaction = organization_transaction(self.database.pool(), organization).await?;
        let state = State::load(&mut transaction, examination).await?;
        transaction.commit().await?;
        if state == self.begun_in {
            return Ok(());
        }
        Err(ApiError::new(
            Code::TemporarilyUnavailable,
            format!("the scores of the examination {examination} changed while they were written"),
        ))
    }
}
