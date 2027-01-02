//! Saying that the key of a question is right that the answers of an
//! examination put in doubt (`specs/platform/results-release` "Key found
//! right"), which [`right_answers`] keeps.

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_kernel_client as kernel_client;

use super::corrected_content;
use super::endpoints::published_or_closed;
use super::right_answers::{self, KeyOfVersion};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::id::{ExaminationId, ItemId};
use crate::records::AuditRecord;
use crate::state::ApiState;

/// Refuses the key whose item the request names, for the reason `detail`.
fn refused(detail: String) -> ApiError {
    let field = InvalidField::new(json_pointer(&["item"]), detail);
    RequestError::Invalid(vec![field]).into()
}

/// The key `members` hold.
fn read(mut members: Members<ApiError>) -> Result<KeyOfVersion, ApiError> {
    let item = members.required("item", member::identifier::<ItemId>);
    let version = members.required("version", |version| {
        member::positive_integer(version).map(i32::cast_unsigned)
    });
    members.finish(item.zip(version).map(|(item, version)| KeyOfVersion {
        item: kernel_client::ItemId::from(item.to_string()),
        version,
    }))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/key-confirmation",
    operation_id = "confirm_key",
    tag = "results",
    summary = "Say that a key in doubt is right",
    description = "Says that staff have looked at a question whose key the answers of the examination put in doubt, \
                   and that it is right. `GET /v1/examinations/{examination}/release` states that question no longer \
                   among those whose keys are to be checked, nor does the examination await it, however many \
                   candidates answer it later. A later version of the item is judged anew: once one with another \
                   document is stored, a rescoring takes it over, and the key of the earlier is no longer said to be \
                   right. No result changes. A key that staff said is right already stays so.",
    params(("examination" = ExaminationId, Path, description = "The examination, published or closed"), IdempotencyKey),
    request_body(content = KeyOfVersion, content_type = "application/json"),
    responses(
        (status = 200, description = "The key said to be right", body = KeyOfVersion),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        (status = 422, description = "The body is invalid, the key of that version of the item is not in doubt, as while the answers are counted again, or a later version of the item is stored: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn confirm(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<KeyOfVersion>, ApiError> {
    let PathId(examination) = named?;
    let once = key.of(members.fingerprint("confirm a key", &[examination.uuid().as_bytes()]));
    let confirmed = read(members)?;
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let of = (examination, Scope::ResultsWrite);
    let (mut transaction, _, delivery) =
        published_or_closed(&state, organization, actor, of).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let KeyOfVersion { item, version } = &confirmed;
    if once.earlier(state.pool(), organization).await?.is_none()
        && corrected_content::is_corrected(&client, &delivery, item).await?
    {
        return Err(refused(format!(
            "a later version of {item} than {version} is stored: rescore the examination with it"
        )));
    }
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let Some(is_new) = right_answers::confirm(transaction, examination, &confirmed).await?
            else {
                return Err(refused(format!(
                    "the key of version {version} of {item} is not in doubt"
                )));
            };
            let records = if is_new {
                vec![
                    AuditRecord::new("examination.confirm_key", &examination),
                    AuditRecord::new(
                        "examination.confirm_key",
                        &format!("{item}/versions/{version}"),
                    ),
                ]
            } else {
                Vec::new()
            };
            Ok(Changed::of_each(
                Json(confirmed.clone()),
                records,
                Vec::new(),
            ))
        },
        async |_| Ok(Json(confirmed.clone())),
    )
    .await
}
