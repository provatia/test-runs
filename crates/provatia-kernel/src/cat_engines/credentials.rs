//! CAT engine credentials at rest: sealed by `provatia_service::sealing`
//! under a key of the kernel's configuration, each bound to the tenant,
//! delivery, and engine it was given for, so that a sealed value copied to
//! another row does not open.

use std::borrow::Cow;

use provatia_service::sealing::{OpenError, SealingKey, SealingKeys};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::Credentials;
use crate::id::{DeliveryId, TenantId};

/// The version of the stored form of credentials, which a sealed value's
/// plaintext carries.
const FORM_VERSION: u32 = 1;

/// The keys CAT engine credentials are sealed with: the first seals, and a
/// second, if there is one, is read alone.
#[derive(Debug, Clone)]
pub(crate) struct CredentialKeys(SealingKeys);

impl CredentialKeys {
    /// `keys`, as the keys of CAT engine credentials.
    pub(crate) const fn new(keys: SealingKeys) -> Self {
        Self(keys)
    }

    /// The second key, if there is one.
    pub(crate) const fn second(&self) -> Option<&SealingKey> {
        self.0.second()
    }

    /// `credentials`, given for the engine `engine` of `delivery` of
    /// `tenant`, sealed under the first key.
    pub(crate) fn seal(
        &self,
        credentials: &Credentials,
        (tenant, delivery, engine): (TenantId, DeliveryId, &str),
    ) -> Vec<u8> {
        let stored = serde_json::to_vec(&StoredCredentials::of(credentials))
            .expect("credentials of strings are written");
        self.0.seal(&stored, &context(tenant, delivery, engine))
    }

    /// The credentials `sealed` holds, sealed for the engine `engine` of
    /// `delivery` of `tenant`.
    ///
    /// # Errors
    ///
    /// Returns that the credentials were sealed under another key than
    /// these, or that they do not open for them.
    pub(crate) fn open(
        &self,
        sealed: &[u8],
        (tenant, delivery, engine): (TenantId, DeliveryId, &str),
    ) -> Result<Credentials, CredentialsOpenError> {
        let opened = self
            .0
            .open(sealed, &context(tenant, delivery, engine))
            .map_err(|error| match error {
                OpenError::OtherKey => CredentialsOpenError::OtherKey,
                OpenError::Unopened => CredentialsOpenError::Unopened,
            })?;
        let stored: StoredCredentials<'_> =
            serde_json::from_slice(&opened).map_err(|_| CredentialsOpenError::Unopened)?;
        if stored.version != FORM_VERSION {
            return Err(CredentialsOpenError::Unopened);
        }
        Ok(Credentials {
            client_id: stored.client_id.into_owned(),
            client_secret: stored.client_secret.into_owned(),
            token_endpoint: Url::parse(&stored.token_endpoint)
                .map_err(|_| CredentialsOpenError::Unopened)?,
        })
    }
}

/// Sealed credentials that do not open with the kernel's keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum CredentialsOpenError {
    /// They were sealed under another key.
    #[error("the credentials were sealed under another credential key")]
    OtherKey,
    /// They name one of the keys, but are not credentials it sealed for the
    /// tenant, delivery, and engine they are opened for, in the stored form
    /// of [`FORM_VERSION`].
    #[error("the credentials do not open with the credential key")]
    Unopened,
}

/// The additional data credentials are sealed with: the tenant, the
/// delivery, and the engine reference they were given for.
fn context(tenant: TenantId, delivery: DeliveryId, engine: &str) -> Vec<u8> {
    [
        tenant.uuid().as_bytes().as_slice(),
        delivery.uuid().as_bytes(),
        engine.as_bytes(),
    ]
    .concat()
}

/// The form in which credentials are sealed, of [`FORM_VERSION`].
#[derive(Serialize, Deserialize)]
struct StoredCredentials<'a> {
    version: u32,
    client_id: Cow<'a, str>,
    client_secret: Cow<'a, str>,
    token_endpoint: Cow<'a, str>,
}

impl<'a> StoredCredentials<'a> {
    /// The stored form of `credentials`.
    fn of(credentials: &'a Credentials) -> Self {
        Self {
            version: FORM_VERSION,
            client_id: Cow::Borrowed(&credentials.client_id),
            client_secret: Cow::Borrowed(&credentials.client_secret),
            token_endpoint: Cow::Borrowed(credentials.token_endpoint.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service::sealing::KEY_BYTES;
    use uuid::Uuid;

    /// The key whose every byte is `byte`, alone.
    fn key_of(byte: u8) -> CredentialKeys {
        CredentialKeys::new(SealingKey::new([byte; KEY_BYTES]).into())
    }

    /// The credentials of a client of `cat.example`.
    fn credentials() -> Credentials {
        Credentials {
            client_id: "provatia".to_owned(),
            client_secret: "s3cr3t".to_owned(),
            token_endpoint: Url::parse("https://cat.example/token").expect("a URL"),
        }
    }

    #[test]
    fn a_secret_is_sealed_under_a_new_nonce_and_never_stored_in_the_clear() {
        let key = key_of(0x0f);
        let context = (
            TenantId::from(Uuid::now_v7()),
            DeliveryId::from(Uuid::now_v7()),
            "https://cat.example/engine",
        );
        let sealed = key.seal(&credentials(), context);
        assert!(
            !sealed.windows(6).any(|window| window == b"s3cr3t"),
            "the secret is not stored in the clear"
        );
        assert_ne!(sealed, key.seal(&credentials(), context));
    }

    #[test]
    fn credentials_open_only_with_their_key_for_their_tenant_delivery_and_engine() {
        let key = key_of(0x0f);
        let tenant = TenantId::from(Uuid::now_v7());
        let delivery = DeliveryId::from(Uuid::now_v7());
        let engine = "https://cat.example/engine";
        let sealed = key.seal(&credentials(), (tenant, delivery, engine));
        assert_eq!(
            key.open(&sealed, (tenant, delivery, engine)),
            Ok(credentials())
        );
        let other_tenant = TenantId::from(Uuid::now_v7());
        let other_delivery = DeliveryId::from(Uuid::now_v7());
        for other in [
            (other_tenant, delivery, engine),
            (tenant, other_delivery, engine),
            (tenant, delivery, "https://cat.example/other"),
        ] {
            assert_eq!(
                key.open(&sealed, other),
                Err(CredentialsOpenError::Unopened)
            );
        }
        let other_key = key_of(0xa0);
        assert_eq!(
            other_key.open(&sealed, (tenant, delivery, engine)),
            Err(CredentialsOpenError::OtherKey)
        );
    }

    #[test]
    fn credentials_stored_in_another_version_of_their_form_do_not_open() {
        let key = key_of(0x0f);
        let context = (
            TenantId::from(Uuid::now_v7()),
            DeliveryId::from(Uuid::now_v7()),
            "https://cat.example/engine",
        );
        let credentials = credentials();
        let mut stored = StoredCredentials::of(&credentials);
        stored.version = FORM_VERSION + 1;
        let plaintext = serde_json::to_vec(&stored).expect("the stored form is written");
        let sealed = key
            .0
            .seal(&plaintext, &super::context(context.0, context.1, context.2));
        assert_eq!(
            key.open(&sealed, context),
            Err(CredentialsOpenError::Unopened)
        );
    }

    #[test]
    fn the_stored_form_of_credentials_is_pinned() {
        let stored = serde_json::to_value(StoredCredentials::of(&credentials()))
            .expect("the stored form is written");
        assert_eq!(
            stored,
            serde_json::json!({
                "version": 1,
                "client_id": "provatia",
                "client_secret": "s3cr3t",
                "token_endpoint": "https://cat.example/token",
            })
        );
    }
}
