//! The results of completed attempts, their external scores, and the files
//! candidates uploaded.

use std::collections::BTreeMap;
use std::iter;

use reqwest::RequestBuilder;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

use super::{Client, Download, joined};
use crate::error::RequestError;
use crate::identifiers::{AttemptId, Cursor, DeliveryId, FileId, ItemId, Page, QtiIdentifier};

/// Maximum result the client reads with its responses, in bytes. A larger one
/// is refused as [`RequestError::OversizedBody`]. Chosen, not measured.
pub(super) const MAX_RESULT_BYTES: usize = 64 * 1024 * 1024;

/// A value in the JSON binding of QTI values of the QTI 3 Best Practices and
/// Implementation Guide, Appendix C.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QtiValue(pub Json);

impl QtiValue {
    /// The value as a number, when it is a single `float` or `integer`.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::QtiValue;
    ///
    /// let value: QtiValue = serde_json::from_str(r#"{ "base": { "integer": 2 } }"#)?;
    /// assert_eq!(value.number(), Some(2.0));
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        let base = self.0.get("base")?;
        base.get("float")
            .or_else(|| base.get("integer"))
            .and_then(Json::as_f64)
    }

    /// Whether it is NULL, which the binding writes as the null of its
    /// one member.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::QtiValue;
    ///
    /// let value: QtiValue = serde_json::from_str(r#"{ "base": null }"#)?;
    /// assert!(value.is_null());
    /// let value: QtiValue = serde_json::from_str(r#"{ "base": { "integer": 0 } }"#)?;
    /// assert!(!value.is_null());
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn is_null(&self) -> bool {
        self.0
            .as_object()
            .is_none_or(|members| members.values().all(Json::is_null))
    }

    /// The files the value holds, a single one, those of a list, or those
    /// of a record's fields, by the identifiers the kernel gave them.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{FileId, QtiValue};
    ///
    /// let value: QtiValue = serde_json::from_str(
    ///     r#"{ "base": { "file": { "mime": "image/png", "name": "orbits.png",
    ///                              "id": "fil_01m92qm4c5f3nsz7q8vbe7x2kd" } } }"#,
    /// )?;
    /// assert_eq!(
    ///     value.files().collect::<Vec<_>>(),
    ///     [FileId::from("fil_01m92qm4c5f3nsz7q8vbe7x2kd".to_owned())]
    /// );
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn files(&self) -> impl Iterator<Item = FileId> {
        let listed = self.0["list"]["file"].as_array().into_iter().flatten();
        let fields = self.0["record"].as_array().into_iter().flatten();
        iter::once(&self.0["base"]["file"])
            .chain(listed)
            .chain(fields.map(|field| &field["base"]["file"]))
            .filter_map(|file| file["id"].as_str())
            .map(|id| FileId::from(id.to_owned()))
    }
}

/// Whether a result is final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ResultStatus {
    /// An item, or the test, awaits the score of an outcome declared as
    /// externally scored, or its processing stopped before its end.
    PendingExternalScoring,
    /// Every outcome has its value.
    Final,
}

/// Why a revision of a result was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevisionReason {
    /// The attempt completed, the reason of the first.
    Completion,
    /// External scores were supplied.
    ExternalScore,
    /// External scores were supplied, one of them a correction of one
    /// supplied before.
    ExternalScoreCorrected,
    /// A rescoring of the delivery changed an outcome.
    Rescored,
}

/// What a revision after the first changed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RevisionChange {
    /// Scores supplied in one request.
    ExternalScore {
        /// Who gave them, as the client named them.
        scorer: String,
        /// Why, as the client explained it.
        explanation: Option<String>,
        /// The outcomes scored, in the order supplied.
        scores: Vec<ScoredOutcome>,
    },
    /// The outcomes that a rescoring of the delivery gave.
    Rescoring {},
}

/// An outcome that a revision scored, which holds its score there.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScoredOutcome {
    /// The key of the item, as the result names it; `None` for an outcome of
    /// the test.
    pub key: Option<String>,
    /// The identifier of the outcome variable.
    pub outcome: QtiIdentifier,
}

/// The result of a completed attempt, as of one of its revisions, with what
/// `Items` holds of the items: the responses are nearly all of a result of
/// essays, and one read without them may be of up to 1 GiB. `Items` is
/// `Option<IgnoredAny>` where the kernel leaves the items out.
#[derive(Debug, Deserialize)]
pub struct AttemptResult<Items = Vec<RecordedItem>> {
    /// The attempt.
    pub attempt: AttemptId,
    /// The delivery the attempt belongs to.
    pub delivery: DeliveryId,
    /// Whether the result is final.
    pub status: ResultStatus,
    /// The number of the revision, counted from 1: each request that
    /// supplies scores, and each rescoring that changes the result, adds one.
    pub revision: u32,
    /// Why the revision was made.
    pub reason: RevisionReason,
    /// What the revision changed, `None` for the first.
    pub change: Option<RevisionChange>,
    /// When the revision was made.
    #[serde(with = "time::serde::rfc3339")]
    pub revised_at: OffsetDateTime,
    /// When the attempt completed.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// The test's outcome variables.
    pub test_outcomes: BTreeMap<QtiIdentifier, QtiValue>,
    /// The test's outcomes declared externally scored that await their
    /// score.
    #[serde(default)]
    pub awaiting_scores: Vec<QtiIdentifier>,
    /// The test's outcomes whose value rests on a score still awaited, of an
    /// item or of the test.
    #[serde(default)]
    pub unsettled_outcomes: Vec<QtiIdentifier>,
    /// Whether the test's outcome processing stopped at the bound on its
    /// work, so that `test_outcomes` is not what the items' outcomes give.
    #[serde(default)]
    pub outcome_processing_stopped: bool,
    /// The QTI identifier of each adaptive section the failure of its CAT
    /// engine cut short, in the order cut.
    #[serde(default)]
    pub sections_cut_short: Vec<QtiIdentifier>,
    /// The items presented, in the order the test presents them.
    pub items: Items,
}

/// The QTI view an item of a result is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RoleView {
    /// The item as the attempt presented it to its candidate.
    Candidate,
    /// The item with its scoring rubric, its declarations, and its
    /// processing.
    Scorer,
}

/// An item a completed attempt was given, opened or not, as it was answered.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemAnswer {
    /// The item's key, as the result names it.
    pub key: String,
    /// The number of its first question, as the candidate saw it; `None` for
    /// an item that holds none.
    pub number: Option<u32>,
    /// The number of its last question, where it stands for several.
    pub last_number: Option<u32>,
    /// The item's title.
    pub title: String,
    /// The item.
    pub item: ItemId,
    /// The number of the version that scored it, or would have.
    pub version: u32,
    /// Whether the candidate opened it.
    pub opened: bool,
    /// The greatest value that version declares its `SCORE` normally takes.
    pub maximum_score: Option<f64>,
    /// Whether the answer is right; `None` for an item without a correct
    /// response.
    pub correct: Option<bool>,
    /// The labels of the choices chosen, as the candidate saw them, of an item
    /// whose only interaction is a choice with labels.
    pub chosen_labels: Option<Vec<String>>,
    /// The labels of the right choices of such an item.
    pub correct_labels: Option<Vec<String>>,
    /// The correct response of each response variable, NULL where it has
    /// none; `None` for an item not opened.
    pub correct_responses: Option<BTreeMap<QtiIdentifier, QtiValue>>,
}

/// An item a result records, as the result lists it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RecordedItem {
    /// The item's key, as the result names it, with which
    /// [`Client::get_result_item`](crate::Client::get_result_item) reads
    /// it.
    pub key: String,
    /// The item.
    pub item: ItemId,
    /// The number of the item version whose declarations and processing
    /// scored it.
    pub scored_version: u32,
    /// The last rescoring of the item, where it left the item out.
    pub left_out: Option<LeftOut>,
    /// The item's outcome variables, by identifier.
    pub outcomes: BTreeMap<QtiIdentifier, QtiValue>,
    /// The candidate's responses, by response identifier.
    pub responses: BTreeMap<QtiIdentifier, QtiValue>,
    /// The values its template processing drew for the attempt, by template
    /// variable.
    pub template_values: BTreeMap<QtiIdentifier, QtiValue>,
    /// How many attempts the candidate made at the item, QTI's
    /// `numAttempts`.
    pub num_attempts: u32,
    /// The comment the candidate attached to the item, if any.
    pub comment: Option<String>,
    /// The time the candidate spent on the item, in seconds.
    pub duration: f64,
}

/// An item a result records, without what the candidate wrote.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ScoredItem {
    /// The item's key, as the result names it.
    pub key: String,
    /// The item.
    pub item: ItemId,
    /// The number of the item version the candidate was shown.
    pub delivered_version: u32,
    /// The number of the item version whose declarations and processing
    /// scored it.
    pub scored_version: u32,
    /// The last rescoring of the item, where it left the item out.
    pub left_out: Option<LeftOut>,
    /// The processing of the item that stopped at the bound on its work, so
    /// that `outcomes` is no score of the responses.
    pub stopped_processing: Option<ItemProcessing>,
    /// The item's outcome variables, by identifier.
    pub outcomes: BTreeMap<QtiIdentifier, QtiValue>,
}

/// A processing of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemProcessing {
    /// Template processing.
    Template,
    /// Response processing.
    Response,
}

/// A rescoring that left an item of a result as it was scored before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct LeftOut {
    /// The number of the item version the delivery was rescored with.
    pub version: u32,
    /// Why.
    pub reason: LeftOutReason,
}

/// Why a rescoring left an item out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftOutReason {
    /// The version is adaptive, and the candidate made several attempts, of
    /// which the kernel keeps the responses of the last.
    SeveralAdaptiveAttempts,
    /// The version would have shown the candidate the item otherwise, such
    /// as with another number.
    OtherValues,
    /// An external scorer gave a score outside the range the version declares.
    ScoreOutOfRange,
}

/// A shared stimulus an item presents, as QTI XML.
#[derive(Debug, Deserialize)]
pub struct PresentedStimulus {
    /// The identifier of the item's stimulus reference that names it.
    pub identifier: String,
    /// The stimulus as QTI XML.
    pub markup: String,
}

/// An item of a result in the QTI view of a role.
#[derive(Debug, Deserialize)]
pub struct ResultItem {
    /// The item's key, as the result names it.
    pub key: String,
    /// The item version the candidate was delivered, as QTI XML, as the
    /// view shows it.
    pub markup: String,
    /// The shared stimuli the item presents.
    pub stimuli: Vec<PresentedStimulus>,
    /// The candidate's responses, by response identifier.
    pub responses: BTreeMap<QtiIdentifier, QtiValue>,
    /// The item's outcome variables, by identifier.
    pub outcomes: BTreeMap<QtiIdentifier, QtiValue>,
    /// The outcomes the item declares externally scored that await their
    /// score.
    pub awaiting_scores: Vec<QtiIdentifier>,
}

/// The scores of an item of a result, without what the candidate was shown
/// and wrote.
#[derive(Debug, Deserialize)]
pub struct ItemScores {
    /// The item's key, as the result names it.
    pub key: String,
    /// The item's outcome variables, by identifier.
    pub outcomes: BTreeMap<QtiIdentifier, QtiValue>,
    /// The outcomes the item declares externally scored that await their
    /// score.
    pub awaiting_scores: Vec<QtiIdentifier>,
}

/// The scores an external scorer gives outcomes of a result.
#[derive(Debug, Serialize)]
pub struct SupplyScores<'a> {
    /// Who gave the scores, opaque to the kernel: 1 to 255 characters.
    pub scorer: &'a str,
    /// Why, in their words, of 1 to 2,000 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<&'a str>,
    /// The scores, 1 to 100, no two of one outcome.
    pub scores: &'a [OutcomeScore<'a>],
}

/// The score of an outcome of an item of a result, or of its test.
#[derive(Debug, Serialize)]
pub struct OutcomeScore<'a> {
    /// The key of the item, as the result names it; `None` for an outcome of
    /// the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'a str>,
    /// The identifier of the outcome variable, which the item, or the test,
    /// declares externally scored.
    pub outcome: &'a str,
    /// The score, of the outcome's cardinality and base type; NULL, of an
    /// outcome of the test alone, settles it with no value.
    pub value: &'a QtiValue,
}

/// What a list of a delivery's results asks for.
#[derive(Debug, Default, Serialize)]
pub struct ResultQuery<'a> {
    /// The attempts whose results to list, at most 100, or none for those of
    /// every completed attempt. One that is not completed, or of another
    /// delivery, has none.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub attempts: &'a [AttemptId],
    /// A previous page's `next_cursor`, after which the list goes on;
    /// `None` reads from the first result.
    pub cursor: Option<&'a Cursor>,
}

impl Client {
    /// A page of the results of the completed attempts of `delivery` that
    /// `query` asks for, oldest first, each as of its current revision and
    /// without its items, which the kernel then does not read. Needs the
    /// scope `results:read`.
    pub async fn list_results(
        &self,
        delivery: &DeliveryId,
        query: &ResultQuery<'_>,
    ) -> Result<Page<AttemptResult<Option<IgnoredAny>>>, RequestError> {
        self.send_passing_over(self.results(delivery, query).query(&[("items", false)]))
            .await
    }

    /// A page of what [`Self::list_results`] lists, each result with the
    /// scores of its items and without their responses: a page ends early
    /// where they are long. Needs the scope `results:read`.
    pub async fn list_result_scores(
        &self,
        delivery: &DeliveryId,
        query: &ResultQuery<'_>,
    ) -> Result<Page<AttemptResult<Vec<ScoredItem>>>, RequestError> {
        self.send_passing_over(self.results(delivery, query)).await
    }

    /// The request for a page of the results of `delivery`.
    fn results(&self, delivery: &DeliveryId, query: &ResultQuery<'_>) -> RequestBuilder {
        self.get(&["deliveries", delivery.as_str(), "results"])
            .query(query)
    }

    /// The result of the completed attempt `attempt`, with the scores of its
    /// items and without their responses. Needs the scope `results:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request; an
    /// attempt that is not completed is refused as `not_found`.
    pub async fn get_result_scores(
        &self,
        attempt: &AttemptId,
    ) -> Result<AttemptResult<Vec<ScoredItem>>, RequestError> {
        self.send_passing_over(self.get(&["attempts", attempt.as_str(), "result"]))
            .await
    }

    /// The result of the completed attempt `attempt`. Needs the scope
    /// `results:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request; an
    /// attempt that is not completed is refused as `not_found`.
    pub async fn get_result(&self, attempt: &AttemptId) -> Result<AttemptResult, RequestError> {
        self.send_within(
            self.get(&["attempts", attempt.as_str(), "result"]),
            MAX_RESULT_BYTES,
        )
        .await
    }

    /// The result of the completed attempt `attempt` as of its revision
    /// `revision`, counted from 1, without its items. Needs the scope
    /// `results:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request; a
    /// revision the result has not reached is refused as `not_found`.
    pub async fn get_result_revision(
        &self,
        attempt: &AttemptId,
        revision: u32,
    ) -> Result<AttemptResult<IgnoredAny>, RequestError> {
        let revision = revision.to_string();
        let request = self.get(&[
            "attempts",
            attempt.as_str(),
            "result",
            "revisions",
            &revision,
        ]);
        self.send_passing_over(request).await
    }

    /// What `attempt`, completed, was given and answered, with what was
    /// right, in the order of the questions. Needs the scope `results:read`.
    pub async fn get_result_answers(
        &self,
        attempt: &AttemptId,
    ) -> Result<Vec<ItemAnswer>, RequestError> {
        #[derive(Deserialize)]
        struct Answers {
            answers: Vec<ItemAnswer>,
        }
        let request = self.get(&["attempts", attempt.as_str(), "result", "answers"]);
        let read: Answers = self.send_within(request, MAX_RESULT_BYTES).await?;
        Ok(read.answers)
    }

    /// The item `key` of the result of `attempt`, in the QTI view `view`.
    /// Needs the scope `results:read`.
    pub async fn get_result_item(
        &self,
        attempt: &AttemptId,
        key: &str,
        view: RoleView,
    ) -> Result<ResultItem, RequestError> {
        self.send_within(self.result_item(attempt, key, view), MAX_RESULT_BYTES)
            .await
    }

    /// The scores of the item `key` of the result of `attempt`, whose answer
    /// with the item and its responses may be of up to 1 GiB. Needs the
    /// scope `results:read`.
    pub async fn get_item_scores(
        &self,
        attempt: &AttemptId,
        key: &str,
    ) -> Result<ItemScores, RequestError> {
        self.send_passing_over(self.result_item(attempt, key, RoleView::Scorer))
            .await
    }

    /// The request for the item `key` of the result of `attempt` in `view`.
    fn result_item(&self, attempt: &AttemptId, key: &str, view: RoleView) -> RequestBuilder {
        self.get(&["attempts", attempt.as_str(), "result", "items", key])
            .query(&[("view", view)])
    }

    /// Supplies `scores` to the result of `attempt`, all or none, and
    /// returns the result they revise, once for all of them, without its
    /// items. A request repeated with the same `idempotency_key` within 24
    /// hours supplies nothing and returns the result as it is. Needs the
    /// scope `results:score`.
    pub async fn supply_external_scores(
        &self,
        attempt: &AttemptId,
        scores: &SupplyScores<'_>,
        idempotency_key: &str,
    ) -> Result<AttemptResult<IgnoredAny>, RequestError> {
        let request = self
            .post_once(
                &["attempts", attempt.as_str(), "result", "scores"],
                idempotency_key,
            )
            .json(scores);
        self.send_passing_over(request).await
    }

    /// The file `file` a candidate uploaded, with the media type its upload
    /// declared. Needs the scope `results:read`.
    pub async fn get_file(&self, file: &FileId) -> Result<Download, RequestError> {
        let url = self.url(&["files", file.as_str()]);
        self.download(self.http.downloads.get(url)).await
    }
}
