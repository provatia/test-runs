//! Which scopes let a staff member have the results of an examination
//! released at completion (`specs/platform/examinations` "Practice
//! examination").

use sqlx::PgPool;

use super::{Admission, CandidatesRead, Examination, NewExamination, ResultsReleased};
use crate::access::Scope;
use crate::api::change::{authorize, authorized_either};
use crate::api::problem::ApiError;
use crate::id::OrganizationId;
use crate::records::Actor;

/// What a release at completion needs besides `examinations:write`, the
/// least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ReleaseNeeds {
    /// Nothing: no result is released at completion, or those of a practice
    /// examination whose candidates read no solutions.
    Nothing,
    /// `content:read`, which reads the solutions already, or
    /// `results:release`: of a practice examination that shows them.
    ContentOrRelease,
    /// `results:release`: of an examination whose entries are admitted by
    /// an invigilator.
    Release,
}

impl ReleaseNeeds {
    /// What an examination with these settings needs.
    fn new(released: ResultsReleased, admission: Admission, read: CandidatesRead) -> Self {
        if released != ResultsReleased::AtCompletion {
            Self::Nothing
        } else if admission != Admission::Automatic {
            Self::Release
        } else if read == CandidatesRead::ScoreResponsesAndSolutions {
            Self::ContentOrRelease
        } else {
            Self::Nothing
        }
    }

    /// What the creation of `given` needs.
    pub(super) fn of(given: &NewExamination) -> Self {
        Self::new(
            given.results_released,
            given.admission,
            given.candidates_read,
        )
    }

    /// What a change needs that makes `given` of `examination`, where `asks`
    /// says that it names the time its results are released or its solutions
    /// shown: what `given` needs, if it asks for that, needs more than
    /// before, or shows the solutions of another test.
    pub(super) fn of_change(examination: &Examination, given: &NewExamination, asks: bool) -> Self {
        let needs = Self::of(given);
        let before = Self::new(
            examination.results_released,
            examination.admission,
            examination.candidates_read,
        );
        let shows_another = given.candidates_read == CandidatesRead::ScoreResponsesAndSolutions
            && (given.test, given.test_version) != (examination.test, examination.test_version);
        if asks || needs > before || shows_another {
            needs
        } else {
            Self::Nothing
        }
    }

    /// Refuses `actor`, of `organization`, without the scopes it needs.
    pub(super) async fn authorize(
        self,
        pool: &PgPool,
        organization: OrganizationId,
        actor: Actor,
    ) -> Result<(), ApiError> {
        match self {
            Self::Nothing => Ok(()),
            Self::ContentOrRelease => {
                let scopes = [Scope::ResultsRelease, Scope::ContentRead];
                let transaction = authorized_either(pool, organization, actor, scopes).await?;
                transaction.commit().await?;
                Ok(())
            }
            Self::Release => authorize(pool, organization, actor, Scope::ResultsRelease).await,
        }
    }
}
