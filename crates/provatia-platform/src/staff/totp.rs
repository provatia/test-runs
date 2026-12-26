//! Time-based one-time passwords of RFC 6238: HMAC-SHA-1, 6 digits, a time
//! step of 30 seconds counted from the Unix epoch, and a secret of 160 bits.
//! A code is accepted for the current time step and the one before it, and
//! never for a time step at or before the last one accepted.

use std::fmt;

use aws_lc_rs::hmac::{HMAC_SHA1_FOR_LEGACY_USE_ONLY, Key, sign};
use data_encoding::BASE32_NOPAD;
use reqwest::Url;
use sqlx::PgExecutor;

use crate::database::read_time;
use crate::id::{OrganizationId, StaffMemberId};

/// The digits of a code.
pub const DIGITS: u32 = 6;
/// The length of a time step, in seconds.
pub const STEP_SECONDS: u64 = 30;
/// The bytes of a secret: 160 bits, the length RFC 4226, section 4, R6,
/// recommends.
const SECRET_BYTES: usize = 20;
/// The issuer an authenticator shows beside the account.
const ISSUER: &str = "Provatia";

/// A two-step verification secret. Its `Debug` form omits it.
pub struct TotpSecret([u8; SECRET_BYTES]);

impl TotpSecret {
    /// A new random secret.
    ///
    /// # Panics
    ///
    /// Panics if the operating system cannot supply random bytes.
    pub(crate) fn generate() -> Self {
        let mut secret = [0; SECRET_BYTES];
        getrandom::fill(&mut secret).expect("the operating system supplies random bytes");
        Self(secret)
    }

    /// The secret of `bytes`, or `None` unless they are 20.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    /// The secret's bytes, which are sealed before they are stored.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The secret in Base32 (RFC 4648, section 6) without padding, as an
    /// authenticator takes it.
    #[must_use]
    pub fn base32(&self) -> String {
        BASE32_NOPAD.encode(&self.0)
    }

    /// The key URI of the secret for the account `account`, which an
    /// authenticator reads from a QR code: `otpauth://totp/`, the issuer
    /// and the account as the label, and the secret, issuer, algorithm,
    /// digits, and period as parameters (Google Authenticator, "Key Uri
    /// Format").
    ///
    /// # Panics
    ///
    /// Panics if the URI's fixed form is not a URL, which it is.
    pub(crate) fn key_uri(&self, account: &str) -> Url {
        let mut uri = Url::parse("otpauth://totp/").expect("the key URI's scheme and type");
        uri.path_segments_mut()
            .expect("an otpauth URI has a path")
            .pop_if_empty()
            .push(&format!("{ISSUER}:{account}"));
        uri.query_pairs_mut()
            .append_pair("secret", &self.base32())
            .append_pair("issuer", ISSUER)
            .append_pair("algorithm", "SHA1")
            .append_pair("digits", &DIGITS.to_string())
            .append_pair("period", &STEP_SECONDS.to_string());
        uri
    }

    /// The code of the time step `step`, of `digits` digits: the HOTP value
    /// of RFC 4226, section 5.3, of the step as the counter.
    #[must_use]
    pub fn code(&self, step: u64, digits: u32) -> u32 {
        let tag = sign(
            &Key::new(HMAC_SHA1_FOR_LEGACY_USE_ONLY, &self.0),
            &step.to_be_bytes(),
        );
        let hash = tag.as_ref();
        let offset = usize::from(hash[hash.len() - 1] & 0x0f);
        let truncated = u32::from_be_bytes([
            hash[offset] & 0x7f,
            hash[offset + 1],
            hash[offset + 2],
            hash[offset + 3],
        ]);
        truncated % 10u32.pow(digits)
    }

    /// The time step a code `entered` gives at `step`: the current step or
    /// the one before it, later than `last_accepted`, whose code of 6
    /// digits it is; `None` when it is neither.
    pub(crate) fn accepted_step(
        &self,
        entered: &str,
        step: u64,
        last_accepted: Option<u64>,
    ) -> Option<u64> {
        let entered: u32 = (entered.len() == DIGITS as usize
            && entered.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| entered.parse().ok())
        .flatten()?;
        [step, step.saturating_sub(1)]
            .into_iter()
            .filter(|candidate| last_accepted.is_none_or(|last| *candidate > last))
            .find(|candidate| self.code(*candidate, DIGITS) == entered)
    }
}

impl fmt::Debug for TotpSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TotpSecret(..)")
    }
}

/// The context a staff member's secret is sealed for, so that it opens for
/// that staff member alone, whether it waits on their sign-in link or is
/// enrolled.
#[must_use]
pub fn sealing_context(organization: OrganizationId, staff_member: StaffMemberId) -> Vec<u8> {
    [
        b"totp_secret".as_slice(),
        organization.uuid().as_bytes(),
        staff_member.uuid().as_bytes(),
    ]
    .concat()
}

/// The time step of now.
///
/// # Panics
///
/// Panics if the database's clock reads a time before 1970.
pub(crate) async fn current_step(executor: impl PgExecutor<'_>) -> Result<u64, sqlx::Error> {
    let now = read_time(executor).await?.unix_timestamp();
    Ok(step_at(now.try_into().expect("a time after 1970")))
}

/// The time step of `unix_seconds`, counted from the Unix epoch.
#[must_use]
pub const fn step_at(unix_seconds: u64) -> u64 {
    unix_seconds / STEP_SECONDS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The secret of RFC 6238, Appendix B, for HMAC-SHA-1: the ASCII
    /// string "12345678901234567890".
    fn appendix_b() -> TotpSecret {
        TotpSecret::from_bytes(b"12345678901234567890").expect("20 bytes")
    }

    #[test]
    fn the_hmac_sha1_test_vectors_of_rfc_6238_appendix_b_are_computed() {
        for (seconds, code) in [
            (59, 94_287_082),
            (1_111_111_109, 7_081_804),
            (1_111_111_111, 14_050_471),
            (1_234_567_890, 89_005_924),
            (2_000_000_000, 69_279_037),
            (20_000_000_000, 65_353_130),
        ] {
            assert_eq!(appendix_b().code(step_at(seconds), 8), code, "{seconds}");
        }
    }

    #[test]
    fn a_code_is_accepted_for_the_current_step_and_the_one_before_once() {
        let secret = appendix_b();
        let step = step_at(1_234_567_890);
        let code = |step| format!("{:06}", secret.code(step, DIGITS));
        assert_eq!(secret.accepted_step(&code(step), step, None), Some(step));
        assert_eq!(
            secret.accepted_step(&code(step - 1), step, None),
            Some(step - 1)
        );
        assert_eq!(secret.accepted_step(&code(step - 2), step, None), None);
        assert_eq!(secret.accepted_step(&code(step + 1), step, None), None);
        assert_eq!(secret.accepted_step(&code(step), step, Some(step)), None);
        assert_eq!(
            secret.accepted_step(&code(step - 1), step, Some(step - 1)),
            None
        );
        for entered in ["", "12345", "1234567", "12345a", " 12345"] {
            assert_eq!(secret.accepted_step(entered, step, None), None, "{entered}");
        }
    }

    #[test]
    fn a_secret_is_written_in_base32_and_in_a_key_uri() {
        let secret = appendix_b();
        assert_eq!(secret.base32(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            secret.key_uri("rina@example.org").as_str(),
            "otpauth://totp/Provatia:rina@example.org?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\
             &issuer=Provatia&algorithm=SHA1&digits=6&period=30"
        );
        assert_eq!(format!("{secret:?}"), "TotpSecret(..)");
        assert_ne!(
            TotpSecret::generate().as_bytes(),
            TotpSecret::generate().as_bytes()
        );
    }
}
