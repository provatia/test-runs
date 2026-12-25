//! What an administrator sets for their whole organisation, by the endpoint
//! `/v1/organization`: the retention of its candidates'
//! [photos], and that of its closed
//! [examinations](crate::examinations::retention). Each has its audit
//! action, so that the audit trail says which was changed. The module owns
//! no table.

use std::ops::RangeInclusive;

use axum::extract::State;
use provatia_api::{EntityTag, IfMatch, MergePatch, Tagged, member};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized_administrator, change};
use crate::api::problem::{
    AdministratorChangeProblems, AdministratorProblems, ApiError, Code, MergePatchProblems,
    Problem, ServiceProblems,
};
use crate::candidates::photos;
use crate::database::Database;
use crate::examinations::retention::{self, NextExaminationDeletion};
use crate::records::{AuditRecord, StaffActor};

/// What the administrators of an organisation set for the whole of it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Organization {
    /// The days a candidate's photo is held after the later of its storage
    /// and the close of the last examination its record has an entry in,
    /// from 1 to 1,095; `null` while the organisation holds no photos, as
    /// it does until an administrator turns them on.
    #[schema(required = true, minimum = 1, maximum = 1095)]
    photo_retention_days: Option<i32>,
    /// The days after its close at which a closed examination is deleted,
    /// from 30 to 3,650; `null` while closed examinations stay, as they do
    /// until an administrator gives them a retention.
    #[schema(required = true, minimum = 30, maximum = 3650)]
    examination_retention_days: Option<i32>,
    /// The closed examination deleted first; `null` while closed
    /// examinations stay, or none is closed.
    #[schema(required = true)]
    next_examination_deletion: Option<NextExaminationDeletion>,
}

/// A change to the organisation, as a JSON merge patch.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateOrganization {
    /// The days a candidate's photo is held, from 1 to 1,095, which turns
    /// photos on; or `null`, which turns them off and erases every photo.
    #[schema(value_type = Option<i32>, required = false, minimum = 1, maximum = 1095)]
    photo_retention_days: Option<Retention>,
    /// The days after its close at which a closed examination is deleted,
    /// from 30 to 3,650, and none sooner than 7 days after this change; or
    /// `null`, with which closed examinations stay.
    #[schema(value_type = Option<i32>, required = false, minimum = 30, maximum = 3650)]
    examination_retention_days: Option<Retention>,
}

/// The days of a retention, or `None` to take it away.
type Retention = Option<i32>;

impl UpdateOrganization {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let photo_retention_days = members.optional("photo_retention_days", |value| {
            retention_within(value, photos::RETENTION_DAYS)
        });
        let examination_retention_days = members.optional("examination_retention_days", |value| {
            retention_within(value, retention::DAYS)
        });
        members.finish(Some(Self {
            photo_retention_days,
            examination_retention_days,
        }))
    }
}

/// The retention `value` gives, of the days of `range`.
fn retention_within(value: &Value, range: RangeInclusive<i32>) -> Result<Retention, String> {
    if value.is_null() {
        Ok(None)
    } else {
        member::integer_within(value, range).map(Some)
    }
}

/// The settings of the organisation `transaction` acts for.
async fn load(transaction: &mut PgConnection) -> Result<Organization, sqlx::Error> {
    let (photo_retention_days, examination_retention_days) = sqlx::query_as(
        "SELECT photo_retention_days, examination_retention_days FROM organizations",
    )
    .fetch_one(&mut *transaction)
    .await?;
    Ok(Organization {
        photo_retention_days,
        examination_retention_days,
        next_examination_deletion: retention::load_next(transaction).await?,
    })
}

#[utoipa::path(
    get,
    path = "/organization",
    operation_id = "get_organization",
    tag = "staff-members",
    summary = "Retrieve the organisation",
    description = "Whether the organisation holds its candidates' photos, and for how long; and whether its closed \
                   examinations are deleted, after how many days, and which first.",
    responses(
        (status = 200, description = "The organisation", body = Organization, headers(
            ("ETag" = String, description = "The entity tag of what a change of the organisation changes"),
        )),
        AdministratorProblems,
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn get_organization(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
) -> Result<Tagged<Organization>, ApiError> {
    let mut transaction =
        authorized_administrator(&pool, authenticated.organization(), authenticated.actor())
            .await?;
    let organization = load(&mut transaction).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateOrganization>(organization))
}

#[utoipa::path(
    patch,
    path = "/organization",
    operation_id = "update_organization",
    tag = "staff-members",
    summary = "Change the organisation",
    description = "Turns the photos of the organisation's candidates on with the days each is held, changes those \
                   days, or with `null` turns them off and erases every photo at once. Gives closed examinations \
                   the days after which each is deleted, with the candidate records it leaves without an entry and \
                   in no group, changes those days, or with `null` keeps closed examinations; none is deleted \
                   sooner than 7 days after the last change.",
    params(IfMatch),
    request_body(content = UpdateOrganization, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The organisation, changed", body = Organization, headers(
            ("ETag" = String, description = "The entity tag of what a change of the organisation changes"),
        )),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorChangeProblems,
        MergePatchProblems,
        (status = 422, description = "A retention is not a whole number of days within its bounds, or a member is unknown: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn update_organization(
    State(database): State<Database>,
    authenticated: Authenticated,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<Organization>, ApiError> {
    let request = UpdateOrganization::read(patch)?;
    let organization = authenticated.organization();
    change(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        async |transaction| {
            let StaffActor::StaffMember(administrator) = authenticated.staff_actor() else {
                return Err(ApiError::new(
                    Code::AdministratorRequired,
                    "the operation is an administrator's",
                ));
            };
            sqlx::query("SELECT FROM organizations FOR NO KEY UPDATE")
                .execute(&mut *transaction)
                .await?;
            let held = load(transaction).await?;
            if_match.check(&EntityTag::of::<UpdateOrganization>(&held))?;
            let mut records = Vec::new();
            if let Some(days) = request.photo_retention_days
                && photos::update_retention(transaction, days).await?
            {
                records.push(AuditRecord::new(
                    "organization.set_photo_retention",
                    &organization,
                ));
            }
            if let Some(days) = request.examination_retention_days
                && retention::update(transaction, days, administrator).await?
            {
                records.push(AuditRecord::new(
                    "organization.set_examination_retention",
                    &organization,
                ));
            }
            let changed = Tagged::of::<UpdateOrganization>(load(transaction).await?);
            Ok(Changed::of_each(changed, records, Vec::new()))
        },
    )
    .await
}
