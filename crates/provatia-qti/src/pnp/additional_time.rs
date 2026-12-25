//! The additional testing time a PNP document declares, and what it makes of
//! a maximum time.

use std::time::Duration;

use thiserror::Error;

use super::{DeclaredTime, PnpDocument, PnpEntry, Support, SupportName};

/// A factor by which every maximum time of a session is multiplied: a
/// finite number of at least 1, since the AccessForAll PNP 3.0 information
/// model gives the user "additional time to complete the test" (section
/// 4.1.20), the multiplier "as a multiplier of the set time" (5.6.1), as
/// interpretation INT-065 of the conformance suite reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeMultiplier(f64);

impl TimeMultiplier {
    /// The multiplier `factor`, or `None` unless it is finite and at least
    /// 1.
    #[must_use]
    pub fn new(factor: f64) -> Option<Self> {
        (factor.is_finite() && factor >= 1.0).then_some(Self(factor))
    }

    /// The number every maximum time is multiplied by, finite and at least
    /// 1.
    #[must_use]
    pub fn factor(self) -> f64 {
        self.0
    }
}

/// The additional testing time a session is created with, which adjusts
/// every maximum time limit of the session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AdditionalTime {
    /// Every maximum time is multiplied by a factor.
    Multiplier(TimeMultiplier),
    /// A number of minutes is added to every maximum time.
    Minutes(u32),
    /// No maximum time limit applies.
    Unlimited,
}

/// Why the additional testing time a PNP document declares is none, as
/// interpretation INT-065 of the conformance suite reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AdditionalTimeError {
    /// The multiplier is one no [`TimeMultiplier`] holds.
    #[error("time-multiplier must be a finite number of at least 1")]
    Multiplier,
    /// The number of minutes is negative.
    #[error("fixed-minutes must not be negative")]
    Minutes,
}

impl AdditionalTime {
    /// The time the `additional-testing-time` of `document` declares,
    /// whether or not a support set names the support, or `None` where it
    /// declares none or its `prohibit-set` names the support
    /// (interpretation INT-065 of the conformance suite).
    ///
    /// # Errors
    ///
    /// Refuses a multiplier below 1 or not finite, and a negative number of
    /// minutes, whether or not the support is prohibited.
    pub fn declared(document: &PnpDocument) -> Result<Option<Self>, AdditionalTimeError> {
        let declared = document.content.iter().find_map(|entry| match entry {
            PnpEntry::Support(Support::AdditionalTestingTime(time)) => Some(&time.time),
            _ => None,
        });
        let time = match declared {
            None => return Ok(None),
            Some(DeclaredTime::Multiplier(multiplier)) => TimeMultiplier::new(*multiplier.value())
                .map(Self::Multiplier)
                .ok_or(AdditionalTimeError::Multiplier)?,
            Some(DeclaredTime::FixedMinutes(minutes)) => {
                let minutes =
                    u64::try_from(*minutes.value()).map_err(|_| AdditionalTimeError::Minutes)?;
                // 4,294,967,295 minutes, over 8,000 years, already outlast
                // any session, so a longer time never elapses either.
                Self::Minutes(u32::try_from(minutes).unwrap_or(u32::MAX))
            }
            Some(DeclaredTime::Unlimited) => Self::Unlimited,
        };
        let prohibited = document
            .named_supports()
            .prohibits(SupportName::AdditionalTestingTime);
        Ok((!prohibited).then_some(time))
    }

    /// The maximum time `maximum` adjusted, or `None` for no maximum; a
    /// time beyond the range of a duration stands for the longest one.
    #[must_use]
    pub fn adjust(self, maximum: Duration) -> Option<Duration> {
        match self {
            AdditionalTime::Multiplier(multiplier) => Some(
                Duration::try_from_secs_f64(maximum.as_secs_f64() * multiplier.0)
                    .unwrap_or(Duration::MAX),
            ),
            AdditionalTime::Minutes(minutes) => Some(
                maximum.saturating_add(Duration::from_secs(u64::from(minutes).saturating_mul(60))),
            ),
            AdditionalTime::Unlimited => None,
        }
    }
}
