//! Grants: the signed values that give a candidate's browser access to an
//! asset of a delivery for the hour they are issued in and the next.
//!
//! A grant is written `<tenant>.<delivery>.<hour>.<signature>`. The hour is
//! the number of whole hours since the Unix epoch, and the signature is the
//! HMAC-SHA256, in hexadecimal, of the rest, a `/`, and what the grant opens
//! under the tenant's asset key. Every candidate of a delivery receives the
//! same grant of an asset within an hour, so a content delivery network
//! serves their repeated requests.

use aws_lc_rs::hmac;
use time::{Duration, OffsetDateTime};

use crate::id::{DeliveryId, TenantId};

/// A grant of access to assets of a delivery, issued in one hour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Grant {
    /// The tenant the delivery belongs to.
    pub(crate) tenant: TenantId,
    /// The delivery an asset is granted for.
    pub(crate) delivery: DeliveryId,
    hour: i64,
}

impl Grant {
    /// The grant for `delivery` issued at `now`.
    #[must_use]
    pub(crate) fn current(tenant: TenantId, delivery: DeliveryId, now: OffsetDateTime) -> Self {
        Self {
            tenant,
            delivery,
            hour: hour_at(now),
        }
    }

    /// The grant of `opened`, what follows it in an asset's URL, written with
    /// its signature under `key`.
    #[must_use]
    pub(crate) fn sign(&self, key: &[u8], opened: &str) -> String {
        let signature = hmac::sign(&signing_key(key), self.signed(opened).as_bytes());
        format!(
            "{}.{}",
            self.unsigned(),
            base16ct::lower::encode_string(signature.as_ref())
        )
    }

    /// Parses `text` as a grant whose signature is still to be verified;
    /// `None` when it is not of the written form.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Unverified> {
        let mut parts = text.split('.');
        let (Some(tenant), Some(delivery), Some(hour), Some(signature), None) = (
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
                hour: hour.parse().ok()?,
            },
            signature: base16ct::lower::decode_vec(signature).ok()?,
        })
    }

    /// Whether the grant is valid at `now`: during its own hour and the
    /// next, so that a URL handed out late in an hour keeps working, and
    /// during the hour before its own, so that instances whose clocks
    /// straddle the end of an hour accept each other's grants.
    #[must_use]
    pub(crate) fn is_valid_at(&self, now: OffsetDateTime) -> bool {
        hour_at(now).abs_diff(self.hour) <= 1
    }

    /// How many whole seconds after `now` the grant stays valid: until the
    /// end of the hour after its own, and none once that has passed.
    #[must_use]
    pub(crate) fn seconds_valid_at(&self, now: OffsetDateTime) -> u64 {
        let end = OffsetDateTime::UNIX_EPOCH + Duration::hours(self.hour + 2);
        u64::try_from((end - now).whole_seconds()).unwrap_or(0)
    }

    fn unsigned(&self) -> String {
        format!("{}.{}.{}", self.tenant, self.delivery, self.hour)
    }

    /// What the signature of the grant of `opened` is of.
    fn signed(&self, opened: &str) -> String {
        format!("{}/{opened}", self.unsigned())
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
    /// The grant, if its signature under `key` is that of the grant of
    /// `opened`.
    #[must_use]
    pub(crate) fn verify(&self, key: &[u8], opened: &str) -> Option<&Grant> {
        let signed = self.grant.signed(opened);
        hmac::verify(&signing_key(key), signed.as_bytes(), &self.signature)
            .ok()
            .map(|()| &self.grant)
    }
}

/// The tenant's asset key `key`, as it signs and verifies.
fn signing_key(key: &[u8]) -> hmac::Key {
    hmac::Key::new(hmac::HMAC_SHA256, key)
}

/// The whole hours from the Unix epoch to `now`.
fn hour_at(now: OffsetDateTime) -> i64 {
    (now - OffsetDateTime::UNIX_EPOCH).whole_hours()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60;
    const KEY: [u8; 32] = [7; 32];
    const ASSET: &str = "ast_01m92pkxq2ebc9va3d6mefk9v6";

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(seconds).expect("a representable time")
    }

    /// A grant issued `seconds` after the Unix epoch.
    fn issued_at(seconds: i64) -> Grant {
        Grant::current(TenantId::generate(), DeliveryId::generate(), at(seconds))
    }

    #[test]
    fn a_signed_grant_verifies_under_its_key_for_what_it_opens_only() {
        let grant = issued_at(10 * HOUR + 5);
        let written = grant.sign(&KEY, ASSET);
        let signed = Grant::parse(&written).expect("a signed grant parses");
        assert_eq!(signed.verify(&KEY, ASSET), Some(&grant));
        assert_eq!(signed.verify(&[8; 32], ASSET), None);
        assert_eq!(signed.verify(&KEY, &format!("{ASSET}/")), None);
        let tampered =
            Grant::parse(&written.replace(".10.", ".11.")).expect("a tampered grant still parses");
        assert_eq!(tampered.verify(&KEY, ASSET), None);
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

    /// The signature is what `openssl dgst -sha256 -mac HMAC` gives for the
    /// rest, so that every release takes the grants of the one before.
    #[test]
    fn a_grant_signed_by_another_program_verifies_and_is_written_the_same() {
        let written = concat!(
            "ten_01m92pkxq2ebc9va3d6mefk9v4.dlv_01m92pkxq2ebc9va3d6mefk9v5.10.",
            "0551ef0e21288ad226288bafdfe587a43a4cf30f49ef1edde5e9991d1f181bc6",
        );
        let signed = Grant::parse(written).expect("a signed grant parses");
        let grant = signed.verify(&KEY, ASSET).expect("its signature verifies");
        assert_eq!(grant.sign(&KEY, ASSET), written);
    }

    /// kernel/candidate-session#URL used in the next hour
    #[test]
    fn a_grant_is_valid_from_the_hour_before_its_own_to_the_end_of_the_next() {
        let grant = issued_at(11 * HOUR - 10 * 60);
        for (now, seconds) in [
            (9 * HOUR, 3 * HOUR),
            (11 * HOUR - 10 * 60, HOUR + 10 * 60),
            (11 * HOUR + 50 * 60, 10 * 60),
            (12 * HOUR - 1, 1),
        ] {
            assert!(grant.is_valid_at(at(now)), "{now}");
            assert_eq!(
                i64::try_from(grant.seconds_valid_at(at(now))),
                Ok(seconds),
                "{now}"
            );
        }
        for now in [9 * HOUR - 1, 12 * HOUR] {
            assert!(!grant.is_valid_at(at(now)), "{now}");
        }
        assert_eq!(grant.seconds_valid_at(at(12 * HOUR + 5)), 0);
    }

    #[test]
    fn every_candidate_of_a_delivery_receives_the_same_grant_within_an_hour() {
        let (tenant, delivery) = (TenantId::generate(), DeliveryId::generate());
        let [first, last] = [10 * HOUR, 11 * HOUR - 1]
            .map(|seconds| Grant::current(tenant, delivery, at(seconds)).sign(&KEY, ASSET));
        assert_eq!(first, last);
    }
}
