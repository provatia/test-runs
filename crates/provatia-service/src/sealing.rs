//! Secrets a service stores and reads back, sealed with AES-256-GCM under a
//! key of its configuration. A sealed value is led by the key's identifier,
//! so that a value sealed under another key is told apart from one that
//! does not open, and is bound to a context, such as the row that holds
//! it, so that a sealed value copied to another place does not open.

use std::{fmt, iter};

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use aws_lc_rs::hmac;
use sha2::{Digest, Sha256};
use thiserror::Error;

/// The length of a sealing key, in bytes: AES-256's.
pub const KEY_BYTES: usize = 32;

/// The length of a key's identifier, in bytes: the first bytes of the
/// SHA-256 digest of the key, which tell keys apart without revealing them.
const KEY_ID_BYTES: usize = 8;

/// A key that seals secrets.
#[derive(Clone)]
pub struct SealingKey([u8; KEY_BYTES]);

impl SealingKey {
    /// The key of the 32 bytes `bytes`.
    #[must_use]
    pub const fn new(bytes: [u8; KEY_BYTES]) -> Self {
        Self(bytes)
    }

    /// The key's identifier, which every value it seals begins with.
    #[must_use]
    pub fn id(&self) -> [u8; KEY_ID_BYTES] {
        let mut id = [0; KEY_ID_BYTES];
        id.copy_from_slice(&Sha256::digest(self.0)[..KEY_ID_BYTES]);
        id
    }

    /// `plaintext` sealed for `context`: the key's identifier, a random
    /// nonce, and the ciphertext with its tag.
    ///
    /// # Panics
    ///
    /// Panics if the system's random source cannot be read, or `plaintext`
    /// is longer than AES-256-GCM seals, about 64 GiB.
    #[must_use]
    pub fn seal(&self, plaintext: &[u8], context: &[u8]) -> Vec<u8> {
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).expect("the system's random source is readable");
        let mut sealed = plaintext.to_vec();
        self.key()
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(context),
                &mut sealed,
            )
            .expect("AES-256-GCM seals a secret");
        [self.id().as_slice(), &nonce, &sealed].concat()
    }

    /// The plaintext `sealed` holds, sealed for `context`.
    ///
    /// # Errors
    ///
    /// Returns that `sealed` was sealed under another key, or that it does
    /// not open with this key for `context`.
    pub fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, OpenError> {
        let (id, nonce_and_ciphertext) = sealed
            .split_at_checked(KEY_ID_BYTES)
            .ok_or(OpenError::Unopened)?;
        if id != self.id() {
            return Err(OpenError::OtherKey);
        }
        let (nonce, ciphertext) = nonce_and_ciphertext
            .split_at_checked(NONCE_LEN)
            .ok_or(OpenError::Unopened)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| OpenError::Unopened)?;
        let mut opened = ciphertext.to_vec();
        let length = self
            .key()
            .open_in_place(nonce, Aad::from(context), &mut opened)
            .map_err(|_| OpenError::Unopened)?
            .len();
        opened.truncate(length);
        Ok(opened)
    }

    /// A digest of `message` keyed by this key: HMAC-SHA256 under a key
    /// derived from it, the SHA-256 digest of a label and the key, so that
    /// the key that seals serves no second algorithm as it is. Only a
    /// holder of the key can compute it, or tell from it what it was made
    /// from by computing it again.
    #[must_use]
    pub fn digest(&self, message: &[u8]) -> [u8; 32] {
        let derived = Sha256::digest([b"provatia digest key".as_slice(), &self.0].concat());
        let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &derived), message);
        let mut digest = [0; 32];
        digest.copy_from_slice(tag.as_ref());
        digest
    }

    /// The key of AES-256-GCM.
    fn key(&self) -> LessSafeKey {
        LessSafeKey::new(
            UnboundKey::new(&AES_256_GCM, &self.0).expect("a key of 32 bytes is one of AES-256"),
        )
    }
}

impl fmt::Debug for SealingKey {
    /// Names the key without its bytes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SealingKey")
    }
}

/// The keys the secrets of a service are sealed under: the first, which seals,
/// and, while it takes the place of another or is about to, a second, which is
/// read alone.
#[derive(Debug, Clone)]
pub struct SealingKeys {
    first: SealingKey,
    second: Option<SealingKey>,
}

impl SealingKeys {
    /// The key `first`, which seals, and `second`, whose sealed values are
    /// read; `None` when the two are the same key.
    #[must_use]
    pub fn new(first: SealingKey, second: Option<SealingKey>) -> Option<Self> {
        let same = second
            .as_ref()
            .is_some_and(|second| second.id() == first.id());
        (!same).then_some(Self { first, second })
    }

    /// The key that seals.
    #[must_use]
    pub const fn first(&self) -> &SealingKey {
        &self.first
    }

    /// The key that is read beside the first.
    #[must_use]
    pub const fn second(&self) -> Option<&SealingKey> {
        self.second.as_ref()
    }

    /// The keys, the first before the second.
    pub fn each(&self) -> impl Iterator<Item = &SealingKey> {
        iter::once(&self.first).chain(&self.second)
    }

    /// `plaintext`, sealed for `context` under the first key.
    #[must_use]
    pub fn seal(&self, plaintext: &[u8], context: &[u8]) -> Vec<u8> {
        self.first.seal(plaintext, context)
    }

    /// The plaintext of `sealed`, sealed for `context` under either key.
    ///
    /// # Errors
    ///
    /// Returns why it does not open.
    pub fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, OpenError> {
        match (self.first.open(sealed, context), &self.second) {
            (Err(OpenError::OtherKey), Some(second)) => second.open(sealed, context),
            (opened, _) => opened,
        }
    }

    /// The digest of `message`, keyed by the first key.
    #[must_use]
    pub fn digest(&self, message: &[u8]) -> [u8; 32] {
        self.first.digest(message)
    }

    /// The digests of `message`, keyed by each key: one that was made
    /// before the first key took the place of the second is among them.
    #[must_use]
    pub fn digests(&self, message: &[u8]) -> Vec<[u8; 32]> {
        self.each().map(|key| key.digest(message)).collect()
    }
}

impl From<SealingKey> for SealingKeys {
    fn from(first: SealingKey) -> Self {
        Self {
            first,
            second: None,
        }
    }
}

/// A sealed value that does not open with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OpenError {
    /// It was sealed under another key.
    #[error("the value was sealed under another key")]
    OtherKey,
    /// It names this key, but is not a value the key sealed for the context
    /// it is opened for.
    #[error("the value does not open with the key")]
    Unopened,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_sealed_under_a_new_nonce_and_never_stored_in_the_clear() {
        let key = SealingKey::new([0x0f; KEY_BYTES]);
        let sealed = key.seal(b"s3cr3t", b"row 1");
        assert!(
            !sealed.windows(6).any(|window| window == b"s3cr3t"),
            "the secret is not stored in the clear"
        );
        assert!(sealed.starts_with(&key.id()));
        assert_ne!(sealed, key.seal(b"s3cr3t", b"row 1"));
    }

    /// A later release opens what an earlier one stored, and finds what it
    /// stored by its digest. Both are the work of another library, the value
    /// under the nonce 0 to 11.
    #[test]
    fn what_is_stored_already_opens_and_has_the_same_digest() {
        let key = SealingKey::new([0x0f; KEY_BYTES]);
        let sealed = b"\x9b\x68\xd4\x9b\xb0\x92\xf7\x12\
            \x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\
            \xcc\xec\xb2\xa5\xfb\x15\
            \x35\x80\xf5\x18\xb3\xfa\x15\xf1\x66\xf2\x43\x67\x4c\xfd\x74\xf6";
        assert_eq!(key.open(sealed, b"row 1"), Ok(b"s3cr3t".to_vec()));
        assert_eq!(
            key.digest(b"tst_01 2"),
            *b"\xf5\x52\x7a\xcb\xfc\x95\x6c\xc1\x22\xfd\x72\xe3\x19\x59\xd4\x68\
               \x86\xbb\x0d\x6b\x98\x20\xfe\x20\xc3\x94\x9a\xff\x85\xb1\x51\x19"
        );
    }

    #[test]
    fn a_secret_opens_only_with_its_key_for_its_context() {
        let key = SealingKey::new([0x0f; KEY_BYTES]);
        let sealed = key.seal(b"s3cr3t", b"row 1");
        assert_eq!(key.open(&sealed, b"row 1"), Ok(b"s3cr3t".to_vec()));
        assert_eq!(key.open(&sealed, b"row 2"), Err(OpenError::Unopened));
        assert_eq!(
            SealingKey::new([0xa0; KEY_BYTES]).open(&sealed, b"row 1"),
            Err(OpenError::OtherKey)
        );
        assert_eq!(
            key.open(&sealed[..KEY_ID_BYTES + 4], b"row 1"),
            Err(OpenError::Unopened)
        );
    }

    #[test]
    fn the_first_of_two_keys_seals_and_both_open() {
        let [first, second] = [0x0f, 0xa0].map(|byte| SealingKey::new([byte; KEY_BYTES]));
        let keys = SealingKeys::new(first.clone(), Some(second.clone())).expect("two keys");

        let sealed = keys.seal(b"s3cr3t", b"row 1");
        assert!(sealed.starts_with(&first.id()));
        for sealed in [sealed, second.seal(b"s3cr3t", b"row 1")] {
            assert_eq!(keys.open(&sealed, b"row 1"), Ok(b"s3cr3t".to_vec()));
            assert_eq!(keys.open(&sealed, b"row 2"), Err(OpenError::Unopened));
        }
        let other = SealingKey::new([0x55; KEY_BYTES]).seal(b"s3cr3t", b"row 1");
        assert_eq!(keys.open(&other, b"row 1"), Err(OpenError::OtherKey));
        assert!(SealingKeys::new(first.clone(), Some(first)).is_none());
    }
}
