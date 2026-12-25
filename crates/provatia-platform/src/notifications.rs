//! What the assessment platform's waiting requests wait for: a change to an
//! entry's state, notified on the channel `provatia_entry` with the entry's
//! UUID once the transaction that makes it commits, through
//! `provatia_service::notifications`.

use uuid::Uuid;

use crate::id::EntryId;

/// What a waiting request waits for a change to, and a notification names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    /// An entry's state.
    Entry(EntryId),
}

impl Subject {
    const ENTRY: &'static str = "provatia_entry";
    /// The channels the database notifies on.
    pub(crate) const CHANNELS: &'static [&'static str] = &[Self::ENTRY];
}

impl provatia_service::notifications::Subject for Subject {
    fn channel(self) -> &'static str {
        match self {
            Self::Entry(_) => Self::ENTRY,
        }
    }

    fn payload(self) -> String {
        match self {
            Self::Entry(entry) => entry.uuid().to_string(),
        }
    }

    fn from_notification(channel: &str, payload: &str) -> Option<Self> {
        match channel {
            Self::ENTRY => Some(Self::Entry(EntryId::from(payload.parse::<Uuid>().ok()?))),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use provatia_service::notifications::Subject as _;

    use super::*;

    #[test]
    fn an_entry_is_read_back_from_its_notification() {
        let subject = Subject::Entry(EntryId::from(Uuid::from_u128(7)));
        assert_eq!(
            Subject::from_notification(subject.channel(), &subject.payload()),
            Some(subject)
        );
        assert_eq!(Subject::from_notification("provatia_entry", "7"), None);
        assert_eq!(Subject::from_notification("provatia_attempt", ""), None);
    }
}
