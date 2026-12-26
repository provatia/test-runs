//! The binding of a resource link, as the tables `links` and `deep_links`
//! both store it.

use std::num::NonZeroU32;

use provatia_kernel_client::DeliveryId;

/// What a resource link is bound to.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// The delivery a learner's launch starts an attempt in.
    pub delivery: DeliveryId,
    /// The attempts a learner may complete, or `None` for no limit.
    pub attempt_limit: Option<NonZeroU32>,
}

/// The attempt limit `text` states.
///
/// # Errors
///
/// Returns what is wrong when `text` is not a whole number from 1 to the
/// largest an `attempt_limit` column stores.
pub fn parse_attempt_limit(text: &str) -> Result<NonZeroU32, &'static str> {
    text.parse::<NonZeroU32>()
        .ok()
        .filter(|limit| i32::try_from(limit.get()).is_ok())
        .ok_or("not a whole number from 1 to 2147483647")
}

impl Binding {
    /// The binding to `delivery` with the stored `attempt_limit`; an error
    /// when the limit is below 1.
    pub(crate) fn from_stored(
        delivery: String,
        attempt_limit: Option<i32>,
    ) -> Result<Self, sqlx::Error> {
        let attempt_limit = attempt_limit
            .map(|limit| {
                u32::try_from(limit)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| sqlx::Error::Decode(format!("attempt limit {limit}").into()))
            })
            .transpose()?;
        Ok(Self {
            delivery: DeliveryId::from(delivery),
            attempt_limit,
        })
    }

    /// The attempt limit as an `attempt_limit` column stores it, an
    /// `integer`.
    pub(crate) fn stored_attempt_limit(&self) -> Result<Option<i32>, sqlx::Error> {
        self.attempt_limit
            .map(|limit| i32::try_from(limit.get()))
            .transpose()
            .map_err(|error| sqlx::Error::Encode(Box::new(error)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_limit_is_a_whole_number_from_1_to_what_the_database_stores() {
        assert_eq!(parse_attempt_limit("1"), Ok(NonZeroU32::MIN));
        assert!(parse_attempt_limit("2147483647").is_ok());
        for refused in ["", "0", "-1", "1.5", "three", "2147483648"] {
            assert!(parse_attempt_limit(refused).is_err(), "{refused}");
        }
    }
}
