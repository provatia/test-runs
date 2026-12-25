//! The review of a completed attempt: what the candidate may see of it, as
//! its review policy, its own or its delivery's, allows within each item's
//! session control; and the review policy a client gives one attempt.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::member;
use provatia_qti::binding::to_json;
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{Identifier, TestFeedbackAccess};
use provatia_qti_runtime::{Feedback, ItemControl};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use super::candidate::{AssetGrant, last_number, read_stored};
use super::following::AttemptStatus;
use super::plan::DeliveredItem;
use super::portable::{self, PortableInteraction};
use super::presentation::{self, CardDocument, CatalogCard, Catalogs, PresentedStimulus};
use super::recorded;
use super::result::ResultStatus;
use super::session::{AttemptSession, begin_reading};
use super::{AttemptState, not_found};
use crate::api::body::Members;
use crate::api::problem::{
    ApiCredentialProblems, ApiError, CandidateSessionTokenProblems, Code, Problem,
};
use crate::asset_urls;
use crate::asset_urls::AssetUrls;
use crate::attempts::authentication::Candidate;
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::database::Transaction;
use crate::deliveries::ReviewPolicy;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use provatia_api::QtiValue;

/// What the candidate may see of a completed attempt.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AttemptReview {
    #[serde(flatten)]
    status: AttemptStatus,
    /// The `status` of the attempt's result: while it awaits a score, what
    /// the review shows may change.
    result_status: ResultStatus,
    /// The review policy that holds for the attempt, which decides what
    /// `items` holds: the one a client gave the attempt, or else its
    /// delivery's.
    review_policy: ReviewPolicy,
    /// The test feedback with access `atEnd` that the test's outcomes make
    /// visible, of the test and then of each test part, each as QTI XML
    /// with path-absolute asset URLs.
    test_feedback: Vec<String>,
    /// The cards of the catalogs of `test_feedback` that the attempt's PNP
    /// document selects, as the item view selects them, each naming its
    /// feedback; absent for an attempt without a PNP document.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    catalog_cards: Option<Vec<CatalogCard>>,
    /// The items presented in the attempt that the review policy and each
    /// item's session control let the candidate review, in the order of
    /// their numbers: none under the review policy `none`.
    items: Vec<ReviewedItem>,
    /// The numbers of the questions of the items the candidate could have
    /// opened and did not, and could review had they: none under the review
    /// policy `none`. An item that a pre-condition or a branch rule passed
    /// over has no number, and the review says nothing of it.
    not_presented: Vec<usize>,
    /// The numbers of the questions of the items whose effective
    /// `allow-review` is false, which the review leaves out whether the
    /// attempt presented them or not: none under the review policy `none`.
    not_reviewable: Vec<usize>,
    /// How many seconds after this response the asset URLs of the review
    /// remain valid, as in the item view.
    asset_urls_valid_seconds: u64,
}

/// An item as the candidate reviews it.
#[derive(Debug, Serialize, ToSchema)]
struct ReviewedItem {
    /// The item's key, as the item view gave it.
    item: String,
    /// The number of the item's first question, which the item view stated.
    #[schema(minimum = 1)]
    number: usize,
    /// The number of its last question, where the item stands for several,
    /// as its `data-questions` states.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 2)]
    last_number: Option<usize>,
    /// The item as QTI XML, as the candidate was shown it, in the version
    /// delivered, which a rescoring leaves as it was, without catalogs,
    /// with the feedback its final outcomes make visible where the review
    /// policy shows solutions and the effective `show-feedback` is true or
    /// the item is adaptive, and with path-absolute asset URLs.
    markup: String,
    /// The shared stimuli the item presents, as in the item view.
    stimuli: Vec<PresentedStimulus>,
    /// The candidate's responses, by response identifier, each in the JSON
    /// binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// Where the review policy shows solutions and the effective
    /// `show-solution` is true: the correct response of each response
    /// variable, in the JSON binding of QTI values, NULL where it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, value_type = Option<BTreeMap<String, QtiValue>>)]
    correct_responses: Option<BTreeMap<Identifier, Value>>,
    /// Where `correct_responses` is given: the item's outcomes, by outcome
    /// identifier, in the JSON binding of QTI values, without those that
    /// await an external score. The correct responses and the outcomes are
    /// those of the version that scored the item, which a rescoring may have
    /// put in the place of the version delivered.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, value_type = Option<BTreeMap<String, QtiValue>>)]
    outcomes: Option<BTreeMap<Identifier, Value>>,
    /// The item's portable custom interactions, in document order, each as
    /// the item view gives it, with the state it last reported.
    portable_custom_interactions: Vec<PortableInteraction>,
    /// The cards of the catalogs of the item and its stimuli that the
    /// attempt's PNP document selects, as the item view selects them: the
    /// item's, then each stimulus's, in the order of `stimuli` and of each
    /// document; absent for an attempt without a PNP document.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    catalog_cards: Option<Vec<CatalogCard>>,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/review",
    operation_id = "get_attempt_review",
    tag = "candidate",
    summary = "Review the completed attempt",
    description = "What the candidate may see of the completed attempt: whether its result awaits a score, the test \
                   feedback with access `atEnd` the \
                   test's outcomes make visible, and the items the review policy that holds for the attempt, as it is \
                   now, its own or else its delivery's, and each \
                   item's session control allow. Under `responses`, an item whose effective `allow-review` is true \
                   is shown with the candidate's responses; under `responses_and_solutions`, also its correct \
                   responses and outcomes where `show-solution` is true, and its feedback where `show-feedback` is true or the item is adaptive.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    responses(
        (status = 200, description = "The review", body = AttemptReview),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is not completed: `attempt_not_completed`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn review(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(asset_urls): State<AssetUrls>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<AttemptReview>, ApiError> {
    let verified = candidate.verify_in_snapshot(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let (mut transaction, attempt) =
        AttemptSession::begin_completed(verified.opening, &cache, (candidate.tenant, id))
            .await?
            .ok_or_else(|| {
                ApiError::new(
                    Code::AttemptNotCompleted,
                    "the attempt is not completed, so it has no review",
                )
            })?;
    let result_status = sqlx::query_scalar("SELECT status FROM results WHERE attempt_id = $1")
        .bind(id)
        .fetch_one(&mut *transaction)
        .await?;
    let policy = attempt.record.review_policy;
    let grant = AssetGrant::current(&mut transaction, &asset_urls, &attempt).await?;
    let at_end = attempt
        .session
        .feedback(&attempt.record.content)
        .into_iter()
        .filter(|feedback| feedback.access == TestFeedbackAccess::AtEnd)
        .collect();
    let pnp_document = read_stored(attempt.record.pnp_document.clone()).await?;
    let mut catalogs = Catalogs::new(pnp_document.as_ref());
    let test_feedback = presentation::test_feedback(
        &attempt.record.content,
        at_end,
        grant.signed(),
        &mut catalogs,
    );
    let reviewed = if policy == ReviewPolicy::None {
        ReviewedItems::default()
    } else {
        let delivered = attempt.delivered_content(&mut transaction).await?;
        let reviewed = Reviewed {
            cache: &cache,
            candidate: &candidate,
            attempt: &attempt,
            delivered: &delivered,
            grant: &grant,
            pnp_document: pnp_document.as_ref(),
            solutions: policy == ReviewPolicy::ResponsesAndSolutions,
        };
        reviewed.items(&mut transaction).await?
    };
    transaction.commit().await?;
    Ok(Json(AttemptReview {
        status: attempt.status(),
        result_status,
        review_policy: policy,
        test_feedback,
        catalog_cards: catalogs.into_cards(),
        items: reviewed.items,
        not_presented: reviewed.not_presented,
        not_reviewable: reviewed.not_reviewable,
        asset_urls_valid_seconds: grant.valid_seconds,
    }))
}

/// The items of an attempt in its review, and the numbers of the questions
/// of the others.
#[derive(Default)]
struct ReviewedItems {
    items: Vec<ReviewedItem>,
    not_presented: Vec<usize>,
    not_reviewable: Vec<usize>,
}

/// What the review of an attempt's items is made with.
struct Reviewed<'a> {
    cache: &'a ContentCache,
    candidate: &'a Candidate,
    attempt: &'a AttemptSession,
    /// The content the attempt was delivered, whose markup the candidate
    /// was shown.
    delivered: &'a CachedTest,
    grant: &'a AssetGrant,
    /// The attempt's PNP document, which selects the catalog cards of each
    /// item reviewed.
    pnp_document: Option<&'a PnpDocument>,
    /// Whether the review policy shows solutions.
    solutions: bool,
}

impl Reviewed<'_> {
    /// The review of each item the attempt presented whose session control
    /// allows it, in the order of their numbers, each with the catalog cards
    /// of its own documents; and the numbers of the items it leaves out. The
    /// items are numbered as delivered, however many questions a version that
    /// scored one states.
    async fn items(&self, transaction: &mut Transaction) -> Result<ReviewedItems, ApiError> {
        let attempt = self.attempt;
        let mut reviewed = ReviewedItems::default();
        let numbers = attempt.session.question_numbers(self.delivered);
        let mut given: Vec<(usize, RangeInclusive<usize>)> = numbers
            .into_iter()
            .enumerate()
            .filter_map(|(index, numbers)| Some((index, numbers?)))
            .collect();
        given.sort_unstable_by_key(|(_, numbers)| *numbers.start());
        for (index, numbers) in given {
            let planned = attempt.planned(index)?;
            let Some(control) = attempt
                .session
                .item_control(&attempt.record.content, &planned.key)
            else {
                continue;
            };
            if !control.allow_review {
                reviewed.not_reviewable.extend(numbers);
                continue;
            }
            // An item the candidate left before it was presented has a row,
            // so an item is reviewed only when an attempt at it began.
            if !attempt.was_presented(index) {
                reviewed.not_presented.extend(numbers);
                continue;
            }
            let delivered = self.delivered.item_version(planned.item, planned.version)?;
            let mut catalogs = Catalogs::new(self.pnp_document);
            let markup = self.markup(planned, delivered, &mut catalogs)?;
            let stimuli = presentation::stimuli(
                transaction,
                (self.cache, self.candidate.tenant),
                (self.delivered, delivered),
                self.grant.signed(),
                &mut catalogs,
            )
            .await?;
            let (_, session) = attempt.item(&planned.key)?;
            let portable_custom_interactions = portable::presented(
                delivered,
                &session,
                self.grant.signed(),
                attempt.interaction_states(index),
            )?;
            reviewed.items.push(self.item(
                (numbers, planned),
                control,
                markup,
                (stimuli, portable_custom_interactions),
                catalogs,
            )?);
        }
        Ok(reviewed)
    }

    /// The markup of the item `planned`, delivered as `delivered`, as the
    /// candidate reviews it: with the feedback
    /// `TestSession::item_feedback` gives where the review policy returns item
    /// feedback, withheld otherwise; once `catalogs` has collected the cards
    /// it selects in it.
    fn markup(
        &self,
        planned: &DeliveredItem,
        delivered: &CachedItem,
        catalogs: &mut Catalogs<'_>,
    ) -> Result<String, ApiError> {
        let (_, session) = self.attempt.item(&planned.key)?;
        let feedback = self
            .solutions
            .then(|| {
                self.attempt
                    .session
                    .item_feedback(&self.attempt.record.content, &planned.key)
            })
            .flatten()
            .unwrap_or(Feedback::Withheld);
        let mut shown = session.presented(&delivered.content, feedback);
        let location = &delivered.location;
        let assets = asset_urls::root_url(self.grant.signed(), location.root);
        shown.rewrite_asset_references(presentation::asset_url(&assets, &location.path));
        Ok(catalogs.markup(CardDocument::Item, shown))
    }

    /// The review of the item `planned`, whose questions have `numbers`, shown
    /// as `markup` with `stimuli` and `portable_custom_interactions`, which the
    /// attempt presented and whose session control `control` allows review,
    /// with the cards `catalogs` collected in its documents.
    fn item(
        &self,
        (numbers, planned): (RangeInclusive<usize>, &DeliveredItem),
        control: ItemControl,
        markup: String,
        (stimuli, portable_custom_interactions): (Vec<PresentedStimulus>, Vec<PortableInteraction>),
        catalogs: Catalogs<'_>,
    ) -> Result<ReviewedItem, ApiError> {
        let (content, session) = self.attempt.item(&planned.key)?;
        let solution = (self.solutions && control.show_solution)
            .then(|| session.solution(content))
            .flatten();
        let correct_responses = solution.map(|solution| {
            content
                .item()
                .response_declarations
                .iter()
                .filter_map(|declaration| {
                    let value = solution.get(&declaration.identifier)?;
                    Some((
                        declaration.identifier.clone(),
                        to_json(value, declaration.cardinality),
                    ))
                })
                .collect()
        });
        Ok(ReviewedItem {
            item: planned.key.to_string(),
            number: *numbers.start(),
            last_number: last_number(&numbers),
            markup,
            stimuli,
            responses: recorded::responses(content.item(), &session),
            outcomes: correct_responses.is_some().then(|| {
                let mut outcomes = recorded::declared_outcomes(content.item(), &session);
                for (awaiting, _) in session.awaiting_external_scores(content) {
                    outcomes.remove(awaiting);
                }
                outcomes
            }),
            correct_responses,
            portable_custom_interactions,
            catalog_cards: catalogs.into_cards(),
        })
    }
}

/// A review policy a client gives one completed attempt.
#[derive(Debug, ToSchema)]
struct AttemptReviewPolicy {
    /// The review policy, which holds for the attempt in the place of its
    /// delivery's.
    review_policy: ReviewPolicy,
}

impl AttemptReviewPolicy {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let review_policy = members.required("review_policy", member::enumerated::<ReviewPolicy>);
        members.finish(review_policy.map(|review_policy| Self { review_policy }))
    }
}

#[utoipa::path(
    put,
    path = "/attempts/{attempt}/review-policy",
    operation_id = "set_attempt_review_policy",
    tag = "attempts",
    summary = "Give a completed attempt its own review policy",
    description = "Gives the completed attempt a review policy of its own, which holds for its review in the place of \
                   its delivery's, whatever the delivery's becomes. The same request repeated \
                   changes nothing more.",
    params(("attempt" = AttemptId, Path, description = "The attempt, completed")),
    request_body(content = AttemptReviewPolicy, content_type = "application/json"),
    responses(
        (status = 204, description = "The attempt's review policy is the one given"),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is not completed: `attempt_not_completed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn set_review_policy(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let request = AttemptReviewPolicy::read(body)?;
    // A time limit or an end that has passed completes the attempt first.
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let state: AttemptState = sqlx::query_scalar(
        "UPDATE retrievable_attempts SET review_policy = $2 WHERE attempt_id = $1 RETURNING state",
    )
    .bind(id.uuid())
    .bind(request.review_policy)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    // Dropped, the transaction leaves the attempt as it was.
    if state != AttemptState::Completed {
        return Err(ApiError::new(
            Code::AttemptNotCompleted,
            format!("the attempt {id} is not completed, so it has no review policy of its own"),
        ));
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
