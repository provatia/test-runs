//! The results a candidate reads with their entry token: each attempt with
//! the outcomes its test names for candidates, and the review of one.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use provatia_api::EntityTag;
use provatia_kernel_client::{
    AttemptId, BaseType, Cardinality, Client, ContentDescription, EarlierTokens,
    OutcomeDescription, QtiIdentifier,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ranks::{self, DecidingAttempt, Placed};
use super::{
    Results, ScoringVersions, Standing, Values, choices, read_described, revisions, with_result,
};
use crate::admission;
use crate::admission::bearer::{Bearer, Presented};
use crate::admission::candidate::AttemptAccess;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::cohort_scoring::{self, Compared};
use crate::content::outcome_labels::{label_of, shortened};
use crate::content::test_assembly::qti_document::PASS;
use crate::examinations::entries::{self, AdmittedAttempt, Entry};
use crate::examinations::{self, Examination, ExaminationState, SolutionsShown};
use crate::id::{self, EntryId, OrganizationId};
use crate::marking::marks;
use crate::safe_exam_browser::Hashes;
use crate::score_reports::Replaced;
use crate::score_reports::endpoints::{self as reports, IssuedReport, ReportAbsence};
use crate::state::ApiState;

/// The results a candidate reads of their entry.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateResults {
    /// Whether the candidate may review each attempt, with the token
    /// `POST /v1/entry/attempts/{attempt}/candidate-session-tokens` returns:
    /// the examination lets its candidates read their responses.
    reviewable: bool,
    /// Whether that review shows the solutions and the explanations now.
    solutions_readable: bool,
    /// How many attempts more the entry may start with its access code, none
    /// once the examination admits no new one or staff terminated the last.
    #[schema(minimum = 0)]
    attempts_left: i64,
    /// A result for each completed attempt whose result is not cancelled.
    results: Vec<CandidateResult>,
    /// The entry's rank, in an examination whose candidates read theirs,
    /// once the entry is ranked.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    rank: Option<Placed>,
    /// Which attempt of each entry decides its rank, in an examination whose
    /// candidates read their rank and may make several attempts.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    ranked_attempt: Option<DecidingAttempt>,
    /// The label of the cut, the rule of the testing programme it applies,
    /// with the rank's `cut`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    cut_label: Option<String>,
    /// Whether the entry's rank is still to come, in an examination whose
    /// candidates read theirs: its result is not final, or not yet compared
    /// with the others. `false` where the attempt that decides the rank was
    /// terminated, its result is deleted, or its final result lacks the score
    /// that the rank compares first, which leaves the entry without one.
    rank_to_come: bool,
    /// When the examination closes, in one whose candidates read their rank,
    /// until it does: its attempts change the ranks until then, and after it
    /// `rank` says whether it is final. Absent where the entry is left without
    /// one.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    closes_at: Option<OffsetDateTime>,
}

#[utoipa::path(
    get,
    path = "/entry/results",
    operation_id = "read_released_results",
    tag = "candidate",
    summary = "Read the released results",
    description = "Once the entry's results are released, in an examination that lets its candidates read them, the \
                   examination's title, the time each attempt completed, where its result stands, whether staff ended \
                   it, whether a failure ended a part of it early, and the outcomes the test declares for candidates, each with its label \
                   and the least, unless that is 0, and the greatest value declared for it, and the least that passes, \
                   or the test's `SCORE` where it declares none, as the kernel's result holds them now: those that \
                   hold a value, and without one those that rest on a score still awaited, 20 at most; and where there \
                   is neither, each with the value NULL; with the comments of its markers where the examination's \
                   candidates read them; whether the candidate may review the attempts, and with the solutions; how \
                   many attempts they may still make; and, in an examination whose candidates read their rank, the \
                   entry's rank and the number ranked, before the close with the time of the close; whether that rank \
                   is final, which it is once the examination is closed and no entry is still to be ranked, and how \
                   many are; once it is, whether it is within the rank's cut and the cut's label where the rank \
                   states one, and when it last changed since the release; or \
                   whether the rank is still to come. Ranks are computed within 30 seconds of a result, and returned \
                   again once a rescoring has ended; a terminated attempt, and a final result without the score that \
                   the rank compares first, leave the entry without one.",
    responses(
        (status = 200, description = "The results", body = CandidateResults),
        (status = 409, description = "No result of the entry is released, or the examination lets its candidates read none: `results_not_released`"),
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn results(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
) -> Result<Json<CandidateResults>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let organization = bearer.organization;
    let (entry, examination) = released(&mut transaction, bearer.token.entry).await?;
    let admitted = entries::list_attempts_of(&mut transaction, entry.id).await?;
    let read_rank = examination
        .settings
        .rank
        .as_ref()
        .filter(|rank| rank.shown_to_candidates);
    let closed = examination.state == ExaminationState::Closed;
    let deciding = DecidingAttempt::of(examination.settings.solutions_shown);
    let decides = deciding
        .among(&admitted)
        .filter(|attempt| read_rank.is_some() && !attempt.terminated)
        .map(|attempt| attempt.id.clone());
    let rank = if decides.is_some() {
        ranks::list(&mut transaction, [(entry.id, admitted.as_slice())])
            .await?
            .remove(&entry.id)
    } else {
        None
    };
    let reported = if examination.settings.score_reports {
        Some(reports::load_of_entry(&mut transaction, entry.id).await?)
    } else {
        None
    };
    let mut comments = comments_read(&mut transaction, &examination, entry.id, &admitted).await?;
    let compared = cohort_scoring::list_compared(&mut transaction, &examination).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let reader = (&state, &client);
    let (results, versions) =
        read_described(reader, organization, &examination, &with_result(&admitted)).await?;
    let deciding_result = decides.and_then(|attempt| results.get(&attempt));
    let is_ranked = deciding_result.is_some_and(|result| {
        result.standing != Standing::Final
            || read_rank.is_none_or(|rank| ranks::is_ranked_by(rank, &result.outcomes))
    });
    let rank = rank.and_then(|computed| computed.beside(read_rank, &results));
    let cut_label = rank
        .as_ref()
        .and_then(|rank| rank.cut)
        .and(read_rank)
        .and_then(|read| read.cut.as_ref())
        .map(|cut| cut.label.clone());
    let of = (organization, &examination);
    let mut corrected = corrected_since(reader, of, &results, entry.released_at).await?;
    let last = admission::last_completed(&admitted);
    let attempts_left = admission::attempts_left(&examination, &entry, last);
    let mut results = candidate_results(
        &examination,
        (&versions, results),
        (admitted, reported.as_ref()),
        &compared,
    );
    for result in &mut results {
        result.marker_comments = comments.remove(&result.attempt).unwrap_or_default();
        result.corrected_at = corrected.remove(&result.attempt);
    }
    Ok(Json(CandidateResults {
        reviewable: examination.settings.candidates_read.responses(),
        solutions_readable: versions.show_solutions()
            && match examination.settings.solutions_shown {
                None => false,
                Some(SolutionsShown::AtClose) => closed,
                Some(SolutionsShown::AtCompletion) => true,
            },
        attempts_left,
        rank_to_come: is_ranked && rank.is_none(),
        rank,
        ranked_attempt: read_rank
            .filter(|_| examination.settings.attempt_limit > 1)
            .map(|_| deciding),
        cut_label,
        closes_at: is_ranked
            .then(|| examination.settings.window.closes_at())
            .filter(|_| !closed),
        results,
    }))
}

#[utoipa::path(
    post,
    path = "/entry/attempts/{attempt}/candidate-session-tokens",
    operation_id = "issue_review_token",
    tag = "candidate",
    summary = "Review an attempt",
    description = "Once the entry's results are released, in an examination that lets its candidates read their \
                   responses, has the kernel issue a new candidate session token of a completed attempt of the \
                   entry, which revokes the earlier ones, and returns it with the kernel's base URL: with it the \
                   player shows each item with the candidate's response, and the correct responses when the \
                   examination lets its candidates read them.",
    params(("attempt" = id::AttemptId, Path, description = "The attempt, as a released result names it")),
    responses(
        (status = 200, description = "The kernel, the attempt, and its new candidate session token", body = AttemptAccess),
        (status = 404, description = "No completed attempt of the entry whose result is not cancelled has the identifier: `not_found`"),
        (status = 409, description = "No result of the entry is released, or the examination lets its candidates read none: `results_not_released`; or it lets them read the score alone: `attempt_not_reviewable`"),
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn review(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
    named: Result<PathId<id::AttemptId>, ApiError>,
) -> Result<Json<AttemptAccess>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let PathId(id) = named?;
    let attempt = AttemptId::from(id.to_string());
    let organization = bearer.organization;
    let (entry, examination) = released(&mut transaction, bearer.token.entry).await?;
    if !examination.settings.candidates_read.responses() {
        return Err(ApiError::new(
            Code::AttemptNotReviewable,
            "the examination lets its candidates read their score alone",
        ));
    }
    // A token of an attempt that is open is given with its admission alone.
    entries::list_attempts_of(&mut transaction, entry.id)
        .await?
        .into_iter()
        .find(|made| made.id == attempt && made.completed && !made.cancelled())
        .ok_or_else(|| {
            ApiError::not_found(format!("the entry has no result of the attempt {id}"))
        })?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let issued = client
        .issue_candidate_session_token(&attempt, EarlierTokens::Revoked)
        .await
        .map_err(|error| kernel::failure(&error))?;
    Ok(Json(AttemptAccess {
        kernel_url: state.kernel.url().as_url().to_string(),
        attempt,
        candidate_session_token: issued.token.0,
    }))
}

/// The comments that the candidate of `entry`, of `examination`, reads beside
/// the results of its attempts `admitted`, by attempt: none beside a result
/// that they have still to keep or cancel, which they choose by its scores
/// alone.
async fn comments_read(
    transaction: &mut PgConnection,
    examination: &Examination,
    entry: EntryId,
    admitted: &[AdmittedAttempt],
) -> Result<BTreeMap<AttemptId, Vec<MarkerComments>>, ApiError> {
    let mut comments: BTreeMap<AttemptId, Vec<MarkerComments>> = BTreeMap::new();
    if !examination.settings.marker_comments_shown {
        return Ok(comments);
    }
    for shown in marks::list_shown(transaction, entry, examination.settings.marking).await? {
        comments
            .entry(shown.attempt)
            .or_default()
            .push(MarkerComments {
                number: shown.number,
                comments: shown.comments,
                score_corrected: shown.corrected,
            });
    }
    for attempt in admitted {
        if choices::awaits_choice(examination, attempt) {
            comments.remove(&attempt.id);
        }
    }
    Ok(comments)
}

/// When each of `results`, of the `examination` of `organization`, that is
/// final and gained a revision after `released_at` was last corrected since
/// ([`revisions::last_correction`]), by attempt, as its revisions say; none
/// where nothing that its candidate reads of a score changed.
async fn corrected_since(
    reader: (&ApiState, &Client),
    (organization, examination): (OrganizationId, &Examination),
    results: &Results,
    released_at: Option<OffsetDateTime>,
) -> Result<BTreeMap<AttemptId, OffsetDateTime>, ApiError> {
    let mut corrected = BTreeMap::new();
    let Some(released_at) = released_at else {
        return Ok(corrected);
    };
    let failed = |error| kernel::failure(&error);
    let revised = results.iter().filter(|(_, result)| {
        result.standing == Standing::Final && result.revision > 1 && result.revised_at > released_at
    });
    for (attempt, result) in revised {
        let revisions = revisions::read_before(reader.1, attempt, result.revision + 1).await;
        let revisions = revisions.map_err(failed)?;
        let scored_by = revisions
            .iter()
            .map(|made| made.scored_test_version)
            .collect();
        let versions = ScoringVersions::describe(reader, organization, examination, scored_by);
        let versions = versions.await.map_err(failed)?;
        let read = revisions.iter().map(|made| {
            let described = versions.numbered(made.scored_test_version);
            let (outcomes, unsettled) = (&made.test_outcomes, &made.unsettled_outcomes);
            let read = outcomes_read(described, outcomes, unsettled, &[]);
            (made.revised_at, read)
        });
        let last = revisions::last_correction(read, released_at);
        corrected.extend(last.map(|at| (attempt.clone(), at)));
    }
    Ok(corrected)
}

/// The entry `entry`, of the organisation `transaction` acts for, with its
/// examination, when its candidate may read its results; refused with 409
/// and `results_not_released` otherwise.
async fn released(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<(Entry, Examination), ApiError> {
    let entry = entries::load(transaction, entry)
        .await?
        .ok_or_else(not_released)?;
    let examination = examinations::load(transaction, entry.examination)
        .await?
        .ok_or_else(not_released)?;
    if admission::results_readable(&entry, &examination) {
        Ok((entry, examination))
    } else {
        Err(not_released())
    }
}

/// The refusal of a candidate who may read no result of their entry.
fn not_released() -> ApiError {
    ApiError::new(
        Code::ResultsNotReleased,
        "no result of the entry is released for its candidate to read",
    )
}

/// A result a candidate reads: the examination's title, when the attempt
/// completed, where its result stands, and the outcomes the examination
/// names for its candidates.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateResult {
    /// The attempt.
    #[schema(value_type = id::AttemptId)]
    attempt: AttemptId,
    /// The examination's title.
    examination_title: String,
    /// When the attempt completed.
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    /// Where the result stands: `final`, or what it awaits: the end of a
    /// rescoring with `awaiting_rescoring`, a mark with `awaiting_marking`,
    /// another score, such as that of an interview, with `awaiting_outcome`,
    /// or the scores over everyone in the examination with
    /// `awaiting_cohort_scores`. Never `cancelled`, which no candidate reads.
    status: Standing,
    /// The outcomes the test declares for candidates, in its order, 20 at
    /// most: those that hold a value, and those that rest on a score still
    /// awaited. Where the test declares none, its `SCORE`, if it declares
    /// one.
    outcomes: Vec<CandidateOutcome>,
    /// When what its candidate reads of a score, its value, its bounds, or the
    /// least that passes, last changed after the release, or a score came or
    /// went that nobody awaited; absent where none did, and while the result is
    /// not final.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    corrected_at: Option<OffsetDateTime>,
    /// Whether a failure of the CAT engine that chose its items ended a part
    /// of it early.
    cut_short: bool,
    /// Whether staff ended the attempt for misconduct, and none has lifted
    /// that since.
    terminated: bool,
    /// The comments on each response that a person marked, in the order the
    /// attempt presented them, in an examination whose candidates read them:
    /// those of the marks that its scores rest on, and where their markers
    /// were told so; absent when there is none, and in a result whose
    /// candidate chooses whether to cancel it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    marker_comments: Vec<MarkerComments>,
    /// The number of its score report, which
    /// `POST /v1/entry/reports/{report_number}/document` downloads, in an
    /// examination whose results are issued as reports, once one is issued,
    /// while the result is final.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    report_number: Option<String>,
    /// The report that this one took the place of, which holds no more, if
    /// any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    report_replaces: Option<Replaced>,
    /// Why it has no score report, in an examination whose results are
    /// issued as reports.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    report_absence: Option<ReportAbsence>,
}

impl CandidateResult {
    /// The entity tag of what the choice to keep or cancel it is made on: its
    /// outcomes.
    pub(super) fn entity_tag(&self) -> EntityTag {
        EntityTag::of_value(&(&self.attempt, &self.outcomes))
    }
}

/// The comments of the markers of one response, which its candidate reads.
#[derive(Debug, Serialize, ToSchema)]
struct MarkerComments {
    /// The question's number in the examination's test, unless each attempt
    /// may be given its questions in an order of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// Each as plain text, in the order the marks were given: of two marks,
    /// that of the higher, or both where they are equal or their mean counts,
    /// and of an adjudicated response the adjudicator's.
    #[schema(min_items = 1, max_items = 2)]
    comments: Vec<String>,
    /// Whether a score of the response was corrected after they were written.
    score_corrected: bool,
}

/// An outcome a candidate reads: one of single cardinality that the test
/// declares for them, by a `view` that names `candidate`, or the `SCORE` of a
/// test that declares none so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct CandidateOutcome {
    /// The outcome's identifier, such as `SCORE`.
    pub(crate) identifier: String,
    /// The label the test gives it, its `interpretation`, in the language
    /// its author writes in, or else its identifier, cut where it is longer
    /// than 200 characters; absent for what the candidate's interface labels
    /// in its own language: the `SCORE` of a test that names no outcome for
    /// candidates, and a boolean `PASS` that the test gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) label: Option<String>,
    /// Its value, in the JSON binding of QTI values; absent while it rests on
    /// a score still awaited, and NULL in a result that has no score.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = provatia_api::QtiValue, required = false, nullable = false)]
    pub(crate) value: Option<Value>,
    /// The least value the test declares it normally takes, if it does and that is
    /// not 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) minimum: Option<f64>,
    /// The greatest value the test declares it normally takes, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) maximum: Option<f64>,
    /// The least value that passes, where the test declares one, its
    /// `mastery-value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) pass_score: Option<f64>,
    /// With how many candidates of the examination the value compares, where it
    /// is a standardised cohort score.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) compared_with: Option<u32>,
}

impl CandidateOutcome {
    /// Whether it says anything of the candidate: `false` for one whose value
    /// is NULL.
    pub(crate) fn has_value(&self) -> bool {
        self.value.as_ref().is_some_and(|value| *value != null())
    }
}

/// NULL, in the JSON binding of QTI values.
fn null() -> Value {
    json!({ "base": null })
}

/// The outcomes a candidate reads of a result at most, which the one page of
/// a score report holds with the longest labels.
pub(crate) const MAX_OUTCOMES_READ: usize = 20;

/// The outcome a candidate reads of a test that names none for candidates.
const SCORE: &str = "SCORE";

/// The view of the outcomes a candidate reads.
const CANDIDATE: &str = "candidate";

/// The outcomes the candidates of an examination of the test `described` read,
/// each with its label, in order (`specs/platform/results-release` "Outcomes
/// candidates read"): those of single cardinality whose `view` names
/// `candidate`, each labelled by its `interpretation` or its identifier, or
/// else its `SCORE`, if it declares one, as interpretation INT-102 of the
/// conformance suite reads QTI. That `SCORE`, and a boolean [`PASS`] without
/// an `interpretation`, have no label.
pub(crate) fn outcomes_for_candidates(
    described: &ContentDescription,
) -> Vec<(QtiIdentifier, Option<String>)> {
    let for_candidates: Vec<_> = described
        .outcomes
        .iter()
        .filter(|outcome| {
            outcome.cardinality == Cardinality::Single
                && outcome
                    .view
                    .as_ref()
                    .is_some_and(|views| views.iter().any(|view| view == CANDIDATE))
        })
        .map(|outcome| {
            let says_passed =
                outcome.identifier.as_str() == PASS && outcome.base_type == Some(BaseType::Boolean);
            let identifier = (!says_passed).then(|| shortened(outcome.identifier.as_str()));
            let label = label_of(outcome).or(identifier);
            (outcome.identifier.clone(), label)
        })
        .collect();
    if !for_candidates.is_empty() {
        return for_candidates;
    }
    described
        .outcome(SCORE)
        .map(|score| (score.identifier.clone(), None))
        .into_iter()
        .collect()
}

/// The least value `declared` normally takes, where it says one that is not
/// 0: from there on its value is no share of its maximum.
pub(crate) fn least(declared: &OutcomeDescription) -> Option<f64> {
    declared.minimum.filter(|least| *least != 0.0)
}

/// The outcomes candidates read of a result of the test `described` that ask
/// for a least score, without a value.
pub(crate) fn outcomes_to_pass(described: &ContentDescription) -> Vec<CandidateOutcome> {
    let read = outcomes_for_candidates(described).into_iter();
    read.map(|(identifier, label)| declared(described, &identifier, label))
        .filter(|outcome| outcome.pass_score.is_some())
        .take(MAX_OUTCOMES_READ)
        .collect()
}

/// The outcome `identifier` of the test `described`, which candidates read by
/// `label`, as it is declared.
fn declared(
    described: &ContentDescription,
    identifier: &QtiIdentifier,
    label: Option<String>,
) -> CandidateOutcome {
    let declared = described.outcome(identifier.as_str());
    CandidateOutcome {
        value: None,
        minimum: declared.and_then(least),
        maximum: declared.and_then(|outcome| outcome.maximum),
        pass_score: declared.and_then(|outcome| outcome.mastery),
        compared_with: None,
        identifier: identifier.as_str().to_owned(),
        label,
    }
}

/// What a candidate reads of a result of the test `described` whose outcomes
/// are `outcomes`, of which `unsettled` rest on a score still awaited
/// (`specs/platform/results-release` "Scores without a value"), and with how
/// many others `compared` says that each standardised one compares.
pub(crate) fn outcomes_read(
    described: &ContentDescription,
    outcomes: &Values,
    unsettled: &[QtiIdentifier],
    compared: &[Compared],
) -> Vec<CandidateOutcome> {
    let settled = |identifier: &_| super::settled(outcomes, unsettled, identifier);
    let is_told = |identifier: &_| unsettled.contains(identifier) || settled(identifier).is_some();
    let read = outcomes_for_candidates(described);
    // A result without any score would say nothing of what is missing.
    let has_none = !read.iter().any(|(identifier, _)| is_told(identifier));
    read.into_iter()
        .filter(|(identifier, _)| has_none || is_told(identifier))
        .map(|(identifier, label)| {
            let value = settled(&identifier).map(|value| value.0.clone());
            let of_target = (compared.iter()).find(|of| of.target.as_str() == identifier.as_str());
            CandidateOutcome {
                compared_with: value.as_ref().and(of_target).map(|of| of.candidates),
                value: value.or_else(|| has_none.then(null)),
                ..declared(described, &identifier, label)
            }
        })
        .take(MAX_OUTCOMES_READ)
        .collect()
}

/// The results a candidate reads, of `examination`: each completed attempt of
/// `admitted`, those that their entry made, whose result, as [`read_described`]
/// gave it with the versions that scored it, is not cancelled, and, where the
/// examination issues score reports, its issued one in `reported`, by attempt.
pub(super) fn candidate_results(
    examination: &Examination,
    (versions, mut results): (&ScoringVersions, Results),
    (admitted, reported): (
        Vec<AdmittedAttempt>,
        Option<&BTreeMap<AttemptId, IssuedReport>>,
    ),
    compared: &[Compared],
) -> Vec<CandidateResult> {
    super::numbered(admitted, &mut results)
        .into_iter()
        .filter_map(|numbered| Some((numbered.attempt, numbered.result?)))
        .filter(|(_, result)| result.standing != Standing::Cancelled)
        .map(|(attempt, result)| {
            // One issued before may hold a value that counts no more.
            let is_final = result.standing == Standing::Final;
            let report = reported.map(|issued| issued.get(&attempt.id).filter(|_| is_final));
            let described = versions.of(&result);
            let outcomes = outcomes_read(described, &result.outcomes, &result.unsettled, compared);
            CandidateResult {
                report_number: report.flatten().map(|issued| issued.number.clone()),
                report_replaces: report.flatten().and_then(|issued| issued.replaces.clone()),
                report_absence: report.and_then(|report| {
                    if attempt.terminated {
                        Some(ReportAbsence::Terminated)
                    } else if is_final && !outcomes.iter().any(CandidateOutcome::has_value) {
                        Some(ReportAbsence::NoScore)
                    } else {
                        report.is_none().then_some(ReportAbsence::Pending)
                    }
                }),
                attempt: attempt.id,
                examination_title: examination.settings.title.clone().into(),
                completed_at: result.completed_at,
                status: result.standing,
                outcomes,
                corrected_at: None,
                cut_short: !result.sections_cut_short.is_empty(),
                terminated: attempt.terminated,
                marker_comments: Vec::new(),
            }
        })
        .collect()
}
