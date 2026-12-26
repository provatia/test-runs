//! Passwords: any text of 15 to 128 Unicode code points, with no rule on
//! the characters it holds but no common one and none made of names that
//! are known of the staff member, stored only as an
//! Argon2id hash of 19 MiB of memory, 2 iterations, and 1 degree of
//! parallelism.
//!
//! A hash takes tens of milliseconds of computation and 19 MiB, so it runs
//! off the asynchronous workers, and an instance computes one for each CPU
//! at once: however many requests arrive, the hashes hold at most that
//! memory. A further request waits for its [`Turn`], for
//! [`turns::TURN_WAIT`] at most: a sign-in goes on though its client leaves,
//! so those sent faster than they are checked would gather without end.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::fmt;
use std::hint::black_box;
use std::num::NonZero;
use std::str::FromStr;
use std::sync::{Arc, LazyLock};
use std::thread::available_parallelism;

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};
use thiserror::Error;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinError;

use crate::text::composed;
use crate::turns;

/// The code points a password has at least: OWASP ASVS 5.0.0, 6.2.1, which
/// strongly recommends 15.
const MIN_CHARACTERS: usize = 15;
/// The code points a password has at most.
const MAX_CHARACTERS: usize = 128;

/// The memory a hash is computed with, in KiB: 19 MiB, with the passes and the
/// lanes that the OWASP Password Storage Cheat Sheet, "Introduction", gives
/// for it.
const MEMORY_KIB: u32 = 19 * 1024;
/// The passes a hash makes over its memory.
const ITERATIONS: u32 = 2;
/// The lanes a hash is computed in.
const PARALLELISM: u32 = 1;

/// The commonly used passwords no password may be, in lower case, the
/// list whose source and selection `docs/dependencies.md` records.
static COMMON: LazyLock<HashSet<String>> = LazyLock::new(|| {
    include_str!("common-passwords.txt")
        .lines()
        .map(str::to_lowercase)
        .collect()
});

/// The name of the product, of which no password is made.
const PRODUCT: &str = "Provatia";

/// The hashes an instance computes at once. Copies share their turns.
#[derive(Debug, Clone)]
pub struct Hashing(Arc<Semaphore>);

impl Hashing {
    /// As many at once as `at_once`.
    #[must_use]
    pub fn new(at_once: usize) -> Self {
        Self(Arc::new(Semaphore::new(at_once)))
    }

    /// The turn of one hash, once fewer than the most are computed.
    ///
    /// # Errors
    ///
    /// Returns that none came within [`turns::TURN_WAIT`].
    pub async fn turn(&self) -> Result<Turn, HashError> {
        let permit = turns::turn(&self.0).await.ok_or(HashError::Busy)?;
        Ok(Turn { _permit: permit })
    }
}

impl Default for Hashing {
    /// One for each CPU.
    fn default() -> Self {
        Self::new(available_parallelism().map_or(1, NonZero::get))
    }
}

/// The turn of one hash among those an instance computes at once.
#[derive(Debug)]
pub struct Turn {
    _permit: OwnedSemaphorePermit,
}

impl Turn {
    /// The result of `work`, a hash's computation, run off the asynchronous
    /// workers. The turn ends with the work, also when its caller is gone.
    async fn compute<T: Send + 'static>(
        self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, HashError> {
        let computed = tokio::task::spawn_blocking(move || {
            let _turn = self;
            work()
        });
        Ok(computed.await?)
    }
}

/// A hash that was not computed.
#[derive(Debug, Error)]
pub enum HashError {
    /// Others took every turn for [`turns::TURN_WAIT`].
    #[error("too many passwords are being hashed")]
    Busy,
    /// Its task panicked.
    #[error("the password's hash was not computed")]
    Interrupted(#[from] JoinError),
}

/// Whether `password`, in lower case, holds a word of the product's name or
/// of `names`, and no letter beside such words. A name counts by its words
/// and as a whole without what parts them.
fn is_made_of(password: &str, names: &[&str]) -> bool {
    let joined = |text: &str| -> String { text.chars().filter(|c| c.is_alphanumeric()).collect() };
    let mut words: Vec<String> = names
        .iter()
        .chain(&[PRODUCT])
        .flat_map(|name| {
            let name = composed(name).to_lowercase();
            let whole = joined(&name);
            name.split(|c: char| !c.is_alphanumeric())
                .map(str::to_owned)
                .chain([whole])
                .collect::<Vec<_>>()
        })
        .filter(|word| word.chars().any(char::is_alphabetic))
        .collect();
    // A longer word first, so that one it holds leaves no part of it.
    words.sort_unstable_by_key(|word| Reverse(word.len()));
    let given = joined(password);
    let beside = words
        .iter()
        .fold(given.clone(), |left, word| left.replace(word.as_str(), " "));
    beside != given && !beside.chars().any(char::is_alphabetic)
}

/// A password of 15 to 128 code points in Unicode Normalization Form C, as
/// NIST SP 800-63B-4, section 3.1.1.2, has one normalised before it is
/// hashed: a keyboard decides how an accented letter is written, and another
/// writes it otherwise. Its `Debug` form omits it.
pub struct Password(String);

impl Password {
    /// Whether the password is a commonly used one, or made of nothing but
    /// the product's name and `names`: the staff member's, their email
    /// address, and their organisation's. Compared without regard to case,
    /// and whole: one that holds a name beside words of its own is not
    /// blocked (NIST SP 800-63B-4, section 3.1.1.2).
    pub(crate) fn is_blocked(&self, names: &[&str]) -> bool {
        let password = self.0.to_lowercase();
        COMMON.contains(&password) || is_made_of(&password, names)
    }

    /// The password's PHC string: `$argon2id$v=19$m=19456,t=2,p=1$`, a
    /// random salt, and the hash, computed in a turn of `hashing`.
    ///
    /// # Errors
    ///
    /// Returns why the hash was not computed.
    pub(crate) async fn hash(self, hashing: &Hashing) -> Result<String, HashError> {
        let turn = hashing.turn().await?;
        turn.compute(move || hash(&self.0)).await
    }
}

impl FromStr for Password {
    type Err = PasswordLengthError;

    fn from_str(password: &str) -> Result<Self, Self::Err> {
        let password = composed(password);
        if (MIN_CHARACTERS..=MAX_CHARACTERS).contains(&password.chars().count()) {
            Ok(Self(password.into_owned()))
        } else {
            Err(PasswordLengthError)
        }
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(..)")
    }
}

/// A password of fewer than 15 code points or more than 128.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("has {} to {} characters", MIN_CHARACTERS, MAX_CHARACTERS)]
pub struct PasswordLengthError;

/// Whether `entered` is the password whose PHC string `stored` holds, as
/// computed in `turn`. With no hash stored, `entered` is hashed all the same,
/// so that the time of the answer does not show whether a password is stored.
///
/// # Errors
///
/// Returns why the hash was not computed.
pub(crate) async fn matches(
    turn: Turn,
    entered: String,
    stored: Option<String>,
) -> Result<bool, HashError> {
    turn.compute(move || {
        let entered = composed(&entered);
        if let Some(stored) = stored {
            PasswordHash::new(&stored)
                .is_ok_and(|hash| hasher().verify_password(entered.as_bytes(), &hash).is_ok())
        } else {
            black_box(hash(&entered));
            false
        }
    })
    .await
}

/// The PHC string of `password`.
fn hash(password: &str) -> String {
    hasher()
        .hash_password(password.as_bytes())
        .expect("Argon2id hashes a password with a random salt")
        .to_string()
}

/// Argon2id, version 1.3, with the parameters of this module.
fn hasher() -> Argon2<'static> {
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, None)
            .expect("19 MiB, 2 iterations, and 1 lane are parameters of Argon2"),
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;

    #[test]
    fn a_password_has_15_to_128_code_points_of_any_characters() {
        assert!("correct-horse-b".parse::<Password>().is_ok());
        assert!("lima belas huruf saja".parse::<Password>().is_ok());
        assert!("é".repeat(128).parse::<Password>().is_ok());
        assert_eq!(
            "correct-horse-".parse::<Password>().map(|_| ()),
            Err(PasswordLengthError)
        );
        assert_eq!(
            "é".repeat(129).parse::<Password>().map(|_| ()),
            Err(PasswordLengthError)
        );
        assert_eq!(PasswordLengthError.to_string(), "has 15 to 128 characters");
    }

    #[test]
    fn every_common_password_has_15_to_128_code_points_and_is_blocked_in_any_case() {
        assert_eq!(COMMON.len(), 10_898);
        assert!(
            COMMON
                .iter()
                .all(|common| (MIN_CHARACTERS..=MAX_CHARACTERS).contains(&common.chars().count()))
        );
        let listed: Password = "1QAZ2wsx3edc4RFV".parse().expect("a password");
        assert!(listed.is_blocked(&[]));
        let unlisted: Password = "lima belas huruf saja".parse().expect("a password");
        assert!(!unlisted.is_blocked(&["ani@example.org"]));
    }

    #[test]
    fn a_password_made_of_names_is_blocked_and_one_that_adds_to_them_is_not() {
        let names = ["ani.wijaya@example.org", "Ani Wijaya", "Northfield College"];
        let blocked = |password: &str| {
            password
                .parse::<Password>()
                .expect("a password")
                .is_blocked(&names)
        };
        for made in [
            "Ani.Wijaya@example.org",
            "Provatia-Provatia",
            "northfieldcollege2027",
            "Ani Wijaya, Northfield!",
        ] {
            assert!(blocked(made), "{made}");
        }
        for own in [
            "lima belas huruf saja",
            "ani wijaya di northfield",
            "8302-5517-9926-4410",
        ] {
            assert!(!blocked(own), "{own}");
        }
    }

    #[test]
    fn a_password_is_counted_and_blocked_in_one_spelling() {
        // 14 letters, written with 15 code points.
        assert!("correct-horsee\u{301}".parse::<Password>().is_err());
        let password: Password = "rene\u{301}e-rene\u{301}e-2027"
            .parse()
            .expect("a password");
        assert!(password.is_blocked(&["Ren\u{e9}e"]));
        let password: Password = "ren\u{e9}e-ren\u{e9}e-2027".parse().expect("a password");
        assert!(password.is_blocked(&["Rene\u{301}e"]));
    }

    #[test]
    fn a_hash_is_argon2id_with_its_parameters_and_a_salt_of_its_own() {
        let first = hash("correct-horse-battery");
        assert!(
            first.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{first}"
        );
        assert!(!first.contains("correct-horse-battery"));
        assert_ne!(
            hash("correct-horse-battery"),
            first,
            "each hash has a salt of its own"
        );
        let password: Password = "correct-horse-battery".parse().expect("a password");
        assert_eq!(format!("{password:?}"), "Password(..)");
    }

    #[tokio::test]
    async fn a_password_matches_its_hash_alone_however_its_letters_are_written() {
        let hashing = Hashing::new(1);
        let stored = "correct-horse-cafe\u{301}"
            .parse::<Password>()
            .expect("a password")
            .hash(&hashing)
            .await
            .expect("a hash");
        for (entered, stored, matching) in [
            ("correct-horse-cafe\u{301}", Some(stored.as_str()), true),
            ("correct-horse-caf\u{e9}", Some(stored.as_str()), true),
            ("correct-horse-cafe", Some(stored.as_str()), false),
            ("correct-horse-caf\u{e9}", None, false),
            ("correct-horse-caf\u{e9}", Some("not a PHC string"), false),
        ] {
            let turn = hashing.turn().await.expect("a turn");
            let matched = matches(turn, entered.to_owned(), stored.map(str::to_owned))
                .await
                .expect("the password is checked");
            assert_eq!(matched, matching, "{entered} against {stored:?}");
        }
    }

    #[tokio::test]
    async fn a_hash_keeps_its_turn_until_it_is_computed_though_nothing_waits_for_it() {
        let hashing = Hashing::new(1);
        let (finish, finished) = std::sync::mpsc::channel();
        let turn = hashing.turn().await.expect("a turn");
        let left = timeout(
            Duration::from_millis(1),
            turn.compute(move || finished.recv()),
        );
        left.await.expect_err("the work has not ended");
        assert_eq!(hashing.0.available_permits(), 0);
        finish.send(()).expect("the work goes on");
        hashing.turn().await.expect("the turn after it");
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_waits_10_seconds_for_its_turn() {
        let hashing = Hashing::new(1);
        let held = hashing.turn().await.expect("a turn");
        let started = tokio::time::Instant::now();
        let refused = hashing.turn().await;
        assert!(matches!(refused, Err(HashError::Busy)), "{refused:?}");
        assert_eq!(started.elapsed().as_secs(), 10);
        drop(held);
        hashing.turn().await.expect("a turn once one is free");
    }
}
