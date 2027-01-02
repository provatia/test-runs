//! Results held back: staff who look into the result of an entry keep it out
//! of every release but one that names the entry, and out of what the
//! examination is said to await (`specs/platform/results-release` "Holding
//! results back"). The hold stands in the columns of the entry.

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, member};
use serde::Serialize;
use utoipa::ToSchema;

use super::releases::{MAX_ENTRIES_NAMED, faults, list_named, refuse_unknown};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code};
use crate::examinations::{self, endpoints::unknown, entries, withdrawals};
use crate::id::{EntryId, ExaminationId};
use crate::records::AuditRecord;
use crate::state::ApiState;

/// A request to hold results back.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct HeldResults {
    /// The entries, 1 to 1,000, whose results are held back.
    #[schema(min_items = 1, max_items = 1000)]
    entries: Vec<EntryId>,
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, min_length = 1, max_length = 500)]
    reason: Option<String>,
}

impl HeldResults {
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let entries = members.required_list("entries", 1..=MAX_ENTRIES_NAMED, member::identifier);
        let reason = members.optional("reason", withdrawals::reason);
        members.finish(entries.map(|entries| Self { entries, reason }))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/hold",
    operation_id = "hold_results",
    tag = "results",
    summary = "Hold results back",
    description = "Holds the results of the entries back that the request names, final or not, before the close too, as \
                   while one is looked into. Nobody awaits their release any more: `POST \
                   /v1/examinations/{examination}/release` leaves them out, and the assessment platform releases \
                   none by itself, until a release names them. One held back already stays as it is, with who did and \
                   why. Their candidates are told nothing.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = HeldResults, content_type = "application/json"),
    responses(
        (status = 200, description = "What is held back, as the request states it", body = HeldResults),
        (status = 409, description = "The results of an entry the request names are released, each named: `results_released`"),
        (status = 422, description = "The body is invalid, or names an entry the examination does not have: `invalid_request`"),
    ),
    security(("staff_session" = ["results:release"]), ("platform_credential" = ["results:release"])),
)]
pub(crate) async fn hold(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<HeldResults>, ApiError> {
    let PathId(examination) = named?;
    let once = key.of(members.fingerprint("hold results", &[examination.uuid().as_bytes()]));
    let request = HeldResults::read(members)?;
    let by = authenticated.staff_actor();
    act_once(
        &state.database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Scope(Scope::ResultsRelease),
        &once,
        examination.to_string(),
        async |transaction| {
            examinations::lock_shared(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            let HeldResults { entries, reason } = &request;
            refuse_unknown(transaction, examination, entries).await?;
            let is_new = entries::update_held(transaction, entries, by, reason.as_deref()).await?;
            // Read after the change, which waits for a release under way.
            let held = list_named(transaction, examination, entries).await?;
            let released = faults(entries, |entry| {
                held.iter()
                    .any(|held| held.id == *entry && held.released_at.is_some())
                    .then(|| format!("the results of the entry {entry} are released"))
            });
            if !released.is_empty() {
                return Err(ApiError::new(
                    Code::ResultsReleased,
                    "the results of an entry the request names are released, so none is held back",
                )
                .with_errors(released.into_iter().map(Into::into)));
            }
            let answer = Json(request.clone());
            Ok(if is_new {
                Changed::recorded(answer, AuditRecord::new("results.hold", &examination))
            } else {
                Changed::unchanged(answer)
            })
        },
        async |_| Ok(Json(request.clone())),
    )
    .await
}
