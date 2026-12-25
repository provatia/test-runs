//! Deep linking: an instructor's deep linking request opens the picker, in
//! which the instructor links an open delivery of the tenant or creates
//! one from a test, and the tool returns a resource link bound to it.
//! `sessions` keeps each request until its user chooses.

pub(crate) mod sessions;

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use provatia_kernel_client::{
    Client, ContentDescription, CreateDelivery, Cursor, Delivery, DeliveryId, DeliveryQuery,
    DeliveryState, ExternalScored, ProblemCode, RequestError, ReviewPolicy, TestId, TestQuery,
};
use provatia_lti::{
    DeepLinkingResponse, DeepLinkingSettings, Launch, LineItem, ResourceLinkItem, random_hex,
};
use serde::Deserialize;

use self::sessions::Session;
use crate::binding::Binding;
use crate::deep_links;
use crate::id::{DeepLinkId, RegistrationId};
use crate::pages::strings::Text;
use crate::pages::{Pages, Picker, Step};
use crate::published_score;
use crate::registrations::Registration;
use crate::state::ToolState;

/// The custom parameter of a returned resource link that names the deep
/// link it binds to, which every launch of the link carries.
pub(crate) const DEEP_LINK_PARAMETER: &str = "provatia_deep_link";

/// What the picker's URL may ask for: the page of each list, and the text
/// the tests' titles are searched for.
#[derive(Debug, Deserialize)]
pub(crate) struct PickerQuery {
    deliveries: Option<String>,
    tests: Option<String>,
    title: Option<String>,
}

/// The instructor's choice: an open delivery, or a test to create a
/// delivery of with a review policy; and the link's attempt limit, empty
/// for none; or `cancel`, which links nothing.
#[derive(Debug, Deserialize)]
pub(crate) struct Choice {
    delivery: Option<String>,
    test: Option<String>,
    review_policy: Option<ReviewPolicy>,
    #[serde(default)]
    attempt_limit: String,
    cancel: Option<String>,
}

/// Opens the picker for `launch`, a deep linking request of the learning
/// platform of `registration_id` with `settings`: keeps the request, and
/// sends the browser to the picker. A learner is refused, since the picker
/// shows every open delivery and test of the tenant and creates deliveries,
/// and a learning platform that accepts no resource link is told so.
pub(crate) async fn begin(
    state: &ToolState,
    pages: Pages<'_>,
    registration_id: RegistrationId,
    launch: &Launch,
    settings: &DeepLinkingSettings,
) -> Response {
    if launch.is_learner() {
        return pages.refusal(Step::Choice, StatusCode::FORBIDDEN, Text::LearnerLinks);
    }
    if !settings.accepts_resource_links() {
        return pages.refusal(
            Step::Choice,
            StatusCode::BAD_REQUEST,
            Text::NoResourceLinkAccepted,
        );
    }
    let id = random_hex();
    let session = Session {
        registration_id,
        deployment_id: launch.deployment_id.clone(),
        return_url: settings.deep_link_return_url.clone(),
        data: settings.data.clone(),
        locale: pages.locale,
        deep_link: None,
    };
    if let Err(error) = sessions::insert(&state.pool, &id, &session).await {
        return fail(pages, "a deep linking request cannot be kept", &error);
    }
    Redirect::to(pages.urls.picker(&id).as_str()).into_response()
}

/// The picker of the deep linking session `id`: a page of the tenant's open
/// deliveries and one of its tests, as `query` asks.
pub(crate) async fn picker(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<PickerQuery>,
) -> Response {
    let pages = Pages::new(&state.configuration.public_urls, &headers);
    let (pages, registration) = match load_session(&state, pages, &id).await {
        Ok((pages, session, _)) if session.deep_link.is_some() => {
            return pages.refusal(Step::Choice, StatusCode::NOT_FOUND, Text::ChoiceMade);
        }
        Ok((pages, _, registration)) => (pages, registration),
        Err(refusal) => return refusal,
    };
    let kernel = state.kernel(registration.api_credential);
    let delivery_cursor = query.deliveries.map(Cursor::from);
    let test_cursor = query.tests.map(Cursor::from);
    let title = query.title.as_deref().filter(|title| !title.is_empty());
    let delivery_query = DeliveryQuery {
        test: None,
        state: Some(DeliveryState::Open),
        cursor: delivery_cursor.as_ref(),
    };
    let test_query = TestQuery {
        title,
        cursor: test_cursor.as_ref(),
        ..TestQuery::default()
    };
    let (deliveries, tests) = tokio::join!(
        kernel.list_deliveries(&delivery_query),
        kernel.list_tests(&test_query),
    );
    let (deliveries, tests) = match (deliveries, tests) {
        (Ok(deliveries), Ok(tests)) => (deliveries, tests),
        (Err(error), _) | (_, Err(error)) => return kernel_failure(pages, &error),
    };
    pages.picker(&Picker {
        action: &pages.urls.picker(&id),
        deliveries: &deliveries,
        tests: &tests,
        title,
    })
}

/// Links what the instructor chose in the deep linking session `id`, and
/// returns the resource link to the learning platform, or no link when they
/// cancelled (Deep Linking 2.0, section 2.3). The session ends with
/// its first choice, and a choice posted again, as by a second click whose
/// first answer the browser dropped, returns the link of that one, whatever
/// it chooses.
pub(crate) async fn choose(
    State(state): State<ToolState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(choice): Form<Choice>,
) -> Response {
    let pages = Pages::new(&state.configuration.public_urls, &headers);
    link(&state, pages, &id, choice)
        .await
        .unwrap_or_else(|refusal| refusal)
}

/// [`choose`], or the page that refuses the choice.
async fn link(
    state: &ToolState,
    pages: Pages<'_>,
    id: &str,
    choice: Choice,
) -> Result<Response, Response> {
    let (pages, session, registration) = load_session(state, pages, id).await?;
    if choice.cancel.is_some() {
        return return_items(state, pages, &session, &registration, &[]).await;
    }
    let kernel = state.kernel(registration.api_credential.clone());
    let deep_link = if let Some(deep_link) = session.deep_link {
        deep_link
    } else {
        let picker = pages.urls.picker(id);
        let choosing = Pages {
            way_back: Some(&picker),
            ..pages
        };
        let binding = chosen(choosing, &kernel, id, choice).await?;
        sessions::update(&state.pool, id, session.registration_id, &binding)
            .await
            .map_err(|error| fail(pages, "a deep link cannot be stored", &error))?
            .ok_or_else(|| expired(pages))?
    };
    respond(state, pages, &kernel, &session, &registration, deep_link).await
}

/// The deep linking session `id` and its learning platform's registration,
/// with the pages in the language of its launch; or the one of `pages` that
/// refuses it.
async fn load_session<'a>(
    state: &ToolState,
    pages: Pages<'a>,
    id: &str,
) -> Result<(Pages<'a>, Session, Registration), Response> {
    let session = sessions::load(&state.pool, id)
        .await
        .map_err(|error| fail(pages, "a deep linking request cannot be read", &error))?
        .ok_or_else(|| expired(pages))?;
    let registration = state
        .registration(session.registration_id)
        .await
        .map_err(|error| fail(pages, "a learning platform cannot be read", &error))?
        .ok_or_else(|| expired(pages))?;
    let pages = Pages {
        locale: session.locale,
        ..pages
    };
    Ok((pages, session, registration))
}

/// What `choice`, made in the deep linking session `id`, binds its link to: an
/// open delivery, or a new one of the latest version of a test; or the page
/// of `pages` that refuses it, which leads back to the picker.
async fn chosen(
    pages: Pages<'_>,
    kernel: &Client,
    id: &str,
    choice: Choice,
) -> Result<Binding, Response> {
    let refuse =
        |reason: Text| pages.refusal(Step::Choice, StatusCode::UNPROCESSABLE_ENTITY, reason);
    let attempt_limit =
        attempt_limit(&choice.attempt_limit).map_err(|()| refuse(Text::AttemptLimitInvalid))?;
    let delivery = match (choice.delivery, choice.test, choice.review_policy) {
        (Some(delivery), None, _) => {
            open_delivery(pages, kernel, &DeliveryId::from(delivery)).await?
        }
        (None, Some(test), Some(review_policy)) => {
            create_delivery(pages, kernel, &TestId::from(test), review_policy, id).await?
        }
        _ => {
            return Err(refuse(Text::NothingChosen));
        }
    };
    Ok(Binding {
        delivery: delivery.id,
        attempt_limit,
    })
}

/// The delivery `id`, when it is open; or the page that refuses it.
async fn open_delivery(
    pages: Pages<'_>,
    kernel: &Client,
    id: &DeliveryId,
) -> Result<Delivery, Response> {
    let delivery = kernel
        .get_delivery(id)
        .await
        .map_err(|error| kernel_failure(pages, &error))?;
    if delivery.state == DeliveryState::Open {
        return Ok(delivery);
    }
    Err(pages.refusal(Step::Choice, StatusCode::CONFLICT, Text::DeliveryClosed))
}

/// A new delivery of the latest version of `test` with `review_policy`,
/// created once for the deep linking session `session_id`; or the page that
/// refuses it, when a person must mark the test, which nobody can here, or
/// it has adaptive sections, whose CAT engine credentials only the API takes.
async fn create_delivery(
    pages: Pages<'_>,
    kernel: &Client,
    test: &TestId,
    review_policy: ReviewPolicy,
    session_id: &str,
) -> Result<Delivery, Response> {
    let refuse = |status: StatusCode, reason: Text| pages.refusal(Step::Choice, status, reason);
    let query = TestQuery {
        ids: &[test.as_str()],
        ..TestQuery::default()
    };
    let test = kernel
        .list_tests(&query)
        .await
        .map_err(|error| kernel_failure(pages, &error))?
        .data
        .pop()
        .ok_or_else(|| refuse(StatusCode::NOT_FOUND, Text::NotFound))?;
    if test.external_scored.contains(&ExternalScored::Human) {
        return Err(refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            Text::TestNeedsMarker,
        ));
    }
    let description = kernel
        .describe_content_version(&test.id, test.version)
        .await
        .map_err(|error| kernel_failure(pages, &error))?;
    if !description.adaptive_sections.is_empty() {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, Text::AdaptiveTest));
    }
    let request = CreateDelivery {
        test: &test.id,
        test_version: test.version,
        title: None,
        review_policy,
        ends_at: None,
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: None,
        part_schedule: &[],
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    // One choice of a session creates one delivery, which a repeated post
    // returns. Another choice, as after a first whose answer was lost, has a
    // key of its own, since the kernel refuses a key with another request.
    let idempotency_key = format!(
        "deep-linking-{session_id}-{}-{}-{}",
        test.id,
        test.version,
        review_policy.as_str()
    );
    kernel
        .create_delivery(&request, &idempotency_key)
        .await
        .map_err(|error| kernel_failure(pages, &error))
}

/// The page that returns to the learning platform of `session` the resource
/// link that names `deep_link`, titled as its delivery and with the line item
/// of its test, as the kernel describes both now.
async fn respond(
    state: &ToolState,
    pages: Pages<'_>,
    kernel: &Client,
    session: &Session,
    registration: &Registration,
    deep_link: DeepLinkId,
) -> Result<Response, Response> {
    let binding = deep_links::load(&state.pool, session.registration_id, deep_link)
        .await
        .map_err(|error| fail(pages, "a deep link cannot be read", &error))?
        .ok_or_else(|| expired(pages))?
        .binding;
    let delivery = kernel
        .get_delivery(&binding.delivery)
        .await
        .map_err(|error| kernel_failure(pages, &error))?;
    let description = kernel
        .describe_content_version(&delivery.test, delivery.test_version)
        .await
        .map_err(|error| kernel_failure(pages, &error))?;
    let item = ResourceLinkItem {
        title: Some(delivery.title),
        custom: BTreeMap::from([(DEEP_LINK_PARAMETER.to_owned(), deep_link.to_string())]),
        line_item: line_item(&description),
    };
    return_items(state, pages, session, registration, &[item]).await
}

/// The page that posts `items`, none when the user cancelled, to the learning
/// platform of `session`.
async fn return_items(
    state: &ToolState,
    pages: Pages<'_>,
    session: &Session,
    registration: &Registration,
    items: &[ResourceLinkItem],
) -> Result<Response, Response> {
    let signing_key = state.signing_key().await.map_err(|error| {
        fail(
            pages,
            "no signing key signs a deep linking response",
            &error,
        )
    })?;
    let response = DeepLinkingResponse::sign(
        &signing_key,
        &registration.platform,
        &session.deployment_id,
        &session.return_url,
        session.data.as_deref(),
        items,
    )
    .map_err(|error| fail(pages, "a deep linking response cannot be signed", &error))?;
    Ok(pages.deep_linking_response(&response))
}

/// The line item of a link to a delivery of the test version `description`
/// describes: out of the maximum it declares for `SCORE`, when it declares
/// one above 0, which Deep Linking 2.0, section 3.2, requires of a line
/// item's `scoreMaximum`; none otherwise.
fn line_item(description: &ContentDescription) -> Option<LineItem> {
    published_score::maximum(description).and_then(LineItem::new)
}

/// The attempt limit `text` states, `None` when it is empty; an error when
/// it is not a whole number from 1 to the largest the tool's database
/// stores.
fn attempt_limit(text: &str) -> Result<Option<NonZeroU32>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<NonZeroU32>()
        .ok()
        .filter(|limit| i32::try_from(limit.get()).is_ok())
        .map(Some)
        .ok_or(())
}

/// The page for a failure of the tool, which is logged with `context`.
fn fail(pages: Pages<'_>, context: &str, error: &(dyn std::error::Error + 'static)) -> Response {
    pages.failure(Step::Choice, context, error)
}

/// The page for a deep linking session that is over, or whose learning
/// platform is no longer registered.
fn expired(pages: Pages<'_>) -> Response {
    pages.refusal(Step::Choice, StatusCode::NOT_FOUND, Text::ChoiceExpired)
}

/// The page for the kernel's refusal of a request of the picker, or its
/// failure.
fn kernel_failure(pages: Pages<'_>, error: &RequestError) -> Response {
    if error.is_refused_with(&ProblemCode::InvalidRequest) {
        let status = StatusCode::UNPROCESSABLE_ENTITY;
        return pages.refusal(Step::Choice, status, Text::NoSuchPage);
    }
    pages.kernel_failure(Step::Choice, error, Text::NotFound, Text::ChoicesNotRead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_limit_is_empty_or_a_whole_number_of_1_or_more() {
        assert_eq!(attempt_limit(""), Ok(None));
        assert_eq!(attempt_limit(" 3 "), Ok(NonZeroU32::new(3)));
        for refused in ["0", "-1", "1.5", "three", "2147483648"] {
            assert_eq!(attempt_limit(refused), Err(()), "{refused}");
        }
    }
}
