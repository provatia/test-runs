//! Deliveries, from their creation to their deletion.

use std::fmt;

use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::content::ContentKind;
use super::{Client, MAX_ATTEMPT_PAGE_BYTES, MERGE_PATCH_MEDIA_TYPE, Tagged};
use crate::error::RequestError;
use crate::identifiers::{Cursor, DeliveryId, ItemId, QtiIdentifier, ResourceId, RootId, TestId};
use crate::lists::{ListOrder, ListQuery, Page};

/// A delivery: one test version made available to candidates.
#[derive(Debug, Deserialize)]
pub struct Delivery {
    /// The delivery's identifier.
    pub id: DeliveryId,
    /// Its title, of 1 to 255 characters.
    pub title: String,
    /// The test it delivers.
    pub test: TestId,
    /// The version of the test it delivers.
    pub test_version: u32,
    /// The later version of the test whose scoring a rescoring put in the
    /// place of that of `test_version`, if one did.
    #[serde(default)]
    pub scored_test_version: Option<u32>,
    /// Whether it starts new attempts.
    pub state: DeliveryState,
    /// What a candidate may see of a completed attempt.
    pub review_policy: ReviewPolicy,
    /// When the kernel created it.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// When the kernel closes it and completes every attempt of it then
    /// open, if it has an end.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub ends_at: Option<OffsetDateTime>,
    /// Whether a candidate's end of the test, or of a test part, waits
    /// until every question they can still answer is answered.
    pub end_waits_for_answers: bool,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer.
    pub answers_final_when_chosen: bool,
    /// The minutes before the end of a time limit at which its candidates
    /// are warned.
    pub time_warning_minutes: i32,
    /// The seconds the breaks of one attempt may take together, if they have
    /// a limit.
    #[serde(default)]
    pub break_seconds: Option<i32>,
    /// When each test part of its test opens and closes, in the test's
    /// order, if its parts have a schedule.
    #[serde(default)]
    pub part_schedule: Option<Vec<ScheduledPart>>,
    /// The item versions its rescorings put in the place of those its test
    /// version pins, the latest of each item, in order of item.
    pub replacements: Vec<ItemVersion>,
    /// What each rescoring the kernel accepted for it was asked for with, in
    /// the order they were accepted, those replaced again since included.
    pub accepted_rescorings: Vec<Rescoring>,
    /// The progress of its rescoring, while one runs.
    pub rescoring: Option<RescoringProgress>,
    /// The keys of Safe Exam Browser each candidate request of its open
    /// attempts carries the hashes of, if its attempts are taken in the
    /// browser.
    #[serde(default)]
    pub safe_exam_browser: Option<SafeExamBrowserKeys>,
}

/// The keys of Safe Exam Browser of a delivery, each 64 hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeExamBrowserKeys {
    /// The Config Key of the configuration the browser is opened with.
    pub config_key: String,
    /// The Browser Exam Keys of the versions of the browser its candidates
    /// run, from 1 to 20.
    pub browser_exam_keys: Vec<String>,
}

/// A version of an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemVersion {
    /// The item.
    pub item: ItemId,
    /// The number of the version.
    pub version: u32,
}

/// What a rescoring puts in the place of what a delivery scores by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Rescoring {
    /// A version of an item, in the place of the one delivered.
    Item(ItemVersion),
    /// The scoring of another version of the delivery's test, with the later
    /// versions of its items that this one pins.
    Test {
        /// The number of the version.
        test_version: u32,
    },
    /// The points of an item for everyone who was given it.
    Annulment {
        /// The item.
        item: ItemId,
        /// Always `true`.
        annulled: bool,
    },
}

/// What annulling an item of a delivery would do.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Annulment {
    /// How many candidates were given the item, but in a preview.
    pub candidates: u64,
    /// How many of them were given it in an attempt that is open still.
    pub candidates_open: u64,
    /// The `SCORE` each of them has then, where the item declares a greatest.
    #[serde(default)]
    pub maximum_score: Option<f64>,
    /// Why the kernel would refuse to annul the item, if it would.
    #[serde(default)]
    pub refusal: Option<AnnulmentRefusal>,
}

/// Why an item cannot be annulled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AnnulmentRefusal {
    /// It is annulled already.
    Annulled,
    /// Its score comes from outside the kernel.
    ScoredExternally,
    /// It does not say how many points it gives at most.
    NoHighestScore,
}

/// Something corrected since a delivery was created: an item it delivers, or
/// its test, whose latest version a rescoring could score its attempts by.
#[derive(Debug, Deserialize)]
pub struct CorrectedContent {
    /// The item, or the delivery's test.
    pub id: ResourceId,
    /// Which of the two it is.
    pub kind: ContentKind,
    /// The title of the version.
    pub title: String,
    /// The number of its latest version.
    pub version: u32,
    /// The root that holds the version.
    pub root: RootId,
    /// When the version was stored.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// What of the test's scoring changed, of the parts that have a name;
    /// none for an item.
    #[serde(default)]
    pub scoring: Option<Vec<CorrectedScoring>>,
    /// The later versions of its items that the version of the test pins,
    /// which a rescoring with it puts in place too; none for an item.
    #[serde(default)]
    pub items: Option<Vec<ItemVersion>>,
    /// What a rescoring with the version would be refused for: empty where
    /// the kernel would accept it.
    pub differences: Vec<ContentDifference>,
}

/// A part of a test's scoring that has a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CorrectedScoring {
    /// The lookup table of an outcome.
    ConversionTable,
    /// What an outcome counts as passed from.
    PassMark,
    /// The weight of an item reference.
    Weight,
}

/// What of a later version keeps a rescoring from taking it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ContentDifference {
    /// What differs.
    pub kind: ContentDifferenceKind,
    /// The title of the test part, section, or item it differs in, or the
    /// outcome; none for the whole test, and for what else of an item differs.
    #[serde(default)]
    pub place: Option<String>,
}

/// What a later version differs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContentDifferenceKind {
    /// The items a test part or section names, or what it gives their
    /// templates.
    Questions,
    /// The parts and sections, their order, or how a candidate goes through
    /// them.
    Arrangement,
    /// A time limit of the test.
    TimeLimit,
    /// A text of the test, or how one is presented.
    Text,
    /// The version lacks the outcome.
    OutcomeMissing,
    /// The version declares the outcome otherwise.
    OutcomeKind,
    /// The item declares other responses.
    Responses,
    /// The item declares other scores for a person to give.
    Marks,
    /// The item presents a stimulus the delivery does not.
    Passage,
    /// The item gives other points at most than the test counts.
    Points,
    /// The kernel does not deliver the version, or not in this test.
    Content,
}

/// When one test part of a delivery opens and closes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledPart {
    /// The QTI identifier of the test part.
    pub test_part: QtiIdentifier,
    /// When the part opens: no attempt enters it before.
    #[serde(with = "time::serde::rfc3339")]
    pub opens_at: OffsetDateTime,
    /// When the part closes, after `opens_at`: later for an attempt by its
    /// additional time, and by the time it was suspended or granted in the
    /// part.
    #[serde(with = "time::serde::rfc3339")]
    pub closes_at: OffsetDateTime,
}

/// The progress of a rescoring: of the completed attempts of the delivery,
/// those re-evaluated and those left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct RescoringProgress {
    /// The attempts re-evaluated so far.
    pub attempts_rescored: u64,
    /// The attempts skipped, whose stored state the kernel cannot use.
    pub attempts_skipped: u64,
    /// The attempts left.
    pub attempts_remaining: u64,
}

/// Whether a delivery starts new attempts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DeliveryState {
    /// It starts new attempts.
    Open,
    /// It starts none; its open attempts run to completion.
    Closed,
}

/// What a candidate may see of a completed attempt, besides the test
/// feedback shown at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReviewPolicy {
    /// Nothing more.
    None,
    /// The items and the candidate's responses.
    Responses,
    /// The items, the candidate's responses, the correct responses, the
    /// outcomes, and the item feedback.
    ResponsesAndSolutions,
}

impl ReviewPolicy {
    /// The policy's name in the API.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Responses => "responses",
            Self::ResponsesAndSolutions => "responses_and_solutions",
        }
    }
}

/// A request to create a delivery of a test version.
#[derive(Debug, Serialize)]
pub struct CreateDelivery<'a> {
    /// The test to deliver.
    pub test: &'a TestId,
    /// The version of the test to deliver.
    pub test_version: u32,
    /// Its title, of 1 to 255 characters; that of the test version when
    /// `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<&'a str>,
    /// What a candidate may see of a completed attempt.
    pub review_policy: ReviewPolicy,
    /// When the kernel is to close the delivery and complete every attempt
    /// of it then open, a time in the future; no end when `None`.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub ends_at: Option<OffsetDateTime>,
    /// Whether a candidate's end of the test, or of a test part, waits
    /// until every question they can still answer is answered.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub end_waits_for_answers: bool,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub answers_final_when_chosen: bool,
    /// The minutes before the end of a time limit at which its candidates
    /// are warned, from 1 to 60; 5 when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_warning_minutes: Option<i32>,
    /// The seconds the breaks of one attempt may take together, at most
    /// 86,400; no limit when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_seconds: Option<i32>,
    /// The keys of Safe Exam Browser its candidates' requests carry the
    /// hashes of; taken in any browser when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_exam_browser: Option<&'a SafeExamBrowserKeys>,
    /// When each test part of the test opens and closes, every part once,
    /// in the test's order; no schedule when empty.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub part_schedule: &'a [ScheduledPart],
    /// The credentials of each CAT engine the test's adaptive sections
    /// reference; none for a test without adaptive sections.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub cat_engine_credentials: &'a [CatEngineCredentials],
}

impl<'a> CreateDelivery<'a> {
    /// A delivery of version `test_version` of `test` and its title, without
    /// an end, a limit, or a schedule, of which a candidate may see nothing
    /// more once an attempt is completed.
    #[must_use]
    pub fn of(test: &'a TestId, test_version: u32) -> Self {
        Self {
            test,
            test_version,
            title: None,
            review_policy: ReviewPolicy::None,
            ends_at: None,
            end_waits_for_answers: false,
            answers_final_when_chosen: false,
            time_warning_minutes: None,
            break_seconds: None,
            safe_exam_browser: None,
            part_schedule: &[],
            cat_engine_credentials: &[],
        }
    }
}

/// The credentials a delivery calls a CAT engine with, which no request
/// returns.
#[derive(Serialize)]
pub struct CatEngineCredentials {
    /// The engine reference: the `href` of the `qti-adaptive-engine-ref`
    /// that names the engine.
    pub engine: String,
    /// The OAuth 2.0 client the engine registered the kernel as.
    pub client_id: String,
    /// The client's secret.
    pub client_secret: String,
    /// The URL of the token endpoint that grants the client access tokens.
    pub token_endpoint: String,
}

impl fmt::Debug for CatEngineCredentials {
    /// Writes the engine and the client, and not the secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CatEngineCredentials")
            .field("engine", &self.engine)
            .field("client_id", &self.client_id)
            .field("token_endpoint", &self.token_endpoint)
            .finish_non_exhaustive()
    }
}

/// A request to change a delivery, as a JSON merge patch: a member that is
/// `None` keeps its value.
#[derive(Debug, Default, Serialize)]
pub struct UpdateDelivery<'a> {
    /// The new title, of 1 to 255 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<&'a str>,
    /// The new review policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_policy: Option<ReviewPolicy>,
    /// The new end, or its removal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<DeliveryEnd>,
    /// The new keys of Safe Exam Browser, of an open delivery.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safe_exam_browser: Option<&'a SafeExamBrowserKeys>,
    /// The new schedule of its test parts, which changes until an attempt
    /// of the delivery starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_schedule: Option<&'a [ScheduledPart]>,
}

/// The end a change gives a delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryEnd {
    /// The delivery ends at this time, which is in the future.
    At(OffsetDateTime),
    /// The delivery has no end.
    Removed,
}

impl Serialize for DeliveryEnd {
    /// The end as a merge patch gives it: an RFC 3339 time, or `null`.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::At(ends_at) => time::serde::rfc3339::serialize(ends_at, serializer),
            Self::Removed => serializer.serialize_none(),
        }
    }
}

/// What a list of the tenant's deliveries asks for.
#[derive(Debug, Default, Serialize)]
pub struct DeliveryQuery<'a> {
    /// The test whose deliveries to list, or `None` for every test's.
    pub test: Option<&'a TestId>,
    /// The state of the deliveries to list, or `None` for every state.
    pub state: Option<DeliveryState>,
    /// Text the title of a delivery contains, compared without regard to
    /// case, or `None` for any.
    pub title: Option<&'a str>,
    /// Which delivery leads.
    pub order: ListOrder,
    /// Where the list goes on, as a previous page's `next_cursor` gives
    /// it; `None` starts at the first delivery.
    pub cursor: Option<&'a Cursor>,
}

impl Client {
    /// A page of the tenant's deliveries that `query` asks for. Needs the
    /// scope `deliveries:read`.
    pub async fn list_deliveries(
        &self,
        query: &DeliveryQuery<'_>,
    ) -> Result<Page<Delivery>, RequestError> {
        self.send_within(
            self.get(&["deliveries"]).query(query),
            MAX_ATTEMPT_PAGE_BYTES,
        )
        .await
    }

    /// The delivery `delivery`. Needs the scope `deliveries:read`.
    pub async fn get_delivery(&self, delivery: &DeliveryId) -> Result<Delivery, RequestError> {
        self.send(self.get(&["deliveries", delivery.as_str()]))
            .await
    }

    /// The delivery `delivery`, with the tag a change of it as read sends.
    /// Needs the scope `deliveries:read`.
    pub async fn get_tagged_delivery(
        &self,
        delivery: &DeliveryId,
    ) -> Result<Tagged<Delivery>, RequestError> {
        self.send_tagged(self.get(&["deliveries", delivery.as_str()]))
            .await
    }

    /// Creates the delivery `delivery` asks for. A request repeated with the
    /// same `idempotency_key` within 24 hours creates nothing and returns
    /// the delivery the first created. Needs the scope `deliveries:write`.
    pub async fn create_delivery(
        &self,
        delivery: &CreateDelivery<'_>,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self
            .post_once(&["deliveries"], idempotency_key)
            .json(delivery);
        self.send(request).await
    }

    /// Changes `delivery` as `update` gives, made on the delivery of the tag
    /// `if_match`, as a read or a change of it answered, or on any with
    /// [`ANY_TAG`](super::ANY_TAG); and returns it with its tag. Needs the
    /// scope `deliveries:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `precondition_failed` for a
    /// delivery changed since `if_match` was read, `delivery_closed` for a
    /// change of the end of a closed delivery, or `attempt_started` for one
    /// of the schedule of a delivery an attempt of which has started, or the
    /// failure of the request.
    pub async fn update_delivery(
        &self,
        delivery: &DeliveryId,
        update: &UpdateDelivery<'_>,
        if_match: &str,
    ) -> Result<Tagged<Delivery>, RequestError> {
        let request = self
            .authorized(
                self.http
                    .requests
                    .patch(self.url(&["deliveries", delivery.as_str()])),
            )
            .header(CONTENT_TYPE, MERGE_PATCH_MEDIA_TYPE)
            .header(IF_MATCH, if_match)
            .json(update);
        self.send_tagged(request).await
    }

    /// Closes `delivery`, which starts no attempt from then on. A request
    /// repeated with the same `idempotency_key` within 24 hours returns the
    /// delivery again. Needs the scope `deliveries:write`.
    pub async fn close_delivery(
        &self,
        delivery: &DeliveryId,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self.post_once(&["deliveries", delivery.as_str(), "close"], idempotency_key);
        self.send(request).await
    }

    /// A page of what was corrected since `delivery` was created, the latest
    /// stored first. Needs the scope `deliveries:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `not_found`, or the failure of
    /// the request.
    pub async fn list_corrected_content(
        &self,
        delivery: &DeliveryId,
        query: &ListQuery<'_>,
    ) -> Result<Page<CorrectedContent>, RequestError> {
        let request = self.get(&["deliveries", delivery.as_str(), "corrected-content"]);
        self.send(request.query(query)).await
    }

    /// How many candidates annulling `item` in `delivery` would give how many
    /// points. Needs the scope `deliveries:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `not_found` for an item the
    /// delivery does not present, or the failure of the request.
    pub async fn get_annulment(
        &self,
        delivery: &DeliveryId,
        item: &ItemId,
    ) -> Result<Annulment, RequestError> {
        let path = ["deliveries", delivery.as_str(), "annulments", item.as_str()];
        self.send(self.get(&path)).await
    }

    /// Puts what `rescoring` names in the place of what `delivery` scores
    /// by, and returns the delivery, every completed attempt of which the
    /// kernel re-evaluates in the background. Needs the scope
    /// `deliveries:write`. A request with the same `idempotency_key` is
    /// answered without starting it again.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_request` for a
    /// version that declares other responses than the one it replaces, or
    /// the failure of the request.
    pub async fn rescore_delivery(
        &self,
        delivery: &DeliveryId,
        rescoring: &Rescoring,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self
            .post_once(
                &["deliveries", delivery.as_str(), "rescoring"],
                idempotency_key,
            )
            .json(rescoring);
        self.send(request).await
    }

    /// Deletes `delivery`, whose attempts are all completed, with every
    /// attempt and result of it; the kernel removes their data in the
    /// background. Needs the scope `deliveries:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `delivery_in_use` while an
    /// attempt is open, or the failure of the request.
    pub async fn delete_delivery(&self, delivery: &DeliveryId) -> Result<(), RequestError> {
        self.delete(&["deliveries", delivery.as_str()]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_policy_has_the_name_the_kernel_writes() {
        for policy in [
            ReviewPolicy::None,
            ReviewPolicy::Responses,
            ReviewPolicy::ResponsesAndSolutions,
        ] {
            let written = serde_json::to_value(policy).expect("a name");
            assert_eq!(written, policy.as_str());
        }
    }
}
