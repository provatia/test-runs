//! Secrets the kernel issues: API credentials and candidate session tokens,
//! each a secret of its tenant as `provatia_api` writes and stores one, so
//! that a request is routed to the tenant's database before any tenant
//! data is read.

use crate::id::{TenantId, resource};

/// The prefix of an API credential's secret.
const CREDENTIAL_PREFIX: &str = "pvk_";

/// `N` random bytes from the operating system.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
#[must_use]
pub(crate) fn random_bytes<const N: usize>() -> [u8; N] {
    let mut random = [0u8; N];
    getrandom::fill(&mut random).expect("the operating system supplies random bytes");
    random
}

/// A new API credential secret for `tenant`: `pvk_<tenant>_<random>`.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
#[must_use]
pub(crate) fn new_credential(tenant: TenantId) -> String {
    format!("{CREDENTIAL_PREFIX}{}", provatia_api::new_secret(tenant))
}

/// The tenant an API credential's secret belongs to, or `None` if the text
/// is not a credential.
#[must_use]
pub(crate) fn credential_tenant(secret: &str) -> Option<TenantId> {
    provatia_api::secret_owner::<resource::Tenant>(secret.strip_prefix(CREDENTIAL_PREFIX)?)
}

/// A new candidate session token for an attempt of `tenant`:
/// `<tenant>_<random>`.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
#[must_use]
pub(crate) fn new_candidate_session_token(tenant: TenantId) -> String {
    provatia_api::new_secret(tenant)
}

/// The tenant a candidate session token belongs to, or `None` if the text
/// is not a candidate session token.
#[must_use]
pub(crate) fn candidate_session_token_tenant(token: &str) -> Option<TenantId> {
    provatia_api::secret_owner(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_names_its_tenant() {
        let tenant = TenantId::generate();
        let secret = new_credential(tenant);
        assert!(secret.starts_with(&format!("pvk_{tenant}_")));
        assert_eq!(credential_tenant(&secret), Some(tenant));
        assert_ne!(new_credential(tenant), secret);
        assert_eq!(provatia_api::secret_digest(&secret).len(), 32);
    }

    #[test]
    fn a_candidate_session_token_names_its_tenant_and_is_not_a_credential() {
        let tenant = TenantId::generate();
        let token = new_candidate_session_token(tenant);
        assert!(token.starts_with(&format!("{tenant}_")));
        assert_eq!(candidate_session_token_tenant(&token), Some(tenant));
        assert_eq!(credential_tenant(&token), None);
        assert_eq!(
            candidate_session_token_tenant(&new_credential(tenant)),
            None
        );
    }

    #[test]
    fn other_text_is_not_a_credential() {
        let tenant = TenantId::generate();
        assert_eq!(credential_tenant("pvk_nothing"), None);
        assert_eq!(credential_tenant(&format!("pvk_{tenant}_short")), None);
        assert_eq!(
            credential_tenant(&format!("abc_{tenant}_{}", "0".repeat(64))),
            None
        );
        assert_eq!(
            credential_tenant(&format!("pvk_{tenant}_{}", "0F".repeat(32))),
            None
        );
    }
}
