//! What an examination awaits of the staff: the admission of the entries that
//! wait, the marks of its responses, the release of its results, and the
//! cohort scores whose last computation was refused
//! (`specs/platform/examinations` "What an examination awaits" and
//! `specs/platform/cohort-scoring` "Refused cohort scores in the list").

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{ExaminationState, entries};
use crate::access::Scope;
use crate::cohort_scoring;
use crate::cohort_scoring::computation::Refusal;
use crate::id::ExaminationId;
use crate::marking;

/// What an examination awaits of the staff, as far as the scopes of the
/// request read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = AwaitedOfStaff)]
pub(crate) struct Awaited {
    /// Whether an access code of it was accepted, for an entry that is not
    /// withdrawn: until then its codes are to be handed out.
    codes_used: bool,
    /// The entries that wait for admission.
    #[schema(minimum = 0)]
    entries_waiting: i64,
    /// The responses that await a mark or an adjudication, for a request
    /// with `marks:write`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    responses_to_mark: Option<i64>,
    /// The entries whose attempts are completed and whose results are not
    /// released, for a request with `results:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    entries_unreleased: Option<i64>,
    /// Why the last computation of its cohort scores wrote no score, for a
    /// request with `results:read`, when it was refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cohort_scores_refused: Option<Refusal>,
}

/// What each of `examinations`, of the organisation `transaction` acts for,
/// awaits, as the scopes `held` read it.
pub(crate) async fn count(
    transaction: &mut PgConnection,
    held: &[Scope],
    examinations: &[ExaminationId],
) -> Result<impl Fn(ExaminationId) -> Awaited + use<>, sqlx::Error> {
    let used = entries::list_used(transaction, examinations).await?;
    let entries = entries::count_awaiting(transaction, examinations).await?;
    let (marks, reads) = (
        held.contains(&Scope::MarksWrite),
        held.contains(&Scope::ResultsRead),
    );
    let responses = if marks {
        marking::count_unsettled(transaction, examinations).await?
    } else {
        HashMap::new()
    };
    let computations = if reads {
        cohort_scoring::list(transaction, examinations).await?
    } else {
        HashMap::new()
    };
    Ok(move |examination| {
        let counted = entries.get(&examination).copied().unwrap_or_default();
        let refused = computations
            .get(&examination)
            .and_then(|standing| standing.last.as_ref()?.refused.as_ref());
        Awaited {
            codes_used: used.contains(&examination),
            entries_waiting: counted.waiting,
            responses_to_mark: marks.then(|| responses.get(&examination).copied().unwrap_or(0)),
            entries_unreleased: reads.then_some(counted.unreleased),
            cohort_scores_refused: refused.map(|refused| refused.refusal),
        }
    })
}

/// What a list of examinations is limited to by what they await of the
/// staff: an entry that waits, a response to mark, or, of a closed one whose
/// candidates read something of their results, a release, or cohort scores
/// whose computation was refused.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Awaiting {
    /// Whether those that await something are listed, or those that await
    /// nothing.
    pub(crate) something: bool,
    /// Whether a response to mark counts.
    pub(crate) marks: bool,
    /// Whether a release and refused cohort scores count.
    pub(crate) results: bool,
}

/// The condition on an examination named `examination` that it is closed,
/// shows its candidates something of their results, and has a completed
/// entry that is not released, not every one of whose results is cancelled.
/// The entry's attempts are read once, through their index: an OR of two
/// subqueries would be read as a hash of every attempt of the organisation.
macro_rules! unreleased {
    () => {
        "examination.state = 'closed' AND examination.candidates_read <> 'nothing'
         AND EXISTS (SELECT FROM entries
                     WHERE entries.examination_id = examination.examination_id
                       AND entries.state = 'completed' AND entries.released_at IS NULL
                       AND (SELECT NOT coalesce(bool_or(chosen = 'cancelled'), false)
                                   OR coalesce(bool_or(completed_at IS NOT NULL
                                                       AND chosen IS DISTINCT FROM 'cancelled'),
                                               false)
                            FROM entry_attempts AS attempt
                            WHERE attempt.organization_id = entries.organization_id
                              AND attempt.entry_id = entries.entry_id))"
    };
}

/// The condition on an examination named `examination` that an entry of it
/// waits for admission.
const WAITING: &str = "EXISTS (SELECT FROM entries AS waiting
                               WHERE waiting.examination_id = examination.examination_id
                                 AND waiting.state = 'waiting')";

/// The condition that it awaits a release.
const UNRELEASED: &str = unreleased!();

/// The condition that the last computation of its cohort scores was refused.
const REFUSED: &str = "EXISTS (SELECT FROM cohort_computations AS computation
                               WHERE computation.examination_id = examination.examination_id
                                 AND computation.refusal IS NOT NULL)";

/// The condition that a response of it awaits a mark or an adjudication.
const TO_MARK: &str = "EXISTS (SELECT FROM responses AS response
                               WHERE response.examination_id = examination.examination_id
                                 AND response.state <> 'settled')";

impl Awaiting {
    /// Those that await something the scopes `held` read, or those that
    /// await nothing of it.
    pub(crate) fn of(held: &[Scope], something: bool) -> Self {
        Self {
            something,
            marks: held.contains(&Scope::MarksWrite),
            results: held.contains(&Scope::ResultsRead),
        }
    }

    /// Adds to `statement`, a list of the examinations named `examination`
    /// in the state `state` and after `after` in the direction of `follows`
    /// and `direction`, of at most `limit`, the condition on what they
    /// await. Those that await something are taken from the first `limit`
    /// of each thing awaited, read through its index, so that a page reads
    /// no other.
    pub(crate) fn push(
        self,
        statement: &mut QueryBuilder<Postgres>,
        state: Option<ExaminationState>,
        after: Option<Uuid>,
        (follows, direction): (&'static str, &'static str),
        limit: Option<i64>,
    ) {
        if !self.something {
            for (counts, condition) in [
                (true, WAITING),
                (self.results, UNRELEASED),
                (self.results, REFUSED),
                (self.marks, TO_MARK),
            ] {
                if counts {
                    statement.push(" AND NOT (").push(condition).push(")");
                }
            }
            return;
        }
        statement.push(" AND examination.examination_id IN (");
        // Each thing awaited, as the examinations named `alias` of a table.
        let sources = [
            (
                true,
                "awaiting",
                "entries AS awaiting WHERE awaiting.state = 'waiting'",
            ),
            (
                self.marks,
                "awaiting",
                "responses AS awaiting WHERE awaiting.state <> 'settled'",
            ),
            (
                self.results,
                "awaiting",
                "cohort_computations AS awaiting WHERE awaiting.refusal IS NOT NULL",
            ),
            (
                self.results,
                "examination",
                concat!("examinations AS examination WHERE ", unreleased!()),
            ),
        ];
        let counted = sources.iter().filter(|(counts, _, _)| *counts);
        for (index, (_, alias, source)) in counted.enumerate() {
            if index > 0 {
                statement.push(" UNION ");
            }
            statement
                .push("(SELECT DISTINCT ")
                .push(*alias)
                .push(".examination_id FROM ")
                .push(*source);
            if let Some(state) = state {
                statement
                    .push(
                        " AND EXISTS (SELECT FROM examinations AS of_state \
                         WHERE of_state.examination_id = ",
                    )
                    .push(*alias)
                    .push(".examination_id AND of_state.state = ")
                    .push_bind(state)
                    .push(")");
            }
            if let Some(after) = after {
                statement
                    .push(" AND ")
                    .push(*alias)
                    .push(".examination_id ")
                    .push(follows)
                    .push(" ")
                    .push_bind(after);
            }
            statement.push(" ORDER BY 1 ").push(direction);
            if let Some(limit) = limit {
                statement.push(" LIMIT ").push_bind(limit);
            }
            statement.push(")");
        }
        statement.push(")");
    }
}
