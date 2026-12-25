//! What the kernel's waiting requests wait for: a change to an attempt, or
//! to a tenant's event log, each notified on a channel of its own through
//! `provatia_service::notifications`.
//!
//! A change to an attempt's state or position notifies the channel
//! `provatia_attempt` with the attempt's UUID, and a recorded event notifies
//! `provatia_event` with the tenant's UUID, once the transaction that makes
//! the change commits.

use uuid::Uuid;

use crate::id::{AttemptId, TenantId};

/// What a waiting request waits for a change to, and a notification names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Subject {
    /// An attempt's state and the candidate's position, notified on the
    /// channel `provatia_attempt`.
    Attempt(AttemptId),
    /// A tenant's event log, notified on the channel `provatia_event`.
    Events(TenantId),
}

impl Subject {
    const ATTEMPT: &'static str = "provatia_attempt";
    const EVENTS: &'static str = "provatia_event";
    /// The channels every database notifies on.
    pub(crate) const CHANNELS: &'static [&'static str] = &[Self::ATTEMPT, Self::EVENTS];
}

impl provatia_service::notifications::Subject for Subject {
    fn channel(self) -> &'static str {
        match self {
            Subject::Attempt(_) => Self::ATTEMPT,
            Subject::Events(_) => Self::EVENTS,
        }
    }

    /// Its UUID.
    fn payload(self) -> String {
        match self {
            Subject::Attempt(attempt) => attempt.uuid().to_string(),
            Subject::Events(tenant) => tenant.uuid().to_string(),
        }
    }

    fn from_notification(channel: &str, payload: &str) -> Option<Self> {
        match channel {
            Self::ATTEMPT => Some(Subject::Attempt(AttemptId::from(
                payload.parse::<Uuid>().ok()?,
            ))),
            Self::EVENTS => Some(Subject::Events(TenantId::from(
                payload.parse::<Uuid>().ok()?,
            ))),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use provatia_service::notifications::Subject as _;

    use super::*;

    #[test]
    fn each_subject_is_read_back_from_its_notification() {
        for subject in [
            Subject::Attempt(AttemptId::from(Uuid::from_u128(1))),
            Subject::Events(TenantId::from(Uuid::from_u128(9))),
        ] {
            assert_eq!(
                Subject::from_notification(subject.channel(), &subject.payload()),
                Some(subject)
            );
            assert!(Subject::CHANNELS.contains(&subject.channel()));
        }
        assert_eq!(Subject::from_notification("provatia_attempt", "7"), None);
        assert_eq!(Subject::from_notification("another", ""), None);
    }
}
