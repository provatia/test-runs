//! The credentials of CAT engines a request carries for a test with
//! adaptive sections, which are passed to the kernel with its delivery and
//! kept nowhere else.

use std::fmt;

use provatia_api::{Members, member};
use provatia_kernel_client::{CatEngineCredentials, Secret};
use utoipa::ToSchema;

use crate::api::problem::ApiError;

/// The CAT engines a request's credentials name at most, the kernel's
/// bound.
const MAX_CAT_ENGINES: usize = 16;

/// The credentials of a CAT engine the adaptive sections of a test
/// reference, as `POST /v1/deliveries` of the kernel takes them.
#[derive(ToSchema)]
#[schema(as = CatEngineCredentials)]
pub(crate) struct EngineCredentials {
    /// The engine reference: the `href` of the `qti-adaptive-engine-ref`
    /// that names the engine.
    engine: String,
    /// The OAuth 2.0 client the engine registered the kernel as.
    client_id: String,
    /// The client's secret.
    client_secret: String,
    /// The URL of the token endpoint that grants the client access tokens.
    token_endpoint: String,
}

impl EngineCredentials {
    /// The credentials the member `cat_engine_credentials` of `members`
    /// holds, none when it is absent; the kernel checks each string.
    pub(crate) fn read(members: &mut Members<ApiError>) -> Vec<Self> {
        members
            .optional_each("cat_engine_credentials", 0..=MAX_CAT_ENGINES, |entry| {
                let engine = entry.required("engine", member::string);
                let client_id = entry.required("client_id", member::string);
                let client_secret = entry.required("client_secret", member::string);
                let token_endpoint = entry.required("token_endpoint", member::string);
                Some(Self {
                    engine: engine?,
                    client_id: client_id?,
                    client_secret: client_secret?,
                    token_endpoint: token_endpoint?,
                })
            })
            .unwrap_or_default()
    }
}

impl fmt::Debug for EngineCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineCredentials")
            .field("engine", &self.engine)
            .finish_non_exhaustive()
    }
}

impl From<EngineCredentials> for CatEngineCredentials {
    fn from(credentials: EngineCredentials) -> Self {
        Self {
            engine: credentials.engine,
            client_id: credentials.client_id,
            client_secret: Secret(credentials.client_secret),
            token_endpoint: credentials.token_endpoint,
        }
    }
}
