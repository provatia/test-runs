//! The results of completed attempts, their external scores, and the files
//! candidates uploaded.

use std::collections::BTreeMap;
use std::iter;

use reqwest::RequestBuilder;
use reqwest::header::IF_MATCH;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

use super::{Client, Download, Tagged, joined};
use crate::error::RequestError;
use crate::identifiers::{AttemptId, Cursor, DeliveryId, FileId, ItemId, QtiIdentifier};
use crate::lists::Page;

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
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        let base = self.0.get("base")?;
        base.get("float")
            .or_else(|| base.get("integer"))
            .and_then(Json::as_f64)
    }

    /// Whether it is NULL, which the binding writes as the null of its
    /// one member.
    #[must_use]
    pub fn is_null(&self) -> bool {
        self.0
            .as_object()
            .is_none_or(|members| members.values().all(Json::is_null))
    }

    /// The files the value holds: a single one, those of a list, or those
    /// of a record's fields.
    pub fn files(&self) -> impl Iterator<Item = HeldFile> {
        let listed = self.0["list"]["file"].as_array().into_iter().flatten();
        let fields = self.0["record"].as_array().into_iter().flatten();
        iter::once(&self.0["base"]["file"])
            .chain(listed)
            .chain(fields.map(|field| &field["base"]["file"]))
            .filter_map(|file| {
                Some(HeldFile {
                    id: FileId::from(file["id"].as_str()?.to_owned()),
                    name: file["name"].as_str().map(str::to_owned),
                })
            })
    }
}

/// A file that a value holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldFile {
    /// The identifier the kernel gave it.
    pub id: FileId,
    /// The name the candidate gave it, if any.
    pub name: Option<String>,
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
    /// The version of the delivery's test whose scoring gave
    /// `test_outcomes`.
    pub scored_test_version: u32,
    /// Whether the result is final.
    pub status: ResultStatus,
    /// The number of the revision, counted from 1: each request that
    /// supplies scores, and each rescoring that changes the result, adds one.
    pub revision: u32,
    /// Why the revision was made.
    pub reason: RevisionReason,
    /// What the revision changed, `None` for the first.
    pub change: Option<RevisionChange>,
    /// When the kernel recorded the revision, as the time of its event says.
    #[serde(with = "time::serde::rfc3339")]
    pub revised_at: OffsetDateTime,
    /// When the attempt completed, however late the kernel came to it.
    #[serde(with = "time::serde::rfc3339")]
    pub completed_at: OffsetDateTime,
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
    /// The items annulled whose points the candidate has, those they never
    /// opened too.
    #[serde(default)]
    pub annulled_items: Vec<ItemId>,
    /// The items presented, in the order the test presents them.
    pub items: Items,
    /// The outcome variables of each item the attempt was given and its
    /// candidate never opened, by the item's key; `None` where the kernel
    /// leaves the items out.
    pub unopened_items: Option<BTreeMap<String, BTreeMap<QtiIdentifier, QtiValue>>>,
}

/// The QTI view an item of a result is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RoleView {
    /// The item as the attempt presented it to its candidate.
    Candidate,
    /// The same with its scoring rubric, its declarations, its processing,
    /// and its feedback.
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
    /// response, and while its `SCORE` is awaited.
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
    /// The item's outcomes declared externally scored that await their
    /// score.
    pub awaiting_scores: Vec<QtiIdentifier>,
    /// The item's outcomes whose value rests on a score still awaited, or on
    /// processing that stopped.
    pub unsettled_outcomes: Vec<QtiIdentifier>,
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
    /// The item's outcomes declared externally scored that await their
    /// score.
    pub awaiting_scores: Vec<QtiIdentifier>,
    /// The item's outcomes whose value rests on a score still awaited, or on
    /// processing that stopped.
    pub unsettled_outcomes: Vec<QtiIdentifier>,
}

/// An item a result records, with what its candidate chose, and without what
/// they wrote.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChosenItem {
    /// The item's key, as the result names it.
    pub key: String,
    /// The item.
    pub item: ItemId,
    /// The number of the item version whose declarations and processing
    /// scored it.
    pub scored_version: u32,
    /// The item's outcome variables, by identifier.
    pub outcomes: BTreeMap<QtiIdentifier, QtiValue>,
    /// The item's outcomes whose value rests on a score still awaited, or on
    /// processing that stopped.
    pub unsettled_outcomes: Vec<QtiIdentifier>,
    /// The candidate's responses, by response identifier.
    pub responses: BTreeMap<QtiIdentifier, Choice>,
}

/// A response read for the one identifier it holds, as that to a choice of
/// one option does; `None` for any other, of which nothing is kept.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "SingleValue")]
pub struct Choice(pub Option<String>);

impl From<SingleValue> for Choice {
    fn from(value: SingleValue) -> Self {
        Self(value.base.and_then(|base| base.identifier))
    }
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
    /// attempt presented it, with what the view holds beside.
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

    /// As [`Self::list_result_scores`], each result with what its candidate
    /// chose as well.
    pub async fn list_result_choices(
        &self,
        delivery: &DeliveryId,
        query: &ResultQuery<'_>,
    ) -> Result<Page<AttemptResult<Vec<ChosenItem>>>, RequestError> {
        self.send_passing_over(self.results(delivery, query)).await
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

    /// As [`Self::get_result_scores`], with the tag that
    /// [`Self::supply_external_scores_on`] sends of the result as read.
    pub async fn get_tagged_result_scores(
        &self,
        attempt: &AttemptId,
    ) -> Result<Tagged<AttemptResult<Vec<ScoredItem>>>, RequestError> {
        self.send_tagged_passing_over(self.get(&["attempts", attempt.as_str(), "result"]))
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
        let request = self
            .get(&["attempts", attempt.as_str(), "result", "items", key])
            .query(&[("view", view)]);
        self.send_within(request, MAX_RESULT_BYTES).await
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
        self.send_passing_over(self.scores(attempt, scores, idempotency_key))
            .await
    }

    /// As [`Self::supply_external_scores`], on the result of the tag
    /// `if_match`, as a read of it answered.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `precondition_failed` for a
    /// result revised since `if_match` was read, or the failure of the
    /// request.
    pub async fn supply_external_scores_on(
        &self,
        attempt: &AttemptId,
        scores: &SupplyScores<'_>,
        idempotency_key: &str,
        if_match: &str,
    ) -> Result<AttemptResult<IgnoredAny>, RequestError> {
        let request = self.scores(attempt, scores, idempotency_key);
        self.send_passing_over(request.header(IF_MATCH, if_match))
            .await
    }

    /// The file `file` a candidate uploaded, with the media type its upload
    /// declared. Needs the scope `results:read`.
    pub async fn get_file(&self, file: &FileId) -> Result<Download, RequestError> {
        let url = self.url(&["files", file.as_str()]);
        self.download(self.http.downloads.get(url)).await
    }

    /// The request that supplies `scores` to the result of `attempt`.
    fn scores(
        &self,
        attempt: &AttemptId,
        scores: &SupplyScores<'_>,
        idempotency_key: &str,
    ) -> RequestBuilder {
        self.post_once(
            &["attempts", attempt.as_str(), "result", "scores"],
            idempotency_key,
        )
        .json(scores)
    }

    /// The request for a page of the results of `delivery`.
    fn results(&self, delivery: &DeliveryId, query: &ResultQuery<'_>) -> RequestBuilder {
        self.get(&["deliveries", delivery.as_str(), "results"])
            .query(query)
    }
}

/// What [`Choice`] reads of a value.
#[derive(Deserialize)]
struct SingleValue {
    base: Option<SingleIdentifier>,
}

/// What [`Choice`] reads of a single value.
#[derive(Deserialize)]
struct SingleIdentifier {
    identifier: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(json: &str) -> QtiValue {
        serde_json::from_str(json).expect("a value")
    }

    #[test]
    fn a_single_number_is_a_number_and_a_value_without_members_is_null() {
        for (json, number, null) in [
            (r#"{ "base": { "integer": 0 } }"#, Some(0.0), false),
            (r#"{ "base": { "float": 2.5 } }"#, Some(2.5), false),
            (r#"{ "base": { "string": "2" } }"#, None, false),
            (r#"{ "list": { "integer": [2] } }"#, None, false),
            (r#"{ "base": null }"#, None, true),
            (r#"{ "list": null }"#, None, true),
        ] {
            let value = value(json);
            assert_eq!((value.number(), value.is_null()), (number, null), "{json}");
        }
    }

    #[test]
    fn the_files_of_a_value_are_those_of_its_one_its_list_or_its_fields() {
        for json in [
            r#"{ "base": { "file": { "id": "fil_1", "name": "scan.pdf" } } }"#,
            r#"{ "list": { "file": [{ "id": "fil_1", "name": "scan.pdf" }] } }"#,
            r#"{ "record": [{ "name": "scan", "base": { "file": { "id": "fil_1", "name": "scan.pdf" } } }, { "name": "n", "base": null }] }"#,
        ] {
            let files: Vec<HeldFile> = value(json).files().collect();
            let held = HeldFile {
                id: FileId::from("fil_1".to_owned()),
                name: Some("scan.pdf".to_owned()),
            };
            assert_eq!(files, [held], "{json}");
        }
    }
}
