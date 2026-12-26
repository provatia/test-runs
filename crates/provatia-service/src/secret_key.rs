//! The key of a service's configuration that seals the secrets the service
//! reads back: the two variables that hold it and the one that takes its
//! place, and the record, in the service's database, of the key the
//! database's secrets are sealed under. The record is one row of the
//! service's table `sealing_key`, whose `key_id` is the key's identifier.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use sqlx::PgConnection;
use thiserror::Error;

use crate::sealing::{KEY_BYTES, SealingKey, SealingKeys};
use crate::{ConfigurationError, RefusalError, Variables};

/// What the variable of the key holds.
const FIRST_VALUE: &str = "32 bytes in base64, such as openssl rand -base64 32 prints";
/// What the variable of the second key holds.
const SECOND_VALUE: &str = "32 bytes in base64, of another key than the one that seals";

/// The names of the variables that hold a service's keys.
#[derive(Debug, Clone, Copy)]
pub struct SecretKeyVariables {
    /// The variable of the key that seals.
    pub first: &'static str,
    /// The variable of a second key, whose sealed secrets are read while
    /// one key takes the place of the other.
    pub second: &'static str,
}

impl SecretKeyVariables {
    /// The keys `variables` hold.
    ///
    /// # Errors
    ///
    /// Returns the variable that is missing or holds no key, or a second
    /// variable that holds the key of the first.
    pub fn read(&self, variables: &Variables) -> Result<SealingKeys, ConfigurationError> {
        let first = sealing_key(variables.required(self.first, FIRST_VALUE)?)
            .ok_or_else(|| ConfigurationError::invalid(self.first, FIRST_VALUE))?;
        let invalid = || ConfigurationError::invalid(self.second, SECOND_VALUE);
        let second = variables
            .value(self.second)
            .map(|text| sealing_key(text).ok_or_else(invalid))
            .transpose()?;
        SealingKeys::new(first, second).ok_or_else(invalid)
    }

    /// The keys `variables` hold, of a service that seals nothing until it
    /// has one: none when neither variable is set.
    ///
    /// # Errors
    ///
    /// Returns what [`Self::read`] does, once either is set.
    pub fn read_if_set(
        &self,
        variables: &Variables,
    ) -> Result<Option<SealingKeys>, ConfigurationError> {
        [self.first, self.second]
            .iter()
            .any(|variable| variables.value(variable).is_some())
            .then(|| self.read(variables))
            .transpose()
    }

    /// The second of `keys`, which the first is to replace.
    ///
    /// # Errors
    ///
    /// Refuses `keys` without a second, naming both variables.
    pub fn replaced<'a>(&self, keys: &'a SealingKeys) -> Result<&'a SealingKey, RefusalError> {
        keys.second().ok_or_else(|| {
            RefusalError::new(format!(
                "give the key to replace in {}, and the one that takes its place in {}",
                self.second, self.first
            ))
        })
    }

    /// Records the first of `keys` as the key the secrets of the database of
    /// `connection` are sealed under, unless one is recorded, and checks
    /// that the one recorded is among `keys`.
    ///
    /// # Errors
    ///
    /// Returns why the record cannot be read or written, or that another
    /// key is recorded.
    pub async fn check(
        &self,
        connection: &mut PgConnection,
        keys: &SealingKeys,
    ) -> Result<(), SecretKeyError> {
        sqlx::query("INSERT INTO sealing_key (key_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(keys.first().id().as_slice())
            .execute(&mut *connection)
            .await?;
        let recorded: Vec<u8> = sqlx::query_scalar("SELECT key_id FROM sealing_key")
            .fetch_one(connection)
            .await?;
        if keys.each().any(|key| recorded == key.id()) {
            Ok(())
        } else {
            Err(SecretKeyError::Other(*self))
        }
    }
}

/// Records `key` in the place of the one it replaces, under which nothing
/// is sealed any more, or which is lost.
///
/// # Errors
///
/// Returns the database's error.
pub async fn record(connection: &mut PgConnection, key: &SealingKey) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO sealing_key (key_id) VALUES ($1)
         ON CONFLICT (recorded) DO UPDATE SET key_id = EXCLUDED.key_id",
    )
    .bind(key.id().as_slice())
    .execute(connection)
    .await?;
    Ok(())
}

/// The key `text` writes in base64, if it writes one.
fn sealing_key(text: &str) -> Option<SealingKey> {
    let bytes = BASE64.decode(text).ok()?;
    Some(SealingKey::new(<[u8; KEY_BYTES]>::try_from(bytes).ok()?))
}

/// Keys the database's secrets are not sealed under, or a record of their
/// key that cannot be read.
#[derive(Debug, Error)]
pub enum SecretKeyError {
    /// The record of the key cannot be read or written.
    #[error("cannot read the key the database's secrets are sealed under")]
    Read(#[from] sqlx::Error),
    /// The database's secrets are sealed under another key.
    #[error(
        "the database's secrets are sealed under another key than the one {} holds; \
         give that key there, or in {} while another takes its place",
        .0.first, .0.second
    )]
    Other(SecretKeyVariables),
}

impl SecretKeyError {
    /// Whether the keys are refused, and so must change before a command
    /// can succeed.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        matches!(self, Self::Other(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VARIABLES: SecretKeyVariables = SecretKeyVariables {
        first: "FIRST",
        second: "SECOND",
    };
    /// 32 bytes of 7.
    const SEVENS: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
    /// 32 bytes of 9.
    const NINES: &str = "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=";

    fn read(variables: &[(&str, &str)]) -> Result<SealingKeys, ConfigurationError> {
        VARIABLES.read(&variables.iter().copied().collect())
    }

    #[test]
    fn one_key_or_two_different_ones_are_read() {
        let [sevens, nines] = [7, 9].map(|byte| SealingKey::new([byte; KEY_BYTES]).id());
        let ids = |keys: &SealingKeys| keys.each().map(SealingKey::id).collect::<Vec<_>>();
        let one = read(&[("FIRST", SEVENS)]).expect("a key");
        assert_eq!(ids(&one), [sevens]);
        let refused = VARIABLES.replaced(&one).expect_err("no key to replace");
        assert_eq!(
            refused.to_string(),
            "give the key to replace in SECOND, and the one that takes its place in FIRST"
        );
        let two = read(&[("FIRST", SEVENS), ("SECOND", NINES)]).expect("two keys");
        assert_eq!(ids(&two), [sevens, nines]);
        assert_eq!(VARIABLES.replaced(&two).expect("a key").id(), nines);
    }

    #[test]
    fn a_service_may_do_without_keys_but_not_with_a_second_alone() {
        let read = |variables: &[(&str, &str)]| {
            VARIABLES
                .read_if_set(&variables.iter().copied().collect())
                .map(|keys| keys.is_some())
        };
        assert!(!read(&[]).expect("no keys"));
        assert!(read(&[("FIRST", SEVENS)]).expect("a key"));
        let error = read(&[("SECOND", SEVENS)]).expect_err("no first key");
        assert_eq!(error.variable, "FIRST");
    }

    #[test]
    fn a_variable_without_a_key_of_its_own_is_named_and_its_value_is_not() {
        for (variables, named) in [
            (vec![("SECOND", NINES)], "FIRST"),
            (vec![("FIRST", "BwcHBw==")], "FIRST"),
            (
                vec![("FIRST", "no key, of 44 characters, which is no base64")],
                "FIRST",
            ),
            (vec![("FIRST", SEVENS), ("SECOND", "CQkJCQ==")], "SECOND"),
            (vec![("FIRST", SEVENS), ("SECOND", SEVENS)], "SECOND"),
        ] {
            let error = read(&variables).expect_err("no keys");
            assert_eq!(error.variable, named, "{variables:?}");
            let written = format!("{error} {error:?}");
            assert!(
                variables.iter().all(|(_, value)| !written.contains(value)),
                "{written}"
            );
        }
    }
}
