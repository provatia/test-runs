//! Grants: the signed values that give a candidate's browser access to the
//! assets of a delivery for a validity window.
//!
//! A grant is written `<tenant>.<delivery>.<window>.<signature>`. The window
//! is the number of whole window lengths since the Unix epoch, and the
//! signature is the HMAC-SHA256, in hexadecimal, of the rest under the
//! tenant's asset key. Every candidate of a delivery receives the same grant
//! within a window, so a content delivery network serves their repeated
//! requests.

use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use time::{OffsetDateTime, PrimitiveDateTime};

use crate::id::{DeliveryId, TenantId};

/// A grant of access to a delivery's assets during one window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// The tenant the delivery belongs to.
    pub(crate) tenant: TenantId,
    /// The delivery whose assets it grants.
    pub(crate) delivery: DeliveryId,
    window: u64,
}

impl Grant {
    /// The grant of `delivery`'s assets for the window that holds `now`.
    #[must_use]
    pub fn current(
        tenant: TenantId,
        delivery: DeliveryId,
        length: Duration,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            tenant,
            delivery,
            window: window_at(length, now),
        }
    }

    /// The grant written with its signature under `key`.
    #[must_use]
    pub fn sign(&self, key: &[u8]) -> String {
        let unsigned = self.unsigned();
        format!(
            "{unsigned}.{}",
            base16ct::lower::encode_string(&mac(key, &unsigned).finalize().into_bytes())
        )
    }

    /// Parses `text` as a grant whose signature is still to be verified;
    /// `None` when it is not of the written form.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Unverified> {
        let mut parts = text.split('.');
        let (Some(tenant), Some(delivery), Some(window), Some(signature), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return None;
        };
        Some(Unverified {
            grant: Self {
                tenant: tenant.parse().ok()?,
                delivery: delivery.parse().ok()?,
                window: window.parse().ok()?,
            },
            signature: base16ct::lower::decode_vec(signature).ok()?,
        })
    }

    /// Whether the grant is valid at `now`: during its own window and the
    /// next, so that a URL handed out late in a window keeps working, and
    /// during the window before its own, so that instances whose clocks
    /// straddle a window boundary accept each other's grants.
    #[must_use]
    pub(crate) fn is_valid_at(&self, length: Duration, now: OffsetDateTime) -> bool {
        let current = window_at(length, now);
        current.saturating_add(1) >= self.window && current <= self.window.saturating_add(1)
    }

    /// How many whole seconds after `now` the grant stays valid: until the
    /// end of the window after its own, and none once that has passed.
    #[must_use]
    pub(crate) fn seconds_valid_at(&self, length: Duration, now: OffsetDateTime) -> u64 {
        // A negative count, after the grant expired, is no time at all.
        u64::try_from((self.expires_at(length) - now).whole_seconds()).unwrap_or(0)
    }

    /// When the grant stops being valid: the end of the window after its
    /// own.
    fn expires_at(&self, length: Duration) -> OffsetDateTime {
        let seconds = self
            .window
            .saturating_add(2)
            .saturating_mul(length.as_secs());
        // A grant beyond the latest representable time, which only a forged
        // window reaches, saturates to that time.
        i64::try_from(seconds)
            .ok()
            .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
            .unwrap_or_else(|| PrimitiveDateTime::MAX.assume_utc())
    }

    fn unsigned(&self) -> String {
        format!("{}.{}.{}", self.tenant, self.delivery, self.window)
    }
}

/// A grant as written, whose signature has not been verified.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Unverified {
    /// The grant, which only the signature attests.
    pub(crate) grant: Grant,
    signature: Vec<u8>,
}

impl Unverified {
    /// The grant, if its signature verifies under `key`.
    #[must_use]
    pub(crate) fn verify(self, key: &[u8]) -> Option<Grant> {
        mac(key, &self.grant.unsigned())
            .verify_slice(&self.signature)
            .ok()
            .map(|()| self.grant)
    }
}

fn mac(key: &[u8], unsigned: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(unsigned.as_bytes());
    mac
}

/// The window that holds `now`.
fn window_at(length: Duration, now: OffsetDateTime) -> u64 {
    u64::try_from(now.unix_timestamp()).unwrap_or(0) / length.as_secs().max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);
    const KEY: [u8; 32] = [7; 32];

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(seconds).expect("a representable time")
    }

    #[test]
    fn a_signed_grant_verifies_under_its_key_only() {
        let grant = Grant::current(
            TenantId::generate(),
            DeliveryId::generate(),
            HOUR,
            at(10 * 3600 + 5),
        );
        let written = grant.sign(&KEY);
        let signed = Grant::parse(&written).expect("a signed grant parses");
        assert_eq!(signed.clone().verify(&KEY), Some(grant));
        assert_eq!(signed.verify(&[8; 32]), None);
        let tampered =
            Grant::parse(&written.replace(".10.", ".11.")).expect("a tampered grant still parses");
        assert_eq!(tampered.verify(&KEY), None);
        let unsigned = written.rsplit_once('.').expect("a signature part").0;
        assert_eq!(
            Grant::parse(unsigned),
            None,
            "a grant without its signature"
        );
        assert_eq!(
            Grant::parse(&format!("{written}.00")),
            None,
            "a grant with a part after its signature"
        );
    }

    #[test]
    fn a_window_beyond_representable_times_expires_at_the_latest_time() {
        let grant = Grant {
            tenant: TenantId::generate(),
            delivery: DeliveryId::generate(),
            window: u64::MAX,
        };
        assert_eq!(grant.expires_at(HOUR), PrimitiveDateTime::MAX.assume_utc());
    }

    #[test]
    fn a_grant_is_valid_from_the_window_before_its_own_to_the_end_of_the_next() {
        let grant = Grant::current(
            TenantId::generate(),
            DeliveryId::generate(),
            HOUR,
            at(10 * 3600),
        );
        assert!(
            grant.is_valid_at(HOUR, at(9 * 3600)),
            "the window before, for clocks that differ"
        );
        assert!(grant.is_valid_at(HOUR, at(10 * 3600 + 1)));
        assert!(grant.is_valid_at(HOUR, at(12 * 3600 - 1)));
        assert!(!grant.is_valid_at(HOUR, at(12 * 3600)));
        assert!(!grant.is_valid_at(HOUR, at(8 * 3600)));
        assert_eq!(grant.expires_at(HOUR), at(12 * 3600));
        assert_eq!(grant.seconds_valid_at(HOUR, at(10 * 3600)), 7200);
        assert_eq!(grant.seconds_valid_at(HOUR, at(12 * 3600 - 1)), 1);
        assert_eq!(grant.seconds_valid_at(HOUR, at(12 * 3600 + 5)), 0);
    }

    /// kernel/candidate-session#URL used in the next window
    #[test]
    fn a_url_issued_late_in_its_window_is_valid_late_in_the_next() {
        let issued = at(11 * 3600 - 10 * 60);
        let grant = Grant::current(TenantId::generate(), DeliveryId::generate(), HOUR, issued);
        assert!(grant.is_valid_at(HOUR, at(11 * 3600 + 50 * 60)));
    }

    #[test]
    fn every_candidate_of_a_delivery_receives_the_same_grant_within_a_window() {
        let (tenant, delivery) = (TenantId::generate(), DeliveryId::generate());
        let early = Grant::current(tenant, delivery, HOUR, at(10 * 3600 + 1)).sign(&KEY);
        let late = Grant::current(tenant, delivery, HOUR, at(11 * 3600 - 1)).sign(&KEY);
        assert_eq!(early, late);
    }
}
