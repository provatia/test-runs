//! Secrets a service issues and stores only as their SHA-256 digest, each
//! written `<owner>_<random>`: the identifier of the resource it belongs
//! to, such as the kernel's tenant or the assessment platform's
//! organisation, so that a request is routed to its owner before any of
//! the owner's data is read, and 32 random bytes in lower-case hexadecimal.

use sha2::{Digest, Sha256};

use crate::identifier::{Id, Resource};

/// The bytes of randomness in a secret.
const RANDOM_BYTES: usize = 32;

/// A new secret of `owner`: `<owner>_<random>`.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
///
/// # Examples
///
/// ```
/// use provatia_api::{Id, secret_digest, secret_owner, new_secret};
///
/// provatia_api::resource!(Tenant, "ten", "a tenant", "TenantId");
///
/// let tenant = Id::<Tenant>::generate();
/// let secret = new_secret(tenant);
/// assert!(secret.starts_with(&format!("{tenant}_")));
/// assert_eq!(secret_owner::<Tenant>(&secret), Some(tenant));
/// assert_eq!(secret_digest(&secret).len(), 32);
/// ```
#[must_use]
pub fn new_secret<R: Resource>(owner: Id<R>) -> String {
    let mut random = [0u8; RANDOM_BYTES];
    getrandom::fill(&mut random).expect("the operating system supplies random bytes");
    format!("{owner}_{}", base16ct::lower::encode_string(&random))
}

/// The owner of the secret `secret`, or `None` if the text is not a secret
/// of a resource of `R`, its random part in lower-case hexadecimal digits
/// as issued.
#[must_use]
pub fn secret_owner<R: Resource>(secret: &str) -> Option<Id<R>> {
    let (owner, random) = secret.rsplit_once('_')?;
    let issued = random.len() == RANDOM_BYTES * 2
        && random
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    issued.then(|| owner.parse().ok()).flatten()
}

/// The SHA-256 digest a secret is stored as.
#[must_use]
pub fn secret_digest(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::resource!(Owner, "own", "an owner", "OwnerId");
    crate::resource!(Other, "oth", "another owner", "OtherId");

    #[test]
    fn a_secret_names_its_owner_and_no_other_resource() {
        let owner = Id::<Owner>::generate();
        let secret = new_secret(owner);
        assert_eq!(secret_owner::<Owner>(&secret), Some(owner));
        assert_eq!(secret_owner::<Other>(&secret), None);
        assert_ne!(new_secret(owner), secret);
    }

    #[test]
    fn text_with_another_random_part_names_no_owner() {
        let owner = Id::<Owner>::generate();
        for text in [
            format!("{owner}_short"),
            format!("{owner}_{}", "A".repeat(64)),
            format!("{owner}{}", "0".repeat(64)),
            "own".to_owned(),
        ] {
            assert_eq!(secret_owner::<Owner>(&text), None, "{text}");
        }
    }
}
