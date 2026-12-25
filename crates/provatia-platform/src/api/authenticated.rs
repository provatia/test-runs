//! Who makes a request to a staff endpoint: a staff member, through the
//! staff session the request carries in its cookie, or a client of the
//! organisation, through the platform credential it sends as a bearer token
//! (`specs/platform/api-conventions` "Kinds of endpoint").

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use provatia_api::{BearerError, bearer_token};
use provatia_service::telemetry::RequestContext;
use sqlx::PgConnection;

use super::problem::{ApiError, Code};
use super::session::{StaffSession, require_confirmation};
use crate::id::{OrganizationId, StaffSessionId};
use crate::platform_credentials;
use crate::records::{Actor, StaffActor};
use crate::state::ApiState;

/// The realm of a platform credential's challenge.
const REALM: &str = "platform_credential";

/// The staff actor a request to a staff endpoint authenticates as, and their
/// organisation. A request that carries a bearer token in its `Authorization`
/// header is a platform credential's, and any other a staff session's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Authenticated {
    organization: OrganizationId,
    actor: StaffActor,
    /// The staff session, when a staff member makes the request.
    session: Option<StaffSessionId>,
}

impl Authenticated {
    /// The actor's organisation.
    pub(crate) const fn organization(self) -> OrganizationId {
        self.organization
    }

    /// The actor of what the request changes.
    pub(crate) const fn actor(self) -> Actor {
        Actor::from_staff(self.actor)
    }

    /// The staff actor, as which the request takes and marks responses.
    pub(crate) const fn staff_actor(self) -> StaffActor {
        self.actor
    }

    /// Refuses the request, in `transaction`, which acts for its
    /// organisation, unless a staff member makes it who confirmed who they
    /// are in the last minutes.
    ///
    /// # Errors
    ///
    /// As [`require_confirmation`], and `administrator_required` for a
    /// platform credential, which has nobody to confirm.
    pub(crate) async fn require_confirmation(
        self,
        transaction: &mut PgConnection,
    ) -> Result<(), ApiError> {
        let session = self.session.ok_or_else(|| {
            ApiError::new(
                Code::AdministratorRequired,
                "the operation is an administrator's",
            )
        })?;
        require_confirmation(transaction, session).await
    }
}

impl FromRequestParts<ApiState> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &ApiState) -> Result<Self, ApiError> {
        if let Some(secret) = bearer_token(&parts.headers) {
            let (organization, credential) =
                platform_credentials::authenticate(state.pool(), secret)
                    .await?
                    .ok_or_else(|| {
                        ApiError::new(
                            Code::Unauthenticated,
                            "the request needs an Authorization header of the form Bearer \
                             <platform credential>, with a credential that is neither revoked \
                             nor expired, or the cookie of a staff session",
                        )
                        .with_challenge(REALM, Some(BearerError::InvalidToken))
                    })?;
            if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
                context.set_actor(credential);
            }
            return Ok(Self {
                organization,
                actor: StaffActor::PlatformCredential(credential),
                session: None,
            });
        }
        let session = StaffSession::from_request_parts(parts, state)
            .await
            .map_err(|error| match error.code() {
                Code::Unauthenticated => error.with_challenge(REALM, None),
                _ => error,
            })?;
        Ok(Self {
            organization: session.signed_in.organization,
            actor: StaffActor::StaffMember(session.signed_in.staff_member),
            session: Some(session.id),
        })
    }
}
