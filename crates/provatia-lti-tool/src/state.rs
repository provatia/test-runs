//! The state the endpoints and score publication share, and whether an
//! instance with it can serve.

use std::sync::Arc;

use axum::Router;
use provatia_kernel_client::{ApiCredential, Client, HttpClient};
use provatia_lti::{AccessTokenCache, KeySet, KeySetCache, SigningKey};
use provatia_service::Service;
use provatia_service::frame_scripts::{self, FrameScriptHashes, FrameScriptsFailure};
use provatia_service::health::reachable;
use provatia_service::sealing::SealingKeys;
use sqlx::PgPool;
use thiserror::Error;

use crate::configuration::Configuration;
use crate::endpoints;
use crate::id::RegistrationId;
use crate::registrations::{self, Registration};
use crate::signing_keys::{self, NewKey, ParsedKeys, SigningKeyError};

/// The database, the configuration, the hash sources of the player bundle, the
/// HTTP client, the learning platforms' key sets and access tokens, and the
/// signing keys this instance has parsed.
#[derive(Debug, Clone)]
pub struct ToolState {
    pub(crate) pool: PgPool,
    pub(crate) configuration: Arc<Configuration>,
    /// Of the scripts the player runs in frames.
    pub(crate) frame_scripts: Arc<FrameScriptHashes>,
    /// The HTTP client of the tool's requests to the kernel and to
    /// learning platforms, whose timeouts bound how long a launch waits and
    /// how long a score's publication takes.
    pub(crate) http: HttpClient,
    pub(crate) key_sets: Arc<KeySetCache>,
    /// The access tokens learning platforms granted, which score
    /// publication uses until they expire.
    pub(crate) access_tokens: Arc<AccessTokenCache>,
    parsed_keys: Arc<ParsedKeys>,
}

impl ToolState {
    /// The state of a tool configured by `configuration` on `pool`, with a
    /// signing key generated and stored first when the tool has none.
    ///
    /// # Errors
    ///
    /// Returns why the player bundle's hash sources cannot be read, or a
    /// signing key be generated, stored, or read.
    ///
    /// # Panics
    ///
    /// Panics if the TLS backend cannot be initialised.
    pub async fn load(pool: PgPool, configuration: Configuration) -> Result<Self, StateError> {
        let frame_scripts = frame_scripts::read(&configuration.player_directory).await?;
        signing_keys::insert(&pool, &configuration.secret_keys, NewKey::First).await?;
        let http = HttpClient::new().repeating();
        let state = Self {
            pool,
            configuration: Arc::new(configuration),
            frame_scripts: Arc::new(frame_scripts),
            key_sets: Arc::new(KeySetCache::new(http.reqwest().clone())),
            access_tokens: Arc::default(),
            http,
            parsed_keys: Arc::default(),
        };
        state.signing_key().await?;
        Ok(state)
    }

    /// A client of the configured kernel that authenticates with
    /// `credential`, through the tool's HTTP client.
    pub(crate) fn kernel(&self, credential: ApiCredential) -> Client {
        Client::with_http_client(
            self.http.clone(),
            self.configuration.kernel_url.clone(),
            credential,
        )
    }

    /// The keys the tool's secrets are sealed under.
    fn secret_keys(&self) -> &SealingKeys {
        &self.configuration.secret_keys
    }

    /// The registration `id`, if it is stored.
    pub(crate) async fn registration(
        &self,
        id: RegistrationId,
    ) -> Result<Option<Registration>, sqlx::Error> {
        registrations::load(&self.pool, self.secret_keys(), id).await
    }

    /// The key that signs the tool's messages now.
    pub(crate) async fn signing_key(&self) -> Result<Arc<SigningKey>, SigningKeyError> {
        signing_keys::load(&self.pool, self.secret_keys(), &self.parsed_keys).await
    }

    /// The key set the tool publishes now.
    pub(crate) async fn key_set(&self) -> Result<KeySet, SigningKeyError> {
        let keys = signing_keys::list(&self.pool, self.secret_keys(), &self.parsed_keys).await?;
        Ok(keys.iter().map(AsRef::as_ref).collect())
    }
}

/// Why a tool cannot start.
#[derive(Debug, Error)]
pub enum StateError {
    /// The directory of the player bundle is not one.
    #[error(transparent)]
    Bundle(#[from] FrameScriptsFailure),
    /// The signing key cannot be generated, stored, or read.
    #[error(transparent)]
    SigningKey(#[from] SigningKeyError),
}

impl Service for ToolState {
    fn router(&self) -> Router {
        endpoints::router(self.clone())
    }

    fn pools(&self) -> Vec<(String, PgPool)> {
        vec![("main".to_owned(), self.pool.clone())]
    }

    /// Whether the key that signs now is read from the tool's database, as
    /// signing a message requires.
    async fn ready(&self) -> bool {
        reachable("signing key", self.signing_key()).await
    }
}
