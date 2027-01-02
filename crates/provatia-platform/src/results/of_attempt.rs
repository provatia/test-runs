//! The result of one attempt, read with `results:read`, and what the attempt
//! asked and its candidate answered, for whoever may read that.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use provatia_api::{Tagged, from_path};
use provatia_kernel_client::{
    Answer, AttemptResult, Client, ExternalScored, HeldFile, ItemResult, QtiIdentifier, QtiValue,
    RoleView,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::answers::name_choices;
use super::candidate::{CandidateOutcome, outcomes_read};
use super::choices;
use super::endpoints::{TestOutcome, identifiers, outcomes};
use super::outcomes::{EngineOutcome, entity_tag};
use super::ranks::{self, Computed, Placed};
use super::rescorings::NotRescored;
use super::revisions::{self, Revision};
use super::standing::{item_counts, settle_items};
use super::{Standing, rescored_versions, settle};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{authorized, authorized_either};
use crate::api::kernel::{self, ShownStimulus};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::candidates;
use crate::cohort_scoring;
use crate::content::outcome_labels::label_of;
use crate::content::readings;
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryState, Hold};
use crate::examinations::offered_test::described;
use crate::examinations::withdrawals::{self, Withdrawal};
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::{
    AttemptId, EntryId, ExaminationId, FileId, ItemId, OrganizationId, ResponseToMarkId,
};
use crate::invigilation::interventions::{self, Act, liftings};
use crate::marking;
use crate::marking::marks::endpoints::MarksOfResponse;
use crate::records::Actor;
use crate::records::event_type::EventType;
use crate::score_reports;
use crate::state::ApiState;

/// An item of a result.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct ItemOfResult {
    /// The item's key, as the examination's test names it.
    key: String,
    /// The number of the item's first question, as the candidate saw it;
    /// absent for an item that holds none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    pub(super) number: Option<u32>,
    /// The number of its last question, where it holds several.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 2)]
    pub(super) last_number: Option<u32>,
    /// The item.
    #[schema(value_type = ItemId)]
    pub(super) item: provatia_kernel_client::ItemId,
    /// The version of the item that scored it, or would have.
    #[schema(minimum = 1)]
    pub(super) version: u32,
    /// The version that the candidate was given.
    #[serde(skip)]
    pub(super) delivered_version: u32,
    /// Whether the candidate opened it. One they did not holds no outcome.
    pub(super) opened: bool,
    /// The greatest score the version declares that it normally gives, if it
    /// does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) maximum: Option<f64>,
    /// Whether the answer is right; absent for an item without a correct
    /// response, for one annulled, and while its `SCORE` is awaited.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) correct: Option<bool>,
    /// Whether it is annulled, so that the candidate has its `maximum`,
    /// whatever they answered, opened or not.
    pub(super) annulled: bool,
    /// The last rescoring of the item, where it left the score as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    not_rescored: Option<NotRescored>,
    /// The item's outcomes, by identifier, each in the JSON binding of QTI
    /// values, but those that rest on a score still awaited, which the kernel
    /// counts as 0.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>)]
    outcomes: BTreeMap<String, Value>,
    /// The response to mark it is, for an item whose outcomes markers give,
    /// by which its marks are read and its scores corrected.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    response: Option<ResponseToMarkId>,
    /// What markers gave the response to mark, with `marks:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    marks: Option<MarksOfResponse>,
    /// What the item says that the outcomes mean which markers give it, by
    /// identifier, where they give several: the `interpretation` of each that
    /// has one. Given with `marks`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    marked_labels: Option<BTreeMap<String, String>>,
    /// The time the candidate spent on it, in seconds.
    #[schema(minimum = 0)]
    duration: f64,
    /// Its title. Like the labels, the responses, the correct responses, and
    /// the comment, it is given to a request that reads the answers alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) title: Option<String>,
    /// The labels of the choices chosen, as the candidate saw them, of an
    /// item opened whose only interaction is a choice with labels. In the
    /// result of one attempt, the options of an item without labels that asks
    /// for one response stand as `GET
    /// /v1/examinations/{examination}/results/answers` names them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) chosen_labels: Option<Vec<String>>,
    /// The labels of its right choices.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) correct_labels: Option<Vec<String>>,
    /// The correct responses of an item opened, by response identifier, each
    /// in the JSON binding of QTI values, NULL where it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    pub(super) correct_responses: Option<BTreeMap<String, Value>>,
    /// The candidate's responses to an item opened, by response identifier,
    /// each in the JSON binding of QTI values; a file is named by its `id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    pub(super) responses: Option<BTreeMap<String, Value>>,
    /// The comment the candidate saved on the item, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    comment: Option<String>,
}

impl ItemOfResult {
    /// The item `answer` tells of, which the result holds as `recorded` once
    /// opened, whose response to mark is `response`, when markers give its
    /// outcomes, with what they gave, `marks`, and with what it asked and how
    /// it was answered when `with_answers` holds.
    fn new(
        answer: Answer,
        recorded: Option<ItemResult>,
        (response, marks): (Option<ResponseToMarkId>, Option<MarksOfResponse>),
        with_answers: bool,
    ) -> Self {
        let mut item = Self {
            key: answer.key,
            number: answer.number,
            last_number: answer.last_number,
            item: answer.item,
            version: answer.version,
            delivered_version: (recorded.as_ref())
                .map_or(answer.version, |recorded| recorded.delivered_version),
            opened: answer.opened,
            maximum: answer.maximum_score,
            correct: answer.correct,
            annulled: false,
            not_rescored: None,
            outcomes: BTreeMap::new(),
            response,
            marks,
            marked_labels: None,
            duration: 0.0,
            title: None,
            chosen_labels: None,
            correct_labels: None,
            correct_responses: None,
            responses: None,
            comment: None,
        };
        if with_answers {
            item.title = Some(answer.title);
            item.chosen_labels = answer.chosen_labels;
            item.correct_labels = answer.correct_labels;
            item.correct_responses = answer.correct_responses.map(by_identifier);
        }
        if let Some(mut recorded) = recorded {
            let awaited = recorded.unsettled_outcomes;
            recorded
                .outcomes
                .retain(|outcome, _| !awaited.contains(outcome));
            item.not_rescored = recorded.left_out.map(NotRescored::from);
            item.outcomes = by_identifier(recorded.outcomes);
            item.duration = recorded.duration;
            item.responses = with_answers.then(|| by_identifier(recorded.responses));
            item.comment = recorded.comment.filter(|_| with_answers);
        }
        item
    }
}

impl ItemOfResult {
    /// What it earned, before the test weighs it: all of its points where it
    /// is annulled, 0 where it was never opened, and `None` while a score is
    /// awaited.
    pub(super) fn points(&self) -> Option<f64> {
        if self.annulled {
            return self.maximum;
        }
        if !self.opened {
            return Some(0.0);
        }
        QtiValue(self.outcomes.get("SCORE")?.clone()).number()
    }
}

/// `values` as the API writes them.
fn by_identifier(values: BTreeMap<QtiIdentifier, QtiValue>) -> BTreeMap<String, Value> {
    values
        .into_iter()
        .map(|(identifier, value)| (identifier.as_str().to_owned(), value.0))
        .collect()
}

/// The result of an attempt.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ResultOfOneAttempt {
    /// The attempt.
    attempt: AttemptId,
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    examination_title: String,
    /// The title of the test it offers.
    test_title: String,
    /// The number of the version of the test it offers.
    #[schema(minimum = 1)]
    test_version: u32,
    /// The entry that made the attempt.
    entry: EntryId,
    /// The candidate's name.
    name: String,
    /// The candidate's reference.
    reference: String,
    /// Each completed attempt of the entry, this one too, in the order they
    /// started.
    attempts: Vec<NumberedAttempt>,
    /// When the attempt completed: at the request that ended it, or, where
    /// its time or the end of its examination did, at that moment, however
    /// late the kernel came to it.
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    /// When the entry's results were released, if they were.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    released_at: Option<OffsetDateTime>,
    /// Who released them, if they were: the identifier of a staff member or of
    /// a platform credential; absent where the assessment platform did, as each
    /// attempt was completed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    released_by: Option<String>,
    /// Who holds them back, or did until their release, if anyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    hold: Option<Hold>,
    /// Whether a request terminated the attempt, the measure for misconduct,
    /// and none has lifted that since.
    terminated: bool,
    /// Whether the entry is withdrawn, by a request or by a move to another
    /// examination: its candidate reads no result.
    withdrawn: bool,
    /// Each withdrawal and reinstatement of the entry that a request asked
    /// for, the earliest first.
    withdrawals: Vec<Withdrawal>,
    /// Each termination of the attempt that a request asked for, and then the
    /// lifting of it, if any.
    terminations: Vec<RecordedTermination>,
    /// Where the result stands.
    status: Standing,
    /// Whether the candidate may still cancel it, until they keep it or the
    /// examination closes.
    cancellable: bool,
    /// The outcomes that the candidate reads once the result is released, in
    /// an examination whose candidates read theirs, as
    /// `GET /v1/entry/results` gives them: without a value while one rests on
    /// a score still awaited.
    candidate_outcomes: Vec<CandidateOutcome>,
    /// The entry's rank, in an examination that ranks its entries, where this
    /// attempt decides it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    rank: Option<Placed>,
    /// The number of its issued score report, by which anyone looks it up, in
    /// an examination that issues them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    report_number: Option<String>,
    /// The test's outcomes.
    outcomes: Vec<TestOutcome>,
    /// Each outcome of the test that its CAT engine sets, awaited or not,
    /// which `PUT /v1/attempts/{attempt}/result/outcomes/{outcome}` gives.
    engine_outcomes: Vec<EngineOutcome>,
    /// The QTI identifier of each adaptive section that ended with the items
    /// presented so far, since its CAT engine failed for the whole retry
    /// period, in the order cut.
    sections_cut_short: Vec<String>,
    /// Each revision of the result, the current one last.
    revisions: Vec<Revision>,
    /// Each item the attempt was given, opened or not, in the order of the
    /// numbers the candidate saw.
    items: Vec<ItemOfResult>,
}

/// A termination of an attempt, the measure for misconduct, or its lifting.
#[derive(Debug, Serialize, ToSchema)]
struct RecordedTermination {
    /// Which of the two: `attempt.terminated` or
    /// `attempt.termination_lifted`.
    #[serde(rename = "type")]
    #[schema(value_type = String)]
    kind: EventType,
    /// Who asked for it: the identifier of a staff member or of a platform
    /// credential.
    #[schema(value_type = String)]
    actor: Actor,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// Why.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
}

impl RecordedTermination {
    /// Those of `attempt`, of `entry`, of the organisation `transaction` acts
    /// for.
    async fn list(
        transaction: &mut PgConnection,
        entry: EntryId,
        attempt: &provatia_kernel_client::AttemptId,
    ) -> Result<Vec<Self>, sqlx::Error> {
        let asked = interventions::list_recorded(transaction, &[entry]).await?;
        let lifted = liftings::list(transaction, &[entry]).await?;
        let terminated = (asked.into_iter())
            .filter(|asked| asked.act == Act::Terminate && asked.attempt == *attempt)
            .map(|asked| Self {
                kind: EventType::AttemptTerminated,
                actor: asked.actor,
                occurred_at: asked.asked_at,
                reason: asked.stated_reason,
            });
        let lifted = (lifted.into_iter())
            .filter(|lifted| lifted.attempt == *attempt)
            .map(|lifted| Self {
                kind: EventType::AttemptTerminationLifted,
                actor: lifted.actor,
                occurred_at: lifted.lifted_at,
                reason: Some(lifted.reason),
            });
        Ok(terminated.chain(lifted).collect())
    }
}

/// A completed attempt among those of its entry.
#[derive(Debug, Serialize, ToSchema)]
struct NumberedAttempt {
    /// The attempt.
    #[schema(value_type = AttemptId)]
    attempt: provatia_kernel_client::AttemptId,
    /// Its number, those not completed counted too.
    #[schema(minimum = 1)]
    number: usize,
    /// Whether the entry is ranked by it.
    ranked: bool,
}

impl NumberedAttempt {
    /// Those of `admitted`, the attempts of an entry that is ranked as
    /// `computed` has it.
    fn list(admitted: &[AdmittedAttempt], computed: Option<&Computed>) -> Vec<Self> {
        (1..)
            .zip(admitted)
            .filter(|(_, admitted)| admitted.completed)
            .map(|(number, AdmittedAttempt { id, .. })| Self {
                attempt: id.clone(),
                number,
                ranked: computed.is_some_and(|computed| computed.placed.attempt == *id),
            })
            .collect()
    }
}

impl ResultOfOneAttempt {
    /// The rank of its entry, where this attempt decides it.
    pub(crate) fn rank(&self) -> Option<&Placed> {
        self.rank.as_ref()
    }

    /// The result as its candidate may be handed it, whatever their
    /// examination lets them read and whoever is still to take it.
    pub(crate) fn without_right_answers(mut self) -> Self {
        for item in &mut self.items {
            item.correct_labels = None;
            item.correct_responses = None;
        }
        self
    }

    /// Each file the candidate uploaded as a response, by a name that no other
    /// attempt's has, with the extension of the one they gave it.
    pub(crate) fn uploads(&self) -> Vec<(String, provatia_kernel_client::FileId)> {
        self.items
            .iter()
            .filter_map(|item| item.responses.as_ref())
            .flat_map(BTreeMap::values)
            .flat_map(|value| QtiValue(value.clone()).files().collect::<Vec<_>>())
            .map(|HeldFile { id, name }| {
                let extension = name.as_deref().and_then(kernel::extension);
                let ending = extension.map(|extension| format!(".{extension}"));
                let ending = ending.unwrap_or_default();
                (format!("{}-{}{ending}", self.attempt, id.as_str()), id)
            })
            .collect()
    }
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result",
    operation_id = "get_result",
    tag = "results",
    summary = "Retrieve the result of an attempt",
    description = "The result of a completed attempt, as the kernel holds it now: its status, the outcomes its \
                   candidate reads, its rank, all the test's outcomes, when the entry's results were released and by \
                   whom, whether the entry is withdrawn, with each withdrawal and reinstatement, whether the attempt \
                   was terminated, with who did it or lifted it, when, and why, its revisions, and each item the \
                   attempt was given, with whether it was opened and answered right, its outcomes, its greatest \
                   score, and the time spent on it. A request that also has `content:read` or, once the examination \
                   is closed, `results:release` is given each item's title, the responses, the correct ones, and the \
                   candidate's comment, and the audit trail holds that it read the test, as `content.read`; one that \
                   also has `marks:read` is given what markers gave each response they marked.",
    params(("attempt" = AttemptId, Path, description = "The attempt, completed")),
    responses(
        (status = 200, description = "The result", body = ResultOfOneAttempt, headers(
            ("ETag" = String, description = "The entity tag of what giving one of its `engine_outcomes` is made on"),
        )),
        (status = 404, description = "No attempt of an examination of the organisation has the identifier, it names another type, or the attempt is not completed: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(id): PathId<AttemptId>,
) -> Result<Tagged<ResultOfOneAttempt>, ApiError> {
    let attempt = provatia_kernel_client::AttemptId::from(id.to_string());
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let unknown = || ApiError::not_found(format!("no completed attempt is {id}"));
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ResultsRead).await?;
    let HeldAttempt {
        entry,
        examination,
        admitted,
        attempt: held_attempt,
    } = held_attempt(&mut transaction, &attempt)
        .await?
        .ok_or_else(unknown)?;
    let record = candidates::load(&mut transaction, entry.candidate_record)
        .await?
        .ok_or_else(unknown)?;
    let computed = ranks::list(&mut transaction, [(entry.id, admitted.as_slice())])
        .await?
        .remove(&entry.id);
    let attempts = NumberedAttempt::list(&admitted, computed.as_ref());
    let cancellable =
        held_attempt.chosen.is_none() && choices::is_open(&examination, &held_attempt);
    let rank = computed.filter(|computed| computed.placed.attempt == attempt);
    let releaser = entries::load_releaser(&mut transaction, entry.id).await?;
    let mut reports = if examination.settings.score_reports {
        score_reports::endpoints::load_of_entry(&mut transaction, entry.id).await?
    } else {
        BTreeMap::new()
    };
    let withdrawals = withdrawals::list(&mut transaction, &[entry.id]).await?;
    let terminations = RecordedTermination::list(&mut transaction, entry.id, &attempt).await?;
    let asked = rescored_versions::list(&mut transaction, examination.id).await?;
    let compared = cohort_scoring::list_compared(&mut transaction, &examination).await?;
    let marked = marking::list_by_attempt(&mut transaction, &attempt).await?;
    let marks = load_marks(&mut transaction, &marked, &held).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let (mut result, answers) = read_answered(&client, (&examination, &held_attempt))
        .await?
        .ok_or_else(unknown)?;
    let (test, test_version) = examination.settings.tested();
    let scored_by = (&test, result.scored_test_version);
    let failed = |error| kernel::failure(&error);
    let read = (&state, &client, organization);
    let (offered, description, (earlier, rescorings)) = tokio::try_join!(
        described(&state, &client, organization, &examination),
        state.descriptions.of_test(&client, organization, scored_by),
        rescored_versions::read(read, (&attempt, &test), &result, &asked),
    )
    .map_err(failed)?;
    // What each made of the result stays true where it counts no more.
    let revisions = revisions::list((&earlier, &result), &description, &asked, rescorings);
    let rules = state.kernel.rules(&client, organization);
    let status = settle(&mut result, &examination, &held_attempt, rules);
    let status = status.await.map_err(failed)?;
    let with_answers = reads_answers(&held, &examination);
    if with_answers {
        let key = (&test, test_version);
        readings::record(&state, &authenticated, Scope::ResultsRead, key).await?;
    }
    let awaited = &result.unsettled_outcomes;
    let read_rank = examination.settings.rank.as_ref();
    let beside = (status, &result.test_outcomes);
    let rank = rank.and_then(|computed| computed.beside_one(read_rank, beside));
    let cohort_scores = &examination.settings.cohort_scores;
    let tag = entity_tag(&result, &description, cohort_scores);
    let mut view = ResultOfOneAttempt {
        attempt: id,
        examination: examination.id,
        examination_title: examination.settings.title.into(),
        test_title: offered.title.clone(),
        test_version,
        entry: entry.id,
        name: record.name,
        reference: record.reference,
        attempts,
        completed_at: result.completed_at,
        released_at: entry.released_at,
        released_by: releaser.map(|releaser| releaser.to_string()),
        hold: entry.hold.0,
        terminated: held_attempt.terminated,
        withdrawn: entry.state == EntryState::Withdrawn,
        withdrawals,
        terminations,
        status,
        cancellable,
        candidate_outcomes: outcomes_read(&description, &result.test_outcomes, awaited, &compared),
        rank,
        report_number: reports.remove(&attempt).map(|report| report.number),
        outcomes: outcomes(&result.test_outcomes, awaited, &description),
        engine_outcomes: EngineOutcome::list(&result, &description, cohort_scores),
        sections_cut_short: identifiers(&result.sections_cut_short),
        revisions,
        items: items(answers, result, (&marked, marks), with_answers),
    };
    label_marked(&state, (&client, organization), &marked, &mut view.items).await?;
    name_choices(&client, &mut view.items).await?;
    Ok(Tagged::new(tag, view))
}

/// What markers gave each of `marked`, for a request whose scopes are `held`
/// and read marks, and nothing for another.
async fn load_marks(
    transaction: &mut PgConnection,
    marked: &[marking::HeldResponse],
    held: &[Scope],
) -> Result<HashMap<ResponseToMarkId, MarksOfResponse>, sqlx::Error> {
    if held.contains(&Scope::MarksRead) {
        MarksOfResponse::load_of_each(transaction, marked).await
    } else {
        Ok(HashMap::new())
    }
}

/// Gives each of `items` with the marks of one of `marked`, of
/// `organization`, on several outcomes what the item says these mean.
async fn label_marked(
    state: &ApiState,
    (client, organization): (&Client, OrganizationId),
    marked: &[marking::HeldResponse],
    items: &mut [ItemOfResult],
) -> Result<(), ApiError> {
    for item in items.iter_mut().filter(|item| item.marks.is_some()) {
        let response = marked.iter().find(|response| response.key == item.key);
        let Some(outcomes) = response.map(|response| &response.outcomes) else {
            continue;
        };
        if outcomes.len() < 2 {
            continue;
        }
        let described = state
            .descriptions
            .of_item(client, organization, (&item.item, item.version))
            .await
            .map_err(|error| kernel::failure(&error))?;
        let labels = outcomes.iter().filter_map(|identifier| {
            Some((
                identifier.clone(),
                label_of(described.outcome(identifier)?)?,
            ))
        });
        item.marked_labels = Some(labels.collect());
    }
    Ok(())
}

/// The result of `attempt`, of `examination`, as the kernel holds it, and its
/// answers, without what counts no more of its items and of these; `None` of
/// an attempt that is not completed, or erased since.
async fn read_answered(
    client: &Client,
    (examination, attempt): (&Examination, &AdmittedAttempt),
) -> Result<Option<(AttemptResult, Vec<Answer>)>, ApiError> {
    let (result, answers) = tokio::join!(
        client.get_result(&attempt.id),
        client.get_result_answers(&attempt.id),
    );
    let (Some(mut result), Some(mut answers)) =
        (kernel::if_held(result)?, kernel::if_held(answers)?)
    else {
        return Ok(None);
    };
    settle_items(&mut result.items, examination, attempt);
    for answer in &mut answers {
        if !item_counts(examination, attempt, &answer.key) {
            answer.correct = None;
        }
    }
    Ok(Some((result, answers)))
}

/// The items of the result of `attempt`, of `examination`, as
/// [`ResultOfOneAttempt`] has them, without what markers gave; `None` as
/// [`read_answered`] gives it.
pub(super) async fn answered_items(
    client: &Client,
    of: (&Examination, &AdmittedAttempt),
    with_answers: bool,
) -> Result<Option<Vec<ItemOfResult>>, ApiError> {
    let read = read_answered(client, of).await?;
    let no_marks = || (&[][..], HashMap::new());
    Ok(read.map(|(result, answers)| items(answers, result, no_marks(), with_answers)))
}

/// The items of `result`, each of `answers` with what the result recorded of
/// it, its response among those `marked`, and the `marks` given to that.
fn items(
    answers: Vec<Answer>,
    result: AttemptResult,
    (marked, mut marks): (
        &[marking::HeldResponse],
        HashMap<ResponseToMarkId, MarksOfResponse>,
    ),
    with_answers: bool,
) -> Vec<ItemOfResult> {
    let mut recorded: HashMap<String, ItemResult> = result
        .items
        .into_iter()
        .map(|item| (item.key.clone(), item))
        .collect();
    let responses: HashMap<&str, ResponseToMarkId> = marked
        .iter()
        .map(|response| (response.key.as_str(), response.id))
        .collect();
    answers
        .into_iter()
        .map(|answer| {
            let response = responses.get(answer.key.as_str()).copied();
            let given = response.and_then(|response| marks.remove(&response));
            let recorded = recorded.remove(&answer.key);
            ItemOfResult {
                annulled: (result.annulled_items.iter())
                    .any(|annulled| annulled.item == answer.item),
                ..ItemOfResult::new(answer, recorded, (response, given), with_answers)
            }
        })
        .collect()
}

/// Whether a request whose scopes are `held` reads what a result of
/// `examination` asked and how it was answered, the answer key with it: with
/// `content:read`, or as staff who release results, once no candidate can
/// meet a question any more.
pub(super) fn reads_answers(held: &[Scope], examination: &Examination) -> bool {
    held.contains(&Scope::ContentRead)
        || held.contains(&Scope::ResultsRelease) && examination.state == ExaminationState::Closed
}

/// An item of a result as the candidate answered it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AnsweredItem {
    /// The item's title.
    title: String,
    /// The kernel's base URL, against which the item's asset URLs, such as
    /// `/v1/assets/<grant>/…`, resolve.
    kernel_url: String,
    /// The item, as QTI XML, as the candidate saw it: where a person scores
    /// it, in the `scorer` view, with the scoring rubric of the version that
    /// scored it.
    markup: String,
    /// The shared stimuli the item presents.
    stimuli: Vec<ShownStimulus>,
    /// The candidate's responses, by response identifier, each in the JSON
    /// binding of QTI values; a file is named by its `id`.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>)]
    responses: BTreeMap<String, Value>,
    /// The item's outcomes, each with the greatest value the version that
    /// scored it declares it normally takes, if it does.
    outcomes: Vec<TestOutcome>,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/items/{item_key}",
    operation_id = "get_result_item",
    tag = "results",
    summary = "Retrieve an item of a result as it was answered",
    description = "An item a completed attempt presented, as the candidate saw it and answered it, one that a \
                   person scores with its scoring rubric, and its outcomes with their declared maxima. The operation \
                   needs `content:read` or, once the examination is closed, `results:release` besides \
                   `results:read`, and the audit trail holds who read the question, as `content.read`.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt, completed"),
        ("item_key" = String, Path, description = "The item's key, as the attempt's result names it"),
    ),
    responses(
        (status = 200, description = "The item", body = AnsweredItem),
        (status = 403, description = "the staff session or the platform credential lacks `results:read`, or both `content:read` and `results:release`: `missing_scope`"),
        (status = 404, description = "No completed attempt of an examination of the organisation has the identifier, its result names no such item, or the identifier names another type: `not_found`"),
        (status = 409, description = "The examination is not closed, and the request has no `content:read`: `examination_not_closed`"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["results:read", "content:read"]),
        ("platform_credential" = ["results:read", "content:read"]),
        ("staff_session" = ["results:read", "results:release"]),
        ("platform_credential" = ["results:read", "results:release"]),
    ),
)]
pub(crate) async fn get_item(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Json<AnsweredItem>, ApiError> {
    let Path((attempt, key)) = path?;
    let attempt: AttemptId = from_path(&attempt)?;
    let unknown =
        || ApiError::not_found(format!("no item of a completed attempt {attempt} is {key}"));
    let organization = authenticated.organization();
    let attempt = provatia_kernel_client::AttemptId::from(attempt.to_string());
    let (client, held) = with_answers(&state, &authenticated, &attempt, unknown).await?;
    let mut recorded = kernel::if_held(client.get_result_scores(&attempt).await)?
        .and_then(|result| result.items.into_iter().find(|item| item.key == key))
        .ok_or_else(unknown)?;
    if !item_counts(&held.examination, &held.attempt, &key) {
        recorded.unsettled_outcomes = recorded.outcomes.keys().cloned().collect();
    }
    let version = (&recorded.item, recorded.scored_version);
    let described = state
        .descriptions
        .of_item(&client, organization, version)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let by_a_person = Some(ExternalScored::Human);
    let is_marked = (described.outcomes.iter()).any(|o| o.external_scored == by_a_person);
    let view = if is_marked {
        RoleView::Scorer
    } else {
        RoleView::Candidate
    };
    let item = client
        .get_result_item(&attempt, &key, view)
        .await
        .map_err(|error| kernel::failure(&error))?;
    if is_marked {
        readings::record_with_guide(&state, &authenticated, Scope::ResultsRead, &recorded).await?;
    } else {
        let shown = (&recorded.item, recorded.delivered_version);
        readings::record(&state, &authenticated, Scope::ResultsRead, shown).await?;
    }
    Ok(Json(AnsweredItem {
        title: described.title.clone(),
        kernel_url: state.kernel.url().as_url().to_string(),
        markup: item.markup,
        stimuli: item.stimuli.into_iter().map(ShownStimulus::from).collect(),
        responses: by_identifier(item.responses),
        outcomes: outcomes(&recorded.outcomes, &recorded.unsettled_outcomes, &described),
    }))
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/files/{file}",
    operation_id = "get_result_file",
    tag = "results",
    summary = "Download a file of a result",
    description = "A file the candidate uploaded as a response of the completed attempt, in the media type the upload \
                   declared, as a download. The operation needs `content:read` or, once the examination is closed, \
                   `results:release` besides `results:read`.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt, completed"),
        ("file" = FileId, Path, description = "The file, as a response of the attempt's result names it"),
    ),
    responses(
        (status = 200, description = "The file, as a download", content(("*/*")), headers(
            ("Content-Disposition" = String, description = "`attachment`"),
        )),
        (status = 403, description = "the staff session or the platform credential lacks `results:read`, or both `content:read` and `results:release`: `missing_scope`"),
        (status = 404, description = "No response of a completed attempt of the identifier, of an examination of the organisation, is the file, or a path member names another type: `not_found`"),
        (status = 409, description = "The examination is not closed, and the request has no `content:read`: `examination_not_closed`"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["results:read", "content:read"]),
        ("platform_credential" = ["results:read", "content:read"]),
        ("staff_session" = ["results:read", "results:release"]),
        ("platform_credential" = ["results:read", "results:release"]),
    ),
)]
pub(crate) async fn get_file(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(attempt, file): PathIds<AttemptId, FileId>,
) -> Result<impl IntoResponse, ApiError> {
    let unknown = || ApiError::not_found(format!("no file of the attempt {attempt} is {file}"));
    let attempt = provatia_kernel_client::AttemptId::from(attempt.to_string());
    let file = provatia_kernel_client::FileId::from(file.to_string());
    let (client, _) = with_answers(&state, &authenticated, &attempt, unknown).await?;
    let result = kernel::if_held(client.get_result(&attempt).await)?.ok_or_else(unknown)?;
    if !result
        .items
        .iter()
        .flat_map(|item| item.responses.values())
        .flat_map(QtiValue::files)
        .any(|held| held.id == file)
    {
        return Err(unknown());
    }
    kernel::download(&client, &file).await
}

/// A client of the kernel for a request of `authenticated` that reads what
/// `attempt` asked and what its candidate wrote, and what is held of the
/// attempt: refused unless [`reads_answers`] holds of it, and answered with
/// `unknown` unless an entry of its organisation made `attempt`.
async fn with_answers(
    state: &ApiState,
    authenticated: &Authenticated,
    attempt: &provatia_kernel_client::AttemptId,
    unknown: impl FnOnce() -> ApiError,
) -> Result<(Client, HeldAttempt), ApiError> {
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let (_, held) = authorized(state.pool(), organization, actor, Scope::ResultsRead).await?;
    let either = [Scope::ContentRead, Scope::ResultsRelease];
    let mut transaction = authorized_either(state.pool(), organization, actor, either).await?;
    let of = held_attempt(&mut transaction, attempt)
        .await?
        .ok_or_else(unknown)?;
    if !reads_answers(&held, &of.examination) {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            "until the examination is closed, its questions are read with `content:read`",
        ));
    }
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    Ok((client, of))
}

/// An attempt that an entry made, with what its result is read by.
pub(super) struct HeldAttempt {
    pub(super) entry: Entry,
    /// The examination of the entry.
    pub(super) examination: Examination,
    /// Every attempt of the entry, in the order they started.
    pub(super) admitted: Vec<AdmittedAttempt>,
    /// The one it is.
    pub(super) attempt: AdmittedAttempt,
}

/// What is held of `attempt`, of the organisation `transaction` acts for; `None`
/// for an attempt of no entry.
async fn held_attempt(
    transaction: &mut PgConnection,
    attempt: &provatia_kernel_client::AttemptId,
) -> Result<Option<HeldAttempt>, sqlx::Error> {
    let Some(entry) = entries::load_by_attempt(transaction, attempt).await? else {
        return Ok(None);
    };
    let Some(examination) = examinations::load(transaction, entry.examination).await? else {
        return Ok(None);
    };
    let admitted = entries::list_attempts_of(transaction, entry.id).await?;
    let made = admitted.iter().find(|admitted| admitted.id == *attempt);
    Ok(made.cloned().map(|attempt| HeldAttempt {
        entry,
        examination,
        admitted,
        attempt,
    }))
}
