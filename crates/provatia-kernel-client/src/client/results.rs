//! The results of completed attempts, their external scores, and the files
//! candidates uploaded.

use std::collections::BTreeMap;
use std::iter;

use reqwest::RequestBuilder;
use reqwest::header::IF_MATCH;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::{Client, Download, Tagged, joined};
use crate::error::RequestError;
use crate::identifiers::{Cursor, QtiIdentifier};
use crate::lists::Page;
use crate::messages::{
    Answer, AttemptAnswers, AttemptId, AttemptResult, DeliveryId, FileId, ResultItemView, RoleView,
    ScoredItem, SupplyScores,
};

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

/// An item a result records, with what its candidate chose, and without what
/// they wrote.
pub type ChosenItem = ScoredItem<BTreeMap<QtiIdentifier, Choice>>;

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
    /// `revision`, counted from 1, with the scores of its items and without
    /// their responses. Needs the scope `results:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request; a
    /// revision the result has not reached is refused as `not_found`.
    pub async fn get_result_revision(
        &self,
        attempt: &AttemptId,
        revision: u32,
    ) -> Result<AttemptResult<Vec<ScoredItem>>, RequestError> {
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
    ) -> Result<Vec<Answer>, RequestError> {
        let request = self.get(&["attempts", attempt.as_str(), "result", "answers"]);
        let read: AttemptAnswers = self.send_within(request, MAX_RESULT_BYTES).await?;
        Ok(read.answers)
    }

    /// The item `key` of the result of `attempt`, in the QTI view `view`.
    /// Needs the scope `results:read`.
    pub async fn get_result_item(
        &self,
        attempt: &AttemptId,
        key: &str,
        view: RoleView,
    ) -> Result<ResultItemView, RequestError> {
        let request = self
            .get(&["attempts", attempt.as_str(), "result", "items", key])
            .query(&[("view", view)]);
        self.send_within(request, MAX_RESULT_BYTES).await
    }

    /// Supplies `scores` to the result of `attempt`, all or none, and
    /// returns the result they revise, once for all of them, with the scores
    /// of its items and without their responses. A request repeated with the
    /// same `idempotency_key` within 24 hours supplies nothing and returns the
    /// result as it is. Needs the scope `results:score`.
    pub async fn supply_external_scores(
        &self,
        attempt: &AttemptId,
        scores: &SupplyScores,
        idempotency_key: &str,
    ) -> Result<AttemptResult<Vec<ScoredItem>>, RequestError> {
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
        scores: &SupplyScores,
        idempotency_key: &str,
        if_match: &str,
    ) -> Result<AttemptResult<Vec<ScoredItem>>, RequestError> {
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
        scores: &SupplyScores,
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
