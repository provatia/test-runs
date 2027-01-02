//! Taking a response, to mark or to adjudicate: a marker takes the next one
//! of an item, sees it as the kernel's `scorer` view shows it, with nothing
//! that names the candidate, reads it again, also once they have marked it,
//! and returns it when they do not mark it.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use provatia_api::text::check_one_line;
use provatia_api::{Tagged, fingerprint, from_path};
use provatia_kernel_client::{BaseType, ContentDescription, QtiValue, RoleView};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::marks::endpoints::MarkView;
use super::marks::own::{self, GivenMarkView};
use super::marks::{self, Mark};
use super::outcome_values::{
    OutcomeRanges, ValueRange, described_item, least, markable, numbers, ranges_of,
};
use super::{HeldResponse, RESERVATION, ResponseState, TakenFor, markers};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::kernel::{self, ShownStimulus};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, Code, KernelProblems, NOT_CHOSEN};
use crate::api::{Created, created};
use crate::content::outcome_labels::label_of;
use crate::content::readings;
use crate::database::{Database, organization_transaction};
use crate::examinations;
use crate::id::{ExaminationId, FileId, OrganizationId, ResponseToMarkId};
use crate::records::{AuditRecord, StaffActor};
use crate::state::ApiState;

/// An outcome a marker gives a value, with what the value may be.
#[derive(Debug, Serialize, ToSchema)]
struct OutcomeToMark {
    /// The outcome's identifier.
    identifier: String,
    /// What the item says it means, its `interpretation`, when it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The type of its value: `float` or `integer`.
    base_type: String,
    /// The least value: the one the item declares, or 0 where it declares a
    /// greatest alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    minimum: Option<f64>,
    /// The greatest value, when the item declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
}

/// A response a marker has taken: the item, the candidate's responses, and
/// the outcomes to mark, named by an identifier of its own and by nothing
/// that names the candidate, the entry, or the attempt.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TakenResponse {
    /// The response's identifier.
    id: ResponseToMarkId,
    /// The title of its examination.
    examination_title: String,
    /// The item's number in the examination's test, unless each attempt may
    /// be given its items in an order of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The item's title.
    title: String,
    /// The kernel's base URL, against which the item's asset URLs, such as
    /// `/v1/assets/<grant>/…`, resolve.
    kernel_url: String,
    /// The item, as QTI XML in the `scorer` view, as the candidate saw it, with
    /// the scoring rubric of the version that scores it.
    markup: String,
    /// The shared stimuli the item presents.
    stimuli: Vec<ShownStimulus>,
    /// The candidate's responses, by response identifier, each in the JSON
    /// binding of QTI values; a file is named by its `id`, and not by the
    /// name the candidate gave it, which may be their own. `extension` holds
    /// that name's extension in lower case, when it has one of at most 10
    /// ASCII letters and digits.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>)]
    responses: Map<String, Value>,
    /// The outcomes to mark.
    outcomes: Vec<OutcomeToMark>,
    /// The two marks that the marker decides between, or has decided between,
    /// when they took the response for adjudication, without their markers.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    marks: Option<Vec<ShownMark>>,
    /// The last mark of those that the marker gave the response in other ranges
    /// than the outcomes have, and that do not count, if there is one: a
    /// rescoring has changed the ranges since.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    earlier_mark: Option<ShownMark>,
    /// The mark that the marker gave the response, where they read it again
    /// to change it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    own_mark: Option<MarkView>,
    /// The last mark that the marker gave in the examination and may still
    /// change, of those before their mark of this response, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    last_mark: Option<GivenMarkView>,
    /// Whether a mark of the response stands as it is recorded, so that its
    /// marker cannot change it, as in an examination that releases its results
    /// at completion or lets its candidates cancel theirs.
    stands_at_once: bool,
    /// Whether the candidate may read the comment of the marker's mark with
    /// their result, where a score rests on the mark, as the examination's
    /// `marker_comments_shown` stated when the marker took the response.
    comment_shown: bool,
    /// When the reservation of the response to the marker ends, or `null`
    /// once it has ended, as a repeat of the take and a marker who marked it
    /// find it.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    reservation_ends_at: Option<OffsetDateTime>,
}

/// A mark as a marker is shown it beside its response, without who gave it.
#[derive(Debug, Serialize, ToSchema)]
struct ShownMark {
    /// The value of each outcome, by its identifier.
    #[schema(value_type = BTreeMap<String, f64>)]
    values: Map<String, Value>,
    /// The range of each outcome, by its identifier, in the version of the item
    /// that the mark was given in.
    #[schema(value_type = BTreeMap<String, ValueRange>)]
    ranges: OutcomeRanges,
    /// What the marker noted, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    comment: Option<String>,
}

impl From<Mark> for ShownMark {
    fn from(mark: Mark) -> Self {
        Self {
            values: numbers(&mark.values),
            ranges: mark.ranges,
            comment: mark.comment,
        }
    }
}

/// The outcomes of `held` to mark, as `described` declares them.
fn outcomes_to_mark(
    held: &HeldResponse,
    described: &ContentDescription,
) -> Result<Vec<OutcomeToMark>, ApiError> {
    held.outcomes
        .iter()
        .map(|identifier| {
            let outcome = markable(described, identifier).ok_or_else(|| {
                ApiError::internal(
                    "an outcome to mark is not a single float or integer",
                    [("outcome", json!(identifier)), ("response", json!(held.id))],
                )
            })?;
            Ok(OutcomeToMark {
                identifier: identifier.clone(),
                label: label_of(outcome),
                base_type: if outcome.base_type == Some(BaseType::Integer) {
                    "integer"
                } else {
                    "float"
                }
                .to_owned(),
                minimum: least(outcome),
                maximum: outcome.maximum,
            })
        })
        .collect()
}

/// `response`, in the JSON binding of QTI values, with the extension of each
/// file it holds in place of its name, which the candidate chose.
fn without_file_names(mut response: Value) -> Value {
    fn unname(file: Option<&mut Value>) {
        let Some(file) = file.and_then(Value::as_object_mut) else {
            return;
        };
        let name = file.remove("name");
        let name = name.as_ref().and_then(Value::as_str);
        if let Some(extension) = name.and_then(kernel::extension) {
            file.insert("extension".to_owned(), json!(extension));
        }
    }
    unname(response.pointer_mut("/base/file"));
    let listed = response.pointer_mut("/list/file");
    for file in listed.and_then(Value::as_array_mut).into_iter().flatten() {
        unname(Some(file));
    }
    let fields = response.get_mut("record").and_then(Value::as_array_mut);
    for field in fields.into_iter().flatten() {
        unname(field.pointer_mut("/base/file"));
    }
    response
}

/// The marks of `held`, of the organisation `transaction` acts for, that
/// `marker` is shown: the two to decide between, when they have taken it for
/// adjudication or given the third mark, and the last of their own that waits
/// for a version that gives the ranges it was given in. A marker who took it for
/// a mark, and whose request is repeated once its marks await adjudication, is
/// shown none to decide between.
async fn shown_marks(
    transaction: &mut PgConnection,
    held: &HeldResponse,
    marker: StaffActor,
) -> Result<(Option<Vec<ShownMark>>, Option<ShownMark>), sqlx::Error> {
    let mut given = marks::list(transaction, &[held.id]).await?;
    given.retain(|mark| mark.replaced_at.is_none());
    let earlier = (given.iter())
        .rfind(|mark| mark.marked_by == marker && mark.other_ranges.is_some())
        .cloned();
    given.retain(|mark| mark.other_ranges.is_none());
    let adjudicates = match given.get(2) {
        Some(third) => third.marked_by == marker,
        None => held.state == ResponseState::AwaitingAdjudication && held.is_reserved_to(marker),
    };
    let to_decide = adjudicates.then(|| given.into_iter().take(2).map(ShownMark::from).collect());
    Ok((to_decide, earlier.map(ShownMark::from)))
}

/// The response `held` as the marker who took it, `authenticated`, is shown
/// it, or who gave it the mark `own`, read from the kernel of `state`.
async fn shown(
    state: &ApiState,
    authenticated: &Authenticated,
    held: &HeldResponse,
    own: Option<Mark>,
) -> Result<TakenResponse, ApiError> {
    let organization = authenticated.organization();
    let marker = authenticated.staff_actor();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let examination = examinations::load(&mut transaction, held.examination)
        .await?
        .ok_or_else(|| not_reserved(held.id))?;
    let (marks, earlier_mark) = shown_marks(&mut transaction, held, marker).await?;
    let before = own.as_ref().map(|own| own.id.uuid());
    let last =
        marks::list_changeable(&mut transaction, marker, held.examination, before, 1).await?;
    let stands_at_once = marks::load_stands_at_once(&mut transaction, held.id)
        .await?
        .ok_or_else(|| not_reserved(held.id))?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let item = client
        .get_result_item(&held.attempt, &held.key, RoleView::Scorer)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let (scored, described) = described_item(state, &client, organization, held).await?;
    readings::record_with_guide(state, authenticated, Scope::MarksWrite, &scored).await?;
    let ranges = ranges_of(&described, &held.outcomes);
    if held.is_reserved_to(marker) && held.shown_ranges.as_ref() != Some(&ranges) {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        super::update_shown_ranges(&mut transaction, (held.id, marker), &ranges).await?;
        transaction.commit().await?;
    }
    Ok(TakenResponse {
        id: held.id,
        examination_title: examination.settings.title.into(),
        number: held.number,
        title: held.title.clone(),
        kernel_url: state.kernel.url().as_url().to_string(),
        markup: item.markup,
        stimuli: item.stimuli.into_iter().map(ShownStimulus::from).collect(),
        responses: item
            .responses
            .into_iter()
            .map(|(identifier, value)| {
                let shown = without_file_names(value.0);
                (identifier.as_str().to_owned(), shown)
            })
            .collect(),
        outcomes: outcomes_to_mark(held, &described)?,
        marks,
        earlier_mark,
        comment_shown: own
            .as_ref()
            .map_or(held.comment_shown, |own| own.comment_shown),
        own_mark: own.map(MarkView::from),
        last_mark: last.into_iter().next().map(GivenMarkView::from),
        stands_at_once,
        reservation_ends_at: held
            .reservation
            .filter(|(by, _)| *by == marker)
            .map(|(_, at)| at + RESERVATION),
    })
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/items/{item_key}/next-response",
    operation_id = "take_next_response",
    tag = "marking",
    summary = "Take the next response of an item",
    description = "Reserves to the marker for 30 minutes a response of the item, chosen at random among those that \
                   await a mark from them, and returns it as the marker is shown it. One that is reserved to them \
                   already comes first, as after the kernel did not answer, and one that they have returned comes \
                   last. None is given whose entry is withdrawn or whose candidate cancelled the result.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("item_key" = String, Path, description = "The item's key, as the examination's test names it"),
        IdempotencyKey,
    ),
    responses(
        (status = 201, description = "The response, reserved to the marker", body = TakenResponse, headers(("Location" = String, description = "The path of the response"))),
        (status = 403, description = NOT_CHOSEN),
        (status = 409, description = "No response of the item awaits a mark from the marker: `no_response_to_mark`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn take(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    idempotency: IdempotencyKey,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Created<TakenResponse>, ApiError> {
    take_for(&state, &authenticated, idempotency, path?.0, TakenFor::Mark).await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/items/{item_key}/next-adjudication",
    operation_id = "take_next_adjudication",
    tag = "marking",
    summary = "Take the next response of an item that awaits adjudication",
    description = "Reserves to the marker for 30 minutes a response of the item whose two marks no resolution \
                   settles, chosen at random among those the marker gave neither mark of, and returns it as a \
                   response to mark is shown, with both marks and their comments, and without their markers. The \
                   marker's own mark settles it. \
                   A response taken while the kernel does not answer stays reserved to the marker, whom taking \
                   again gives it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("item_key" = String, Path, description = "The item's key, as the examination's test names it"),
        IdempotencyKey,
    ),
    responses(
        (status = 201, description = "The response, reserved to the marker", body = TakenResponse, headers(("Location" = String, description = "The path of the response"))),
        (status = 403, description = NOT_CHOSEN),
        (status = 409, description = "No response of the item awaits adjudication by the marker: `no_response_to_mark`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn take_adjudication(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    idempotency: IdempotencyKey,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Created<TakenResponse>, ApiError> {
    let taken_for = TakenFor::Adjudication;
    take_for(&state, &authenticated, idempotency, path?.0, taken_for).await
}

/// Takes the next response of an item, which `path` names after its
/// examination, for `taken_for`.
async fn take_for(
    state: &ApiState,
    authenticated: &Authenticated,
    idempotency: IdempotencyKey,
    (examination, key): (String, String),
    taken_for: TakenFor,
) -> Result<Created<TakenResponse>, ApiError> {
    let examination: ExaminationId = from_path(&examination)?;
    let (operation, awaited) = match taken_for {
        TakenFor::Mark => ("take a response", "a mark from"),
        TakenFor::Adjudication => ("take an adjudication", "adjudication by"),
    };
    let organization = authenticated.organization();
    let marker = authenticated.staff_actor();
    // A repeat is shown what the first took, so the take of another marker is
    // another request, though its key is the same.
    let once = idempotency.of(fingerprint(
        operation,
        &[
            examination.uuid().as_bytes(),
            key.as_bytes(),
            marker.uuid().as_bytes(),
        ],
    ));
    let held = change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::MarksWrite),
        &once,
        async |transaction| {
            markers::refuse_unchosen(&mut *transaction, examination, marker).await?;
            // No item's key holds a control character, and PostgreSQL takes
            // no text that holds U+0000.
            let held = match check_one_line(&key) {
                Ok(()) => {
                    super::update_reservation(transaction, examination, &key, marker, taken_for)
                        .await?
                }
                Err(_) => None,
            };
            if let (Some(held), TakenFor::Adjudication) = (&held, taken_for) {
                marks::update_adjudicated(transaction, held.id).await?;
            }
            let Some(held) = held else {
                if examinations::load(transaction, examination)
                    .await?
                    .is_none()
                {
                    return Err(examinations::endpoints::unknown(examination));
                }
                return Err(ApiError::new(
                    Code::NoResponseToMark,
                    format!("no response of the item {key} awaits {awaited} the marker"),
                ));
            };
            let record = AuditRecord::new("response.take", &held.id);
            Ok((held.id.to_string(), Changed::recorded(held, record)))
        },
        async |transaction, response| {
            markers::refuse_unchosen(&mut *transaction, examination, marker).await?;
            let response: ResponseToMarkId = recorded(&response)?;
            super::load(transaction, response)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no response is {response}")))
        },
    )
    .await?;
    let taken = shown(state, authenticated, &held, None).await?;
    Ok(created(format!("/v1/responses/{}", taken.id), taken))
}

#[utoipa::path(
    get,
    path = "/responses/{response}",
    operation_id = "get_taken_response",
    tag = "marking",
    summary = "Read a taken response again",
    description = "The response as it was given to the marker who took it, until it is marked or returned, or another \
                   marker takes it once its reservation has lapsed, and again, with their mark, to who marked it, \
                   while they may change that. Reading it leaves the reservation as it is.",
    params(("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker or marked by them")),
    responses(
        (status = 200, description = "The response", body = TakenResponse, headers(
            ("ETag" = String, description = "The entity tag of what a change of the marker's own mark is made on"),
        )),
        (status = 403, description = NOT_CHOSEN),
        (status = 404, description = "No response has the identifier that is reserved to the marker or that they may change their mark of, or it names another type: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(response): PathId<ResponseToMarkId>,
) -> Result<Tagged<TakenResponse>, ApiError> {
    let organization = authenticated.organization();
    authorize(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::MarksWrite,
    )
    .await?;
    let marker = authenticated.staff_actor();
    let (held, own) = held_by(&state, organization, response, marker).await?;
    let tag = own::entity_tag(own.as_ref());
    let shown = shown(&state, &authenticated, &held, own).await?;
    Ok(Tagged::new(tag, shown))
}

/// The response `response` of `organization`, when it is reserved to `marker`,
/// or with the mark they gave it, when they may change that; 404 otherwise, and
/// 403 when they mark its examination no more.
async fn held_by(
    state: &ApiState,
    organization: OrganizationId,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<(HeldResponse, Option<Mark>), ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = super::load(&mut transaction, response).await?;
    let own = marks::load_own(&mut transaction, response, marker).await?;
    let own = own.filter(|own| !own.stands).map(|own| own.mark);
    let held = held
        .filter(|held| own.is_some() || held.is_reserved_to(marker))
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "no response that the marker took, or may mark otherwise, is {response}"
            ))
        })?;
    markers::refuse_unchosen(&mut transaction, held.examination, marker).await?;
    transaction.commit().await?;
    Ok((held, own))
}

#[utoipa::path(
    get,
    path = "/responses/{response}/files/{file}",
    operation_id = "get_taken_response_file",
    tag = "marking",
    summary = "Download a file of a taken response",
    description = "A file the candidate uploaded as the response, in the media type the upload declared, as a \
                   download without its name, for the marker whom the response is returned to.",
    params(
        ("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker or marked by them"),
        ("file" = FileId, Path, description = "The file, as the response names it"),
    ),
    responses(
        (status = 200, description = "The file, as a download", content(("*/*")), headers(
            ("Content-Disposition" = String, description = "`attachment`"),
        )),
        (status = 403, description = NOT_CHOSEN),
        (status = 404, description = "No response has the identifier that is reserved to the marker or that they may change their mark of, it does not hold the file, or a path member names another type: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn get_file(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(response, file): PathIds<ResponseToMarkId, FileId>,
) -> Result<impl IntoResponse, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::MarksWrite).await?;
    let marker = authenticated.staff_actor();
    let (held, _) = held_by(&state, organization, response, marker).await?;
    let item = client
        .get_result_item(&held.attempt, &held.key, RoleView::Scorer)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let named = provatia_kernel_client::FileId::from(file.to_string());
    if !item
        .responses
        .values()
        .flat_map(QtiValue::files)
        .any(|held| held.id == named)
    {
        return Err(ApiError::not_found(format!(
            "no file of the response {response} is {file}"
        )));
    }
    kernel::download(&client, &named).await
}

#[utoipa::path(
    delete,
    path = "/responses/{response}/reservation",
    operation_id = "return_response",
    tag = "marking",
    summary = "Return a taken response",
    description = "Ends the reservation of a response the marker has taken, without a mark, so that another marker \
                   can take it.",
    params(("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker")),
    responses(
        (status = 204, description = "The response is returned"),
        (status = 409, description = "The response is not reserved to the marker: `response_not_reserved`"),
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn return_taken(
    State(database): State<Database>,
    authenticated: Authenticated,
    PathId(response): PathId<ResponseToMarkId>,
) -> Result<StatusCode, ApiError> {
    let marker = authenticated.staff_actor();
    change(
        &database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Scope(Scope::MarksWrite),
        async |transaction| {
            if !super::delete_reservation(transaction, response, marker).await? {
                return Err(match super::load(transaction, response).await? {
                    Some(_) => not_reserved(response),
                    None => ApiError::not_found(format!("no response is {response}")),
                });
            }
            Ok(Changed::recorded(
                StatusCode::NO_CONTENT,
                AuditRecord::new("response.return", &response),
            ))
        },
    )
    .await
}

/// The refusal of a marker's request on a response not reserved to them.
pub(crate) fn not_reserved(response: ResponseToMarkId) -> ApiError {
    ApiError::new(
        Code::ResponseNotReserved,
        format!("the response {response} is not reserved to the marker"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// platform/marking#File that no browser knows
    #[test]
    fn a_file_is_shown_by_the_extension_of_its_name_alone() {
        const MIME: &str = "application/octet-stream";
        let named = json!({ "id": "fil_1", "mime": MIME, "name": "Budi Santoso.IPYNB" });
        let shown = json!({ "id": "fil_1", "mime": MIME, "extension": "ipynb" });
        let values = |file: &Value| {
            [
                json!({ "base": { "file": file } }),
                json!({ "list": { "file": [file] } }),
                json!({ "record": [{ "name": "scan", "base": { "file": file } }] }),
            ]
        };
        assert_eq!(values(&named).map(without_file_names), values(&shown));
    }
}
