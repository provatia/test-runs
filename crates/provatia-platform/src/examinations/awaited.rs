//! What an examination awaits of the staff: the admission of the entries that
//! wait, the marks of its responses, the release of its results, a look at the
//! keys its answers put in doubt, and the cohort scores whose last computation
//! was refused (`specs/platform/examinations` "What an examination awaits" and
//! `specs/platform/cohort-scoring` "Refused cohort scores in the list").

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use utoipa::ToSchema;
use uuid::Uuid;

use super::entries::to_release;
use super::{ExaminationState, entries};
use crate::access::Scope;
use crate::cohort_scoring;
use crate::cohort_scoring::computation::Refusal;
use crate::id::{ExaminationId, StaffMemberId};
use crate::marking;
use crate::records::StaffActor;
use crate::staff::assignments;

/// What an examination awaits of the staff, as far as the scopes of the
/// request read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = AwaitedOfStaff)]
pub(crate) struct Awaited {
    /// Whether an access code of it was accepted, for an entry that is not
    /// withdrawn: until then its codes are to be handed out.
    codes_used: bool,
    /// The entries that wait for admission, of those that the assignments of
    /// the staff member cover.
    #[schema(minimum = 0)]
    entries_waiting: i64,
    /// The responses that await a mark or an adjudication, for a request
    /// with `marks:write`: every one where it has `marks:read` too, and
    /// otherwise those that its marker may give one, who would learn from the
    /// others how somebody else marked.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    responses_to_mark: Option<i64>,
    /// The entries whose attempts are completed and whose results are neither
    /// released nor held back, without those whose every result is cancelled,
    /// for a request with `results:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    entries_unreleased: Option<i64>,
    /// Those of `entries_unreleased` that a release leaves out, since a result
    /// of theirs awaits a mark or another score.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    entries_not_final: Option<i64>,
    /// Its questions whose keys the answers put in doubt and staff have not
    /// said are right, for a request with `results:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    keys_in_doubt: Option<i64>,
    /// Why the last computation of its cohort scores wrote no score, for a
    /// request with `results:read`, when it was refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cohort_scores_refused: Option<Refusal>,
}

/// The marker whose marks alone `actor`, whose scopes are `held`, is told are
/// awaited: themself, unless they read the marks of others.
fn told_of(actor: StaffActor, held: &[Scope]) -> Option<StaffActor> {
    (!held.contains(&Scope::MarksRead)).then_some(actor)
}

/// What each of `examinations`, of the organisation `transaction` acts for,
/// awaits, as `actor`, whose scopes are `held`, reads it, and the assignments
/// of `bound`, the staff member whom they bind, if any.
pub(crate) async fn count(
    transaction: &mut PgConnection,
    (actor, held): (StaffActor, &[Scope]),
    bound: Option<StaffMemberId>,
    examinations: &[ExaminationId],
) -> Result<impl Fn(ExaminationId) -> Awaited + use<>, sqlx::Error> {
    let used = entries::list_used(transaction, examinations).await?;
    let entries = entries::count_awaiting(transaction, bound, examinations).await?;
    let (marks, reads) = (
        held.contains(&Scope::MarksWrite),
        held.contains(&Scope::ResultsRead),
    );
    let responses = if marks {
        marking::count_awaiting(transaction, told_of(actor, held), examinations).await?
    } else {
        HashMap::new()
    };
    let keys = if reads {
        count_keys_in_doubt(transaction, examinations).await?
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
            .and_then(cohort_scoring::Standing::refused);
        Awaited {
            codes_used: used.contains(&examination),
            entries_waiting: counted.waiting,
            responses_to_mark: marks.then(|| responses.get(&examination).copied().unwrap_or(0)),
            entries_unreleased: reads.then_some(counted.unreleased),
            entries_not_final: reads.then_some(counted.not_final),
            keys_in_doubt: reads.then(|| keys.get(&examination).copied().unwrap_or(0)),
            cohort_scores_refused: refused.map(|refused| refused.refusal),
        }
    })
}

/// What a list of examinations is limited to by what they await of the
/// staff: an entry that waits, a response to mark, a key in doubt, cohort
/// scores whose computation was refused, or, of a closed one whose candidates
/// read something of their results, a release.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Awaiting {
    /// Whether those that await something are listed, or those that await
    /// nothing.
    pub(crate) something: bool,
    /// Whether a response to mark counts.
    pub(crate) marks: bool,
    /// The marker who may mark it, if only such a one counts.
    pub(crate) marker: Option<StaffActor>,
    /// Whether a release, keys in doubt, and refused cohort scores count.
    pub(crate) results: bool,
    /// The staff member of whose assignments an entry that waits is, where
    /// these bind them.
    pub(crate) bound: Option<StaffMemberId>,
}

/// The condition that it awaits a release: it is closed, shows its candidates
/// something of their results, and has an entry to release.
macro_rules! awaits_release {
    () => {
        concat!(
            "examination.state = 'closed' AND examination.candidates_read <> 'nothing'
             AND EXISTS (SELECT FROM entries
                         WHERE entries.examination_id = examination.examination_id AND ",
            to_release!(),
            ")"
        )
    };
}

/// The condition that it has a key in doubt.
const KEYS_IN_DOUBT: &str = "EXISTS (SELECT FROM right_answers AS doubtful
                                     WHERE doubtful.examination_id = examination.examination_id
                                       AND doubtful.doubted > 0)";

/// How many keys of each of `examinations`, of the organisation `transaction`
/// acts for, are in doubt, without those with none.
async fn count_keys_in_doubt(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, i64>, sqlx::Error> {
    let counted: Vec<(ExaminationId, i64)> = sqlx::query_as(
        "SELECT examination_id, doubted::bigint FROM right_answers
         WHERE doubted > 0 AND examination_id = ANY($1)",
    )
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(counted.into_iter().collect())
}

/// The condition that the last computation of its cohort scores was refused.
const REFUSED: &str = "EXISTS (SELECT FROM cohort_computations AS computation
                               WHERE computation.examination_id = examination.examination_id
                                 AND computation.refusal IS NOT NULL)";

/// The condition that a response of it awaits a mark or an adjudication.
const TO_MARK: &str = concat!(
    "EXISTS (SELECT FROM responses AS response
             WHERE response.examination_id = examination.examination_id AND ",
    marking::awaits_mark!(),
    ")"
);

/// The condition that one awaits a mark or an adjudication that the marker
/// whose identifier stands at each `?` may give.
const TO_MARK_BY: &str = concat!(
    "EXISTS (SELECT FROM responses AS response
             WHERE response.examination_id = examination.examination_id AND ",
    marking::awaits_mark!(),
    " AND NOT ",
    marking::awaits_another!("?"),
    ") AND ",
    marking::markers::may_mark!("examination.examination_id", "?")
);

/// Adds `text` to `statement`, with the identifier of `marker` bound at each
/// `?` of it.
fn push(statement: &mut QueryBuilder<Postgres>, text: &'static str, marker: Option<StaffActor>) {
    for (index, part) in text.split('?').enumerate() {
        if index > 0 {
            statement.push_bind(marker.map(StaffActor::uuid));
        }
        statement.push(part);
    }
}

impl Awaiting {
    /// Those that await something that `actor`, whose scopes are `held`, is
    /// told of, or those that await nothing of it.
    pub(crate) fn of(
        (actor, held): (StaffActor, &[Scope]),
        bound: Option<StaffMemberId>,
        something: bool,
    ) -> Self {
        Self {
            something,
            marks: held.contains(&Scope::MarksWrite),
            marker: told_of(actor, held),
            results: held.contains(&Scope::ResultsRead),
            bound,
        }
    }

    /// Adds to `statement` the condition that the entry named `waiting` waits
    /// for an admission that the assignments cover.
    fn push_waiting(self, statement: &mut QueryBuilder<Postgres>) {
        statement.push("waiting.state = 'waiting'");
        if let Some(staff_member) = self.bound {
            statement.push(" AND ");
            assignments::push_covered(statement, "waiting", staff_member);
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
        let (to_mark, marked) = match self.marker {
            None => (
                TO_MARK,
                concat!("responses AS response WHERE ", marking::awaits_mark!()),
            ),
            Some(_) => (TO_MARK_BY, marking::examinations_to_mark!("?")),
        };
        if !self.something {
            statement.push(
                " AND NOT EXISTS (SELECT FROM entries AS waiting
                                  WHERE waiting.examination_id = examination.examination_id AND ",
            );
            self.push_waiting(statement);
            statement.push(")");
            for (counts, condition) in [
                (self.results, awaits_release!()),
                (self.results, REFUSED),
                (self.results, KEYS_IN_DOUBT),
                (self.marks, to_mark),
            ] {
                if counts {
                    statement.push(" AND NOT (");
                    push(statement, condition, self.marker);
                    statement.push(")");
                }
            }
            return;
        }
        statement.push(" AND examination.examination_id IN (");
        // Each thing awaited, as the examinations named `alias` of a table.
        let sources = [
            (true, "waiting", "entries AS waiting WHERE "),
            (self.marks, "response", marked),
            (
                self.results,
                "awaiting",
                "cohort_computations AS awaiting WHERE awaiting.refusal IS NOT NULL",
            ),
            (
                self.results,
                "doubtful",
                "right_answers AS doubtful WHERE doubtful.doubted > 0",
            ),
            (
                self.results,
                "examination",
                concat!("examinations AS examination WHERE ", awaits_release!()),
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
                .push(".examination_id FROM ");
            push(statement, source, self.marker);
            if *alias == "waiting" {
                self.push_waiting(statement);
            }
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
