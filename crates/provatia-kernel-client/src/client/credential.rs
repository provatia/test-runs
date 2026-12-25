//! The client's own API credential.

use serde::{Deserialize, Deserializer};
use time::OffsetDateTime;

use super::Client;
use crate::error::RequestError;
use crate::identifiers::{CredentialId, TenantId};

/// The API credential of a request, as the kernel reads it to the client
/// that holds it, without its secret.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RequestCredential {
    /// The credential's identifier.
    pub id: CredentialId,
    /// The tenant the credential belongs to.
    pub tenant: TenantId,
    /// What the credential allows.
    pub scopes: Vec<Scope>,
    /// When it stops authenticating, if it was issued with an expiry time.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub expires_at: Option<OffsetDateTime>,
}

impl RequestCredential {
    /// The names of the scopes of `required` the credential lacks, in their
    /// order.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{RequestCredential, Scope};
    ///
    /// let credential: RequestCredential = serde_json::from_str(
    ///     r#"{"id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw", "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4",
    ///         "scopes": ["content:read", "events:read"], "expires_at": null}"#,
    /// )?;
    /// let required = [Scope::ContentRead, Scope::ResultsRead, Scope::EventsRead];
    /// assert_eq!(credential.lacking(&required), ["results:read"]);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn lacking(&self, required: &[Scope]) -> Vec<&'static str> {
        required
            .iter()
            .filter(|scope| !self.scopes.contains(scope))
            .filter_map(|scope| scope.name())
            .collect()
    }

    /// The names of the credential's scopes that `used` lacks, in their
    /// order; one that this client does not know is said to be so.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{RequestCredential, Scope};
    ///
    /// let credential: RequestCredential = serde_json::from_str(
    ///     r#"{"id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw", "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4",
    ///         "scopes": ["content:read", "content:write", "rooms:read"], "expires_at": null}"#,
    /// )?;
    /// assert_eq!(
    ///     credential.beyond(&[Scope::ContentRead, Scope::EventsRead]),
    ///     ["content:write", "one this release does not know"]
    /// );
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn beyond(&self, used: &[Scope]) -> Vec<&'static str> {
        self.scopes
            .iter()
            .filter(|scope| !used.contains(scope))
            .map(|scope| scope.name().unwrap_or("one this release does not know"))
            .collect()
    }
}

/// One permission an API credential carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Scope {
    /// `content:read`.
    ContentRead,
    /// `content:write`.
    ContentWrite,
    /// `deliveries:read`.
    DeliveriesRead,
    /// `deliveries:write`.
    DeliveriesWrite,
    /// `attempts:read`.
    AttemptsRead,
    /// `attempts:write`.
    AttemptsWrite,
    /// `results:read`.
    ResultsRead,
    /// `results:score`.
    ResultsScore,
    /// `events:read`.
    EventsRead,
    /// A scope a later kernel added, which this client does not know.
    Other,
}

impl Scope {
    /// The scopes this client knows.
    const KNOWN: [Self; 9] = [
        Self::ContentRead,
        Self::ContentWrite,
        Self::DeliveriesRead,
        Self::DeliveriesWrite,
        Self::AttemptsRead,
        Self::AttemptsWrite,
        Self::ResultsRead,
        Self::ResultsScore,
        Self::EventsRead,
    ];

    /// The scope's name in the API, such as `content:read`, or `None` for
    /// [`Scope::Other`], whose name this client does not keep.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::Scope;
    ///
    /// assert_eq!(Scope::ResultsScore.name(), Some("results:score"));
    /// assert_eq!(Scope::Other.name(), None);
    /// ```
    #[must_use]
    pub const fn name(self) -> Option<&'static str> {
        Some(match self {
            Self::ContentRead => "content:read",
            Self::ContentWrite => "content:write",
            Self::DeliveriesRead => "deliveries:read",
            Self::DeliveriesWrite => "deliveries:write",
            Self::AttemptsRead => "attempts:read",
            Self::AttemptsWrite => "attempts:write",
            Self::ResultsRead => "results:read",
            Self::ResultsScore => "results:score",
            Self::EventsRead => "events:read",
            Self::Other => return None,
        })
    }
}

impl<'de> Deserialize<'de> for Scope {
    /// Reads a scope by its [name](Scope::name), and a name this client
    /// does not know as [`Scope::Other`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(Self::KNOWN
            .into_iter()
            .find(|scope| scope.name() == Some(name.as_str()))
            .unwrap_or(Self::Other))
    }
}

impl Client {
    /// The client's own API credential, with its tenant and scopes, which
    /// any credential may read.
    pub async fn get_credential(&self) -> Result<RequestCredential, RequestError> {
        self.send(self.get(&["credential"])).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_is_read_by_its_name_and_an_unknown_one_as_other() {
        let scopes: Vec<Scope> =
            serde_json::from_str(r#"["content:read", "results:score", "reports:read"]"#)
                .expect("scopes");
        assert_eq!(
            scopes,
            [Scope::ContentRead, Scope::ResultsScore, Scope::Other]
        );
        for scope in Scope::KNOWN {
            let name = scope.name().expect("a known scope's name");
            assert_eq!(
                serde_json::from_value::<Scope>(name.into()).expect("a scope"),
                scope
            );
        }
    }
}
