//! What a client connects with: a kernel's base URL and an API credential,
//! each checked when made.

use std::fmt;

use reqwest::Url;
use thiserror::Error;

/// The prefix of an API credential: `pvk_`, then the `ten_` of its tenant's
/// identifier.
const CREDENTIAL_PREFIX: &str = "pvk_ten_";

/// The length of a tenant's identifier after its `ten_`.
const TENANT_SUFFIX_LENGTH: usize = 26;

/// The base URL of a kernel: an `http://` or `https://` URL without a user
/// name or password, which a log of the URL would show, and with neither
/// query nor fragment. The client appends `/v1/...` to its path.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::{KernelUrl, KernelUrlError};
/// use reqwest::Url;
///
/// let kernel = KernelUrl::new(Url::parse("https://kernel.example/provatia/")?)?;
/// assert_eq!(kernel.as_url().as_str(), "https://kernel.example/provatia/");
/// for refused in [
///     "mailto:kernel@example.org",
///     "https://kernel.example/?tenant=7",
///     "https://operator:secret@kernel.example/",
/// ] {
///     assert_eq!(KernelUrl::new(Url::parse(refused)?), Err(KernelUrlError));
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelUrl(Url);

impl KernelUrl {
    /// `url` as a kernel's base URL.
    ///
    /// # Errors
    ///
    /// Rejects a URL whose scheme is neither `http` nor `https`, or that has
    /// a user name, a password, a query, or a fragment.
    pub fn new(url: Url) -> Result<Self, KernelUrlError> {
        if matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
        {
            Ok(Self(url))
        } else {
            Err(KernelUrlError)
        }
    }

    /// The URL, as given to [`KernelUrl::new`].
    #[must_use]
    pub fn as_url(&self) -> &Url {
        &self.0
    }
}

/// An API credential: `pvk_`, the tenant's identifier, `_`, and 64
/// hexadecimal digits, as `docs/kernel-api/conventions.md` describes it. Its
/// `Debug` form omits the secret.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::ApiCredential;
///
/// let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
/// let credential = ApiCredential::new(secret)?;
/// assert_eq!(format!("{credential:?}"), "ApiCredential(..)");
/// assert_eq!(credential.tenant(), "ten_01m92pkxq2ebc9va3d6mefk9v4");
/// assert!(ApiCredential::new("pvk_ten_short".to_owned()).is_err());
/// # Ok::<(), provatia_kernel_client::ApiCredentialError>(())
/// ```
#[derive(Clone)]
pub struct ApiCredential(String);

impl ApiCredential {
    /// `secret` as an API credential.
    ///
    /// # Errors
    ///
    /// Rejects text that is not of the credential's form: its shape and
    /// lengths, lower-case letters and digits in the tenant's identifier,
    /// whose further rules the kernel checks, and lower-case hexadecimal
    /// digits in its random part, as the kernel issues them.
    pub fn new(secret: String) -> Result<Self, ApiCredentialError> {
        let parts = secret
            .strip_prefix(CREDENTIAL_PREFIX)
            .and_then(|rest| rest.split_once('_'));
        let Some((tenant, random)) = parts else {
            return Err(ApiCredentialError);
        };
        let is_tenant = tenant.len() == TENANT_SUFFIX_LENGTH
            && tenant
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
        let is_random = random.len() == 64
            && random
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if is_tenant && is_random {
            Ok(Self(secret))
        } else {
            Err(ApiCredentialError)
        }
    }

    /// The credential as text, including its secret part.
    #[must_use]
    pub fn secret(&self) -> &str {
        &self.0
    }

    /// The identifier of the credential's tenant, `ten_` and 26 characters.
    #[must_use]
    pub fn tenant(&self) -> &str {
        &self.0["pvk_".len()..CREDENTIAL_PREFIX.len() + TENANT_SUFFIX_LENGTH]
    }
}

impl fmt::Debug for ApiCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiCredential(..)")
    }
}

/// A URL that [`KernelUrl::new`] rejects as a kernel's base URL, which it
/// does not hold, since the URL may hold a password.
#[derive(Debug, PartialEq, Error)]
#[error(
    "a kernel's base URL is an http:// or https:// URL without a user name, a password, a query, or a fragment"
)]
pub struct KernelUrlError;

/// Text that [`ApiCredential::new`] rejects as an API credential. It
/// holds none of the text, which may be a secret.
#[derive(Debug, PartialEq, Error)]
#[error("an API credential is pvk_, a tenant's identifier, _, and 64 hexadecimal digits")]
pub struct ApiCredentialError;

#[cfg(test)]
mod tests {
    use super::*;

    const TENANT: &str = "ten_01m92pkxq2ebc9va3d6mefk9v4";

    fn credential(tenant: &str, random: &str) -> Result<ApiCredential, ApiCredentialError> {
        ApiCredential::new(format!("pvk_{tenant}_{random}"))
    }

    #[test]
    fn a_credential_names_a_tenant_and_64_hexadecimal_digits() {
        let random = "0f".repeat(32);
        assert!(credential(TENANT, &random).is_ok());
        for (tenant, random) in [
            ("key_01m92pkxq2ebc9va3d6mefk9v4", random.clone()),
            ("ten_01m92pkxq2ebc9va3d6mefk9v", random.clone()),
            ("ten_01M92PKXQ2EBC9VA3D6MEFK9V4", random.clone()),
            (TENANT, "0f".repeat(31)),
            (TENANT, format!("{}0g", "0f".repeat(31))),
            (TENANT, "0F".repeat(32)),
        ] {
            assert_eq!(
                credential(tenant, &random).err(),
                Some(ApiCredentialError),
                "{tenant} {random}"
            );
        }
        assert_eq!(
            ApiCredential::new(format!("{TENANT}_{random}")).err(),
            Some(ApiCredentialError)
        );
    }
}
