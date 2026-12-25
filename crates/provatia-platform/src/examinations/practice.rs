//! Which scopes let a staff member have the results of an examination
//! released at completion (`specs/platform/examinations` "Practice
//! examination").

use sqlx::PgPool;

use super::{Admission, CandidatesRead, ExaminationSettings, ResultsReleased};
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
    /// What the creation of an examination with `settings` needs.
    pub(super) fn of(settings: &ExaminationSettings) -> Self {
        if settings.results_released != ResultsReleased::AtCompletion {
            Self::Nothing
        } else if settings.admission != Admission::Automatic {
            Self::Release
        } else if settings.candidates_read == CandidatesRead::ScoreResponsesAndSolutions {
            Self::ContentOrRelease
        } else {
            Self::Nothing
        }
    }

    /// What a change of `held` to `given` needs, where `asks` says that it
    /// names the time the results are released or the solutions shown: what
    /// `given` needs, if it asks for that, needs more than before, or shows
    /// the solutions of another test.
    pub(super) fn of_change(
        held: &ExaminationSettings,
        given: &ExaminationSettings,
        asks: bool,
    ) -> Self {
        let needs = Self::of(given);
        let shows_another = given.candidates_read == CandidatesRead::ScoreResponsesAndSolutions
            && (given.test, given.test_version) != (held.test, held.test_version);
        if asks || needs > Self::of(held) || shows_another {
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
