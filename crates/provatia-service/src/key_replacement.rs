//! What the commands `replace-key` share, which seal the stored secrets of
//! a service again under the first of two keys while instances that read
//! both serve.
//!
//! Each value names the key it is sealed under, so a run that is
//! interrupted leaves nothing to undo, and the next goes on. A pass leaves
//! the rows other transactions hold for the next, so that a request never
//! waits for a batch that waits for it.

use std::fmt;
use std::ops::AddAssign;
use std::time::Duration;

use sqlx::{AssertSqlSafe, PgConnection};

use crate::sealing::SealingKey;

/// The most rows one transaction seals again.
pub const BATCH: i64 = 100;
/// The time between two passes, when one left rows other transactions held.
const PAUSE: Duration = Duration::from_secs(1);

/// What a pass over stored secrets did.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pass {
    /// The secrets sealed again.
    pub sealed: u64,
    /// The values that name the second key and do not open under it, which
    /// stay as they are.
    pub unopened: u64,
    /// The values that name the second key after the pass, those that do
    /// not open and those other transactions hold.
    pub left: u64,
}

impl AddAssign for Pass {
    fn add_assign(&mut self, other: Self) {
        self.sealed += other.sealed;
        self.unopened += other.unopened;
        self.left += other.left;
    }
}

/// What a replacement did, displayed as its command prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replaced {
    /// The secrets sealed again.
    pub sealed: u64,
    /// The values that name the second key and do not open under it, which
    /// stay as they are.
    pub unopened: u64,
}

impl AddAssign for Replaced {
    fn add_assign(&mut self, other: Self) {
        self.sealed += other.sealed;
        self.unopened += other.unopened;
    }
}

impl fmt::Display for Replaced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { sealed, unopened } = self;
        write!(
            f,
            "sealed again: {sealed}\nleft under the second key: {unopened}"
        )?;
        if *unopened > 0 {
            f.write_str("\nno key opens what is left")?;
        }
        Ok(())
    }
}

/// Runs `pass` over the stored secrets, and again after a pause, until it
/// leaves none under the second key but what does not open.
///
/// # Errors
///
/// Returns the first error of `pass`.
pub async fn repeat<E>(mut pass: impl AsyncFnMut() -> Result<Pass, E>) -> Result<Replaced, E> {
    let mut sealed = 0;
    loop {
        let done = pass().await?;
        sealed += done.sealed;
        if done.left <= done.unopened {
            return Ok(Replaced {
                sealed,
                unopened: done.unopened,
            });
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// How many values of the column `column` of `table` that `connection` sees
/// are sealed under `key`, with those another transaction holds.
///
/// # Errors
///
/// Returns the database's error.
pub async fn count_under(
    connection: &mut PgConnection,
    (table, column): (&'static str, &'static str),
    key: &SealingKey,
) -> Result<u64, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE substring({column} FROM 1 FOR 8) = $1"
    )))
    .bind(key.id().as_slice())
    .fetch_one(connection)
    .await?;
    Ok(count.unsigned_abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::convert::Infallible;

    /// A pass that seals `sealed`, and leaves `left` values, `unopened` of
    /// which do not open.
    fn pass(sealed: u64, unopened: u64, left: u64) -> Pass {
        Pass {
            sealed,
            unopened,
            left,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn passes_are_repeated_until_nothing_is_left_but_what_does_not_open() {
        let mut passes = [pass(3, 1, 2), pass(0, 1, 2), pass(1, 1, 1), pass(9, 0, 0)].into_iter();
        let replaced = repeat(async || Ok::<_, Infallible>(passes.next().expect("a pass")))
            .await
            .unwrap_or_else(|never| match never {});
        assert_eq!(
            replaced.to_string(),
            "sealed again: 4\nleft under the second key: 1\nno key opens what is left"
        );
        assert_eq!(passes.count(), 1);
    }
}
