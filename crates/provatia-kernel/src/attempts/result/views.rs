//! An item of a result as a role sees it, such as a scorer reading an essay,
//! or as the candidate saw it: the item version the candidate was delivered,
//! in the QTI view of that role, with the candidate's responses, the values
//! the attempt's template processing drew, and the outcomes of the version
//! that scored it.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::QtiValue;
use provatia_api::member;
use provatia_qti::{Identifier, View};
use provatia_qti_runtime::{Feedback, ItemKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::super::candidate::AssetGrant;
use super::super::presentation::{self, Catalogs, PresentedStimulus};
use super::super::recorded;
use super::super::session::AttemptSession;
use super::not_found;
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::asset_urls;
use crate::asset_urls::AssetUrls;
use crate::content::cache::ContentCache;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A QTI view, which selects the rubric blocks an item shows.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
enum RoleView {
    #[serde(rename = "author")]
    Author,
    #[serde(rename = "candidate")]
    Candidate,
    #[serde(rename = "proctor")]
    Proctor,
    #[serde(rename = "scorer")]
    Scorer,
    #[serde(rename = "testConstructor")]
    TestConstructor,
    #[serde(rename = "tutor")]
    Tutor,
}

impl RoleView {
    fn view(self) -> View {
        match self {
            RoleView::Author => View::Author,
            RoleView::Candidate => View::Candidate,
            RoleView::Proctor => View::Proctor,
            RoleView::Scorer => View::Scorer,
            RoleView::TestConstructor => View::TestConstructor,
            RoleView::Tutor => View::Tutor,
        }
    }
}

impl member::Enumeration for RoleView {}

/// An item of a result in the QTI view of a role.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ResultItemView {
    /// The item's key, as the result names it.
    key: String,
    /// The view the item is in.
    view: RoleView,
    /// The item version the candidate was delivered, as QTI XML, as the
    /// view shows it: the rubric blocks of the view, and its declarations,
    /// processing, and feedback, with path-absolute asset URLs. Template
    /// processing is not applied; `template_values` holds what it drew for
    /// the attempt. In the view `candidate`, the item as the attempt
    /// presented it, its choices in their order and those values in their
    /// places, without feedback.
    markup: String,
    /// The shared stimuli the item presents, as in the item view.
    stimuli: Vec<PresentedStimulus>,
    /// The candidate's responses, by response identifier, each in the JSON
    /// binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// The values the item's template processing drew for the attempt, by
    /// template variable, each in the JSON binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    template_values: BTreeMap<Identifier, Value>,
    /// The item's outcome variables, by identifier, each in the JSON binding
    /// of QTI values, as of the result's current revision: those of the
    /// version that scored it, which a rescoring may have put in the place of
    /// the version delivered.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    outcomes: BTreeMap<Identifier, Value>,
    /// The outcomes the item declares externally scored that await their
    /// score.
    #[schema(value_type = Vec<String>)]
    awaiting_scores: Vec<Identifier>,
    /// How many seconds after this response the asset URLs remain valid, as
    /// in the item view.
    asset_urls_valid_seconds: u64,
}

/// The path of an item of an attempt's result.
#[derive(Debug, Deserialize)]
pub(crate) struct ResultItemPath {
    attempt: String,
    item_key: String,
}

/// The view an item of a result is asked for in, as the query gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ViewQuery {
    /// The QTI view: `author`, `candidate`, `proctor`, `scorer`,
    /// `testConstructor`, or `tutor`.
    #[param(value_type = RoleView)]
    view: Option<String>,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/items/{item_key}",
    operation_id = "get_result_item",
    tag = "results",
    summary = "Retrieve an item of a result in a role's view",
    description = "An item the completed attempt presented, as the version the candidate was delivered, in the QTI \
                   view the query names: the rubric blocks of that view, and the item's declarations, processing, and \
                   feedback, or, in the view `candidate`, the item as the attempt presented it; with the candidate's \
                   responses, the values template processing drew for the attempt, the item's outcomes, and those \
                   awaiting an external score.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("item_key" = String, Path, description = "The item's key, as the result names it"),
        ViewQuery,
    ),
    responses(
        (status = 200, description = "The item in the view", body = ResultItemView),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, an identifier of another type, an attempt not completed, or no such item in its result: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The view is missing, or is not a QTI view: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get_item(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    State(asset_urls): State<AssetUrls>,
    path: Result<Path<ResultItemPath>, PathRejection>,
    query: Result<Query<ViewQuery>, QueryRejection>,
) -> Result<Json<ResultItemView>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let Path(ResultItemPath {
        attempt,
        item_key: key,
    }) = path?;
    let id: AttemptId = provatia_api::from_path(&attempt)?;
    let view = match query?.0.view {
        Some(view) => member::enumerated::<RoleView>(&Value::from(view)),
        None => Err("is required".to_owned()),
    }
    .map_err(|detail| ApiError::invalid_request(vec![Invalid::field("view", detail)]))?;
    let missing =
        || ApiError::not_found(format!("the result of the attempt {id} has no item {key}"));
    let key: ItemKey = key.parse().map_err(|_| missing())?;
    let (mut transaction, attempt) = AttemptSession::begin_completed_item(
        &credential.database,
        &cache,
        (credential.tenant, id),
        &key,
    )
    .await?
    .ok_or_else(|| not_found(id))?;
    let index = attempt
        .index_of(&key)
        .filter(|index| attempt.was_presented(*index))
        .ok_or_else(missing)?;
    let planned = attempt.planned(index)?;
    let (content, session) = attempt.item(&key)?;
    let delivered_content = attempt.delivered_content(&mut transaction).await?;
    let delivered = delivered_content.item_version(planned.item, planned.version)?;
    let grant = AssetGrant::current(&mut transaction, &asset_urls, &attempt).await?;
    let stimuli = presentation::stimuli(
        &mut transaction,
        (&cache, credential.tenant),
        (&delivered_content, delivered),
        grant.signed(),
        // A role other than the candidate's is given no catalog card.
        &mut Catalogs::new(None),
    )
    .await?;
    transaction.commit().await?;
    let location = &delivered.location;
    let mut shown = match view {
        RoleView::Candidate => session.presented(&delivered.content, Feedback::Withheld),
        role => delivered.content.item().view(role.view()),
    };
    let assets = asset_urls::root_url(grant.signed(), location.root);
    shown.rewrite_asset_references(presentation::asset_url(&assets, &location.path));
    Ok(Json(ResultItemView {
        key: key.to_string(),
        view,
        markup: shown.to_xml(),
        stimuli,
        responses: recorded::responses(content.item(), &session),
        template_values: recorded::template_values(content.item(), &session),
        outcomes: recorded::outcomes(content.item(), &session),
        awaiting_scores: session
            .awaiting_external_scores(content)
            .into_iter()
            .map(|(outcome, _)| outcome.clone())
            .collect(),
        asset_urls_valid_seconds: grant.seconds_valid(&asset_urls, attempt.record.now),
    }))
}
