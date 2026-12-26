//! The client's own API credential.

use super::Client;
use crate::error::RequestError;
use crate::messages::{RequestCredential, Scope};

impl RequestCredential {
    /// The names of the scopes of `required` the credential lacks, in their
    /// order.
    #[must_use]
    pub fn lacking<'a>(&self, required: &'a [Scope]) -> Vec<&'a str> {
        names_beyond(required, &self.scopes)
    }

    /// The names of the credential's scopes that `used` lacks, in their
    /// order.
    #[must_use]
    pub fn beyond(&self, used: &[Scope]) -> Vec<&str> {
        names_beyond(&self.scopes, used)
    }
}

/// The names of those of `scopes` that are not among `others`.
fn names_beyond<'a>(scopes: &'a [Scope], others: &[Scope]) -> Vec<&'a str> {
    let beyond = scopes.iter().filter(|scope| !others.contains(scope));
    beyond.map(Scope::as_str).collect()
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
    fn a_credential_tells_the_scopes_it_lacks_and_those_beyond_the_ones_used() {
        let credential: RequestCredential = serde_json::from_str(
            r#"{ "id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw", "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4",
                 "scopes": ["content:read", "content:write", "rooms:read"], "expires_at": null }"#,
        )
        .expect("a credential");
        let used = [Scope::ContentRead, Scope::EventsRead];
        assert_eq!(credential.lacking(&used), ["events:read"]);
        assert_eq!(credential.beyond(&used), ["content:write", "rooms:read"]);
    }
}
