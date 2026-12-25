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
