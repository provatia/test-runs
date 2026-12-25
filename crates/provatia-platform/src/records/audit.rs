//! The audit trail: an organisation's audit records, which a request with
//! `audit:read` lists in the order they were recorded, limited to an actor,
//! an action, a resource, and a range of time.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{InvalidField, Page, PageQuery};
use serde::Deserialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{Actor, AuditQuery, RecordedAudit};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::filter_text;
use crate::api::problem::{ApiError, AuditReadProblems, Problem, ServiceProblems};
use crate::id::{PlatformCredentialId, StaffMemberId};

/// The audit records a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AuditFilter {
    /// Only the records of this actor: the identifier of a staff member or
    /// of a platform credential, or `operator`.
    #[param(nullable = false)]
    actor: Option<String>,
    /// Only the records of this action, such as `entry.admit`.
    #[param(nullable = false)]
    action: Option<String>,
    /// Only the records of the resource of this identifier.
    #[param(nullable = false)]
    resource: Option<String>,
    /// Only the records of this time or later, in RFC 3339.
    #[param(value_type = Option<String>, format = DateTime, nullable = false)]
    from: Option<String>,
    /// Only the records of before this time, in RFC 3339.
    #[param(value_type = Option<String>, format = DateTime, nullable = false)]
    to: Option<String>,
}

/// The actor and the range of time of an audit filter, read.
#[derive(Debug)]
struct Checked {
    actor: Option<Actor>,
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
}

impl AuditFilter {
    /// The actor and the range of time the filter names, or each invalid
    /// parameter.
    fn check(&self) -> Result<Checked, Vec<InvalidField>> {
        let actor = self.actor.as_deref().map(actor).transpose();
        let action = filter_text("action", self.action.as_deref());
        let resource = filter_text("resource", self.resource.as_deref());
        let from = self
            .from
            .as_deref()
            .map(|from| time("from", from))
            .transpose();
        let to = self.to.as_deref().map(|to| time("to", to)).transpose();
        match (actor, action, resource, from, to) {
            (Ok(actor), Ok(()), Ok(()), Ok(from), Ok(to)) => Ok(Checked { actor, from, to }),
            (actor, action, resource, from, to) => Err([
                actor.err(),
                action.err(),
                resource.err(),
                from.err(),
                to.err(),
            ]
            .into_iter()
            .flatten()
            .collect()),
        }
    }
}

/// The actor `actor` names.
fn actor(actor: &str) -> Result<Actor, InvalidField> {
    if actor == Actor::Operator.to_string() {
        return Ok(Actor::Operator);
    }
    actor
        .parse::<StaffMemberId>()
        .map(Actor::StaffMember)
        .or_else(|_| {
            actor
                .parse::<PlatformCredentialId>()
                .map(Actor::PlatformCredential)
        })
        .map_err(|_| {
            InvalidField::new(
                "actor",
                "is the identifier of a staff member or of a platform credential, or operator",
            )
        })
}

/// The time the parameter `name` holds.
fn time(name: &'static str, value: &str) -> Result<OffsetDateTime, InvalidField> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| InvalidField::new(name, "is a time in RFC 3339"))
}

#[utoipa::path(
    get,
    path = "/audit-records",
    operation_id = "list_audit_records",
    tag = "audit",
    summary = "List the audit trail",
    description = "The organisation's audit records in the order they were recorded, a page at a time, limited to \
                   those the filters given match.",
    params(AuditFilter, PageQuery),
    responses(
        (status = 200, description = "A page of audit records", body = Page<RecordedAudit>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AuditReadProblems,
        (status = 422, description = "The actor, a time, the limit, or the cursor is invalid, or the action or the resource holds a control character: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["audit:read"]), ("platform_credential" = ["audit:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<AuditFilter>, QueryRejection>,
) -> Result<Json<Page<RecordedAudit>>, ApiError> {
    let Query(filter) = filter?;
    let (page, checked) = page?.0.validate_with(filter.check())?;
    let organization = authenticated.organization();
    let (mut transaction, _) =
        authorized(&pool, organization, authenticated.actor(), Scope::AuditRead).await?;
    let rows = super::list(
        &mut transaction,
        &AuditQuery {
            actor: checked.actor,
            action: filter.action.as_deref(),
            resource: filter.resource.as_deref(),
            from: checked.from,
            to: checked.to,
        },
        page,
    )
    .await?;
    transaction.commit().await?;
    let page = page.page(rows, |record| record.id.uuid().as_u128());
    Ok(Json(page))
}
