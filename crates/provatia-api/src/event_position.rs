//! Positions in an event log, as clients see them.
//!
//! A log belongs to one owner, a tenant of the kernel or an organisation of
//! the assessment platform, and a position in it is an event's number in a
//! sequence that every owner on the database shares. A client receives it
//! encrypted as one AES-256 block under the owner's key, so that its
//! positions count nothing of other owners' events, and the service decrypts
//! a position a client gives before it queries.
//!
//! A block that is not the encryption of a position under the key, such as
//! one written under another owner's key, decrypts to uniformly random bits,
//! of which 2^-65 are a number that a `bigint` holds and is not negative.

use std::fmt;
use std::time::Duration;

use aws_lc_rs::cipher::{
    AES_256, DecryptingKey, DecryptionContext, EncryptingKey, UnboundCipherKey,
};
use uuid::Uuid;

use crate::identifier::{base32_decode, base32_encode};

/// How long an event stays in an event log, after which it is deleted: 90
/// days.
pub const EVENT_LIFETIME: Duration = Duration::from_hours(90 * 24);

/// A position in an event log: the number an event has in the database's
/// sequence, never negative. The default, 0, is the log's beginning, before
/// every event.
///
/// # Examples
///
/// ```
/// use provatia_api::{EventPosition, EventPositionKey};
///
/// let key = EventPositionKey::new(&[7; 32]).expect("a key of 32 bytes");
/// let position = EventPosition::stored(4_115);
/// let written = key.write(position);
/// assert_eq!(key.read(&written), Some(position));
/// let of_another = EventPositionKey::new(&[8; 32]).expect("a key of 32 bytes");
/// assert_eq!(of_another.read(&written), None);
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
pub struct EventPosition(i64);

impl EventPosition {
    /// The position of the event stored with `sequence`.
    #[must_use]
    pub const fn stored(sequence: i64) -> Self {
        Self(sequence)
    }

    /// The event's sequence, as the database stores it.
    #[must_use]
    pub const fn sequence(self) -> i64 {
        self.0
    }
}

/// The key under which the positions in an owner's event log are encrypted.
/// Its `Debug` form omits the key.
pub struct EventPositionKey {
    encrypting: EncryptingKey,
    decrypting: DecryptingKey,
}

impl EventPositionKey {
    /// The key whose bytes are `key`, or `None` when they are not 32 bytes
    /// long, AES-256's length.
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        let unbound = || UnboundCipherKey::new(&AES_256, key).ok();
        Some(Self {
            encrypting: EncryptingKey::ecb(unbound()?).ok()?,
            decrypting: DecryptingKey::ecb(unbound()?).ok()?,
        })
    }

    /// `position`, encrypted and written as an identifier without a
    /// prefix.
    ///
    /// # Panics
    ///
    /// Panics if AES-256 fails to encrypt one block, which its library does
    /// for no block of 16 bytes.
    #[must_use]
    pub fn write(&self, position: EventPosition) -> String {
        let mut block = u128::from(position.0.cast_unsigned()).to_be_bytes();
        self.encrypting
            .encrypt(&mut block)
            .expect("ECB encrypts one block of AES's length");
        base32_encode(Uuid::from_u128(u128::from_be_bytes(block)))
    }

    /// The position `text` holds under this key, or `None` when `text` is
    /// not an identifier without a prefix or decrypts to no position.
    ///
    /// # Panics
    ///
    /// Panics if AES-256 fails to decrypt one block, as
    /// [`write`](Self::write) does.
    #[must_use]
    pub fn read(&self, text: &str) -> Option<EventPosition> {
        let mut block = base32_decode(text)?.as_u128().to_be_bytes();
        // ECB decrypts the block in place (aws-lc-rs, `DecryptingKey::decrypt`).
        self.decrypting
            .decrypt(&mut block, DecryptionContext::None)
            .expect("ECB decrypts one block of AES's length");
        i64::try_from(u128::from_be_bytes(block))
            .ok()
            .map(EventPosition)
    }
}

impl fmt::Debug for EventPositionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventPositionKey").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> EventPositionKey {
        EventPositionKey::new(&[byte; 32]).expect("a key of 32 bytes")
    }

    #[test]
    fn a_written_position_reads_back_under_its_key_alone() {
        let position = EventPosition::stored(4_115);
        let written = key(7).write(position);
        assert_eq!(key(7).read(&written), Some(position));
        assert_eq!(key(8).read(&written), None);
        assert_ne!(written, key(8).write(position));
    }

    #[test]
    fn a_block_of_no_sequence_reads_as_none() {
        let written = key(7).write(EventPosition::stored(-1));
        assert_eq!(key(7).read(&written), None);
    }

    #[test]
    fn a_key_of_another_length_is_no_position_key() {
        assert!(EventPositionKey::new(&[7; 16]).is_none());
    }
}
