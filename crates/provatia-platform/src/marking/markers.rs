//! Who marks an examination: the staff members and the platform credentials
//! that an administrator chose, beside whom administrators alone are given its
//! responses, or every marker while none is chosen (`specs/platform/marking`
//! "Markers of an examination"). The module owns the table
//! `examination_markers`.

use std::collections::HashSet;

use axum::extract::State;
use provatia_api::{
    EntityTag, IfMatch, InvalidField, Members, RequestError, Tagged, json_pointer, member,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized_administrator, change};
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, NO_ADMINISTRATOR};
use crate::examinations;
use crate::examinations::endpoints::{found, unknown};
use crate::id::ExaminationId;
use crate::records::{AuditRecord, StaffActor};
use crate::state::ApiState;

/// The markers chosen for one examination at most.
const MAX_CHOSEN: usize = 1_000;

/// The condition that the marker whose identifier is `$marker` marks the
/// examination `$examination`: nobody is chosen for it, or they are, or they
/// are an administrator, who always does.
macro_rules! may_mark {
    ($examination:literal, $marker:literal) => {
        concat!(
            "(NOT EXISTS (SELECT FROM examination_markers AS chosen WHERE chosen.examination_id = ",
            $examination,
            ") OR EXISTS (SELECT FROM examination_markers AS chosen WHERE chosen.examination_id = ",
            $examination,
            " AND chosen.marker_id = ",
            $marker,
            ") OR EXISTS (SELECT FROM staff_members WHERE staff_member_id = ",
            $marker,
            " AND 'administrator' = ANY(roles)))"
        )
    };
}
pub(crate) use may_mark;

/// Who marks an examination.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = MarkersOfExamination)]
pub(crate) struct ChosenMarkers {
    /// The staff members and the platform credentials that an administrator
    /// chose, by identifier. While there is none, every marker marks the
    /// examination.
    #[schema(value_type = Vec<String>, max_items = 1000)]
    markers: Vec<StaffActor>,
}

impl ChosenMarkers {
    /// The entity tag of what a change of the choice is made on.
    fn entity_tag(&self) -> EntityTag {
        EntityTag::of_value(&self.markers)
    }

    /// The choice as it is answered.
    fn tagged(self) -> Tagged<Self> {
        Tagged::new(self.entity_tag(), self)
    }
}

/// Reads the identifier of a staff member or of a platform credential.
fn marker(value: &Value) -> Result<StaffActor, String> {
    member::identifier(value)
        .map(StaffActor::StaffMember)
        .or_else(|_| member::identifier(value).map(StaffActor::PlatformCredential))
        .map_err(|_| "must identify a staff member or a platform credential".to_owned())
}

/// The markers chosen for `examination`, of the organisation `transaction`
/// acts for, in order of identifier.
async fn load(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<ChosenMarkers, sqlx::Error> {
    let markers = sqlx::query_as(
        "SELECT marker AS actor, marker_id AS actor_id FROM examination_markers
         WHERE examination_id = $1 ORDER BY marker_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    Ok(ChosenMarkers { markers })
}

/// Gives `examination`, of the organisation `transaction` acts for, `chosen`
/// in the place of the markers it has.
async fn replace(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    chosen: &[StaffActor],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM examination_markers WHERE examination_id = $1")
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
    let (kinds, ids): (Vec<&str>, Vec<Uuid>) = chosen
        .iter()
        .map(|marker| (marker.kind(), marker.uuid()))
        .unzip();
    sqlx::query(
        "INSERT INTO examination_markers (organization_id, examination_id, marker, marker_id)
         SELECT provatia_current_organization(), $1, * FROM unnest($2::text[], $3::uuid[])",
    )
    .bind(examination)
    .bind(kinds)
    .bind(ids)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Refuses each of `named` that is not among `held` and cannot mark: neither a
/// staff member, not deactivated, with the marker role, nor a valid platform
/// credential with `marks:write`, of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns 422, naming each by its position, or the database's error.
async fn refuse_who_cannot_mark(
    transaction: &mut PgConnection,
    named: &[StaffActor],
    held: &[StaffActor],
) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = named.iter().map(|marker| marker.uuid()).collect();
    let marking: Vec<Uuid> = sqlx::query_scalar(
        "SELECT staff_member_id FROM staff_members
         WHERE staff_member_id = ANY($1) AND 'marker' = ANY(roles) AND deactivated_at IS NULL
         UNION ALL
         SELECT platform_credential_id FROM platform_credentials
         WHERE platform_credential_id = ANY($1) AND 'marks:write' = ANY(scopes)
           AND revoked_at IS NULL AND coalesce(expires_at > now(), true)",
    )
    .bind(ids)
    .fetch_all(transaction)
    .await?;
    let known: HashSet<Uuid> = marking
        .into_iter()
        .chain(held.iter().map(|marker| marker.uuid()))
        .collect();
    let refused: Vec<InvalidField> = named
        .iter()
        .enumerate()
        .filter(|(_, marker)| !known.contains(&marker.uuid()))
        .map(|(position, marker)| {
            InvalidField::new(
                json_pointer(&["markers", &position.to_string()]),
                format!(
                    "no staff member with the marker role, and no platform credential with \
                     marks:write, is {marker}"
                ),
            )
        })
        .collect();
    if refused.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(refused).into())
    }
}

/// Refuses `marker` the responses of `examination`, of the organisation
/// `transaction` acts for, when an administrator chose others.
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(super) async fn refuse_unchosen(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    marker: StaffActor,
) -> Result<(), ApiError> {
    let may_mark: bool = sqlx::query_scalar(concat!("SELECT ", may_mark!("$1", "$2")))
        .bind(examination)
        .bind(marker.uuid())
        .fetch_one(transaction)
        .await?;
    if may_mark {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::NotAssigned,
            "an administrator chose others to mark the examination",
        ))
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/markers",
    operation_id = "read_markers",
    tag = "marking",
    summary = "Read who marks an examination",
    description = "The markers that an administrator chose, those who can mark no more included; while there is \
                   none, every marker marks the examination. Administrators mark it whether or not they are chosen.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The markers chosen, in order of identifier", body = ChosenMarkers, headers(
            ("ETag" = String, description = "The entity tag of what the next choice is made on"),
        )),
        (status = 403, description = NO_ADMINISTRATOR),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Tagged<ChosenMarkers>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let mut transaction = authorized_administrator(state.pool(), organization, actor).await?;
    found(&mut transaction, examination).await?;
    let chosen = load(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(chosen.tagged())
}

#[utoipa::path(
    put,
    path = "/examinations/{examination}/markers",
    operation_id = "choose_markers",
    tag = "marking",
    summary = "Choose who marks an examination",
    description = "Puts the markers named in the place of those chosen, in any state of the examination; none has \
                   every marker mark it, as when it was created. Whoever is left out is given no response of it any \
                   more, the ones they hold are free for others, and the marks they gave count and stay as they \
                   are. A marker chosen before may be named again though they can mark no more.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IfMatch),
    request_body(content = ChosenMarkers, content_type = "application/json"),
    responses(
        (status = 200, description = "The markers chosen, in order of identifier", body = ChosenMarkers, headers(
            ("ETag" = String, description = "The entity tag of what the next choice is made on"),
        )),
        (status = 403, description = NO_ADMINISTRATOR),
        (status = 422, description = "A marker named is neither a staff member with the marker role nor a valid platform credential with `marks:write`, or they are more than 1,000: `invalid_request`"),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn put(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    if_match: IfMatch,
    named: Result<PathId<ExaminationId>, ApiError>,
    mut members: Members<ApiError>,
) -> Result<Tagged<ChosenMarkers>, ApiError> {
    let PathId(examination) = named?;
    let named = members.required_list("markers", ..=MAX_CHOSEN, marker);
    let named = members.finish(named)?;
    let mut markers = named.clone();
    markers.sort_unstable_by_key(|marker| marker.uuid());
    markers.dedup();
    let chosen = change(
        &state.database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Administration,
        async |transaction| {
            examinations::lock(&mut *transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            let held = load(&mut *transaction, examination).await?;
            let is_carried_out = held.markers == markers;
            if_match.check_put(&held.entity_tag(), is_carried_out)?;
            if is_carried_out {
                return Ok(Changed::unchanged(held));
            }
            refuse_who_cannot_mark(&mut *transaction, &named, &held.markers).await?;
            replace(transaction, examination, &markers).await?;
            let record = AuditRecord::new("examination.choose_markers", &examination);
            Ok(Changed::recorded(ChosenMarkers { markers }, record))
        },
    )
    .await?;
    Ok(chosen.tagged())
}
