//! The event log.

use std::time::Duration;

use reqwest::RequestBuilder;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::{Client, HttpClient, joined};
use crate::error::RequestError;
use crate::identifiers::EventPosition;
use crate::messages::{AttemptId, DeliveryId, ErasureId, EventActor, EventType};

/// Maximum page of events the client reads, in bytes, chosen: the kernel ends
/// one with the event that brings their states to 512 KiB, and that one may
/// be the erasure of a candidate, which names every attempt, 33 bytes each.
const MAX_EVENT_PAGE_BYTES: usize = 64 * 1024 * 1024;

/// The resource an event concerns.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EventResource {
    /// The resource's identifier, with the prefix of its type; `None` for a
    /// candidate, the resource of `candidate.erased` and `candidate.removed`.
    pub id: Option<String>,
}

/// The members of an event's resource state that the client reads, of
/// those `docs/kernel-api/events.md` lists for each type.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
pub struct EventState {
    /// The delivery of an attempt's event.
    pub delivery: Option<DeliveryId>,
    /// When the attempt of `attempt.completed` completed, which is before the
    /// event was recorded where the kernel came to it late.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub completed_at: Option<OffsetDateTime>,
    /// What ended the attempt of `attempt.completed`.
    pub reason: Option<AttemptEnd>,
    /// The times in which nothing was heard of the candidate of
    /// `attempt.completed`, in order, the 100 longest where there are more;
    /// empty for an event of any other type.
    #[serde(default)]
    pub silences: Vec<Silence>,
    /// The attempt of a result's event.
    pub attempt: Option<AttemptId>,
    /// The revision of a result's event, as
    /// [`AttemptResult::revision`](crate::AttemptResult::revision) counts
    /// it.
    pub revision: Option<u32>,
    /// The attempts of an erasure's event, which may be none; empty for an
    /// event of any other type.
    #[serde(default)]
    pub attempts: Vec<AttemptId>,
    /// The erasure of an erasure's event.
    pub erasure: Option<ErasureId>,
    /// The attempts that a rescoring skipped, the first 1,000, of the event
    /// of its end; empty for an event of any other type.
    #[serde(default)]
    pub skipped: Vec<AttemptId>,
    /// When the outage of the kernel that `outage.ended` tells of began.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub began_at: Option<OffsetDateTime>,
    /// When that outage ended.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub ended_at: Option<OffsetDateTime>,
}

/// A time in which nothing was heard of the candidate of an attempt in
/// progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silence {
    /// When something was heard last.
    #[serde(with = "time::serde::rfc3339")]
    pub last_heard_at: OffsetDateTime,
    /// When it ended: with the candidate's next request, or with the suspension
    /// or the completion that came first.
    #[serde(with = "time::serde::rfc3339")]
    pub ended_at: OffsetDateTime,
    /// Whether the candidate's request ended it.
    pub heard_again: bool,
}

/// What ended an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AttemptEnd {
    /// Its candidate.
    Ended,
    /// The time of its test, or of what was left of the test.
    TimeLimitElapsed,
    /// A client.
    Terminated,
    /// The end of its delivery.
    DeliveryEnded,
    /// The CAT engine of its last section, which gave no more items.
    SectionEnded,
    /// The CAT engine of its last section, which failed for as long as a
    /// candidate waits for it.
    SectionCutShort,
    /// An end this client does not know, or the reason of an event that is no
    /// end.
    #[serde(other)]
    Other,
}

/// An event of the log.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Event {
    /// Its position in the log, after which a read continues.
    pub position: EventPosition,
    /// Its type, such as `result.finalized`: the name [`EventType`]'s
    /// display gives for a type the client names.
    #[serde(rename = "type")]
    pub event_type: String,
    /// When it was recorded.
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    /// Who caused it; `None` in an event that names nobody, as one a client
    /// makes of what the resources show.
    pub actor: Option<EventActor>,
    /// The resource it concerns.
    pub resource: EventResource,
    /// The members of the resource's state that the client reads.
    pub state: EventState,
}

/// A read of the event log.
#[derive(Debug, Deserialize)]
pub struct EventPage {
    /// The events, in the order they were recorded.
    pub data: Vec<Event>,
    /// The position to read after next: the one given once no event follows
    /// it, which an empty page of some types does not say.
    pub position: EventPosition,
}

/// How long a read of the event log waits for an event when none follows
/// its position, in seconds: by default not at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct EventWait(u8);

impl EventWait {
    /// Maximum wait the API allows, 55 seconds.
    pub const MAX: Self = Self(55);

    /// The wait, in whole seconds.
    fn as_duration(self) -> Duration {
        Duration::from_secs(self.0.into())
    }
}

/// What a read of the event log asks for.
#[derive(Debug, Default, Serialize)]
pub struct EventQuery<'a> {
    /// The position to read after, or `None` to read from the first event
    /// kept.
    pub after: Option<&'a EventPosition>,
    /// The types to read, or every type when empty.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub types: &'a [EventType],
    /// How long to wait for an event when none follows the position.
    pub wait: EventWait,
}

impl Client {
    /// Reads the event log as `query` asks. Needs the scope `events:read`.
    /// A read that waits has a timeout of its wait plus
    /// [`HttpClient::REQUEST_TIMEOUT`]. One after a position before the
    /// events kept is refused, and
    /// [`RequestError::position_to_go_on_after`] then gives where to go on.
    pub async fn read_events(&self, query: &EventQuery<'_>) -> Result<EventPage, RequestError> {
        self.send_within(self.events_request(query), MAX_EVENT_PAGE_BYTES)
            .await
    }

    /// The request of [`Client::read_events`].
    fn events_request(&self, query: &EventQuery<'_>) -> RequestBuilder {
        self.get(&["events"])
            .query(query)
            .timeout(query.wait.as_duration() + HttpClient::REQUEST_TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use reqwest::Url;

    use super::*;
    use crate::connection::{ApiCredential, KernelUrl};

    #[test]
    fn a_read_times_out_after_its_wait_and_the_request_timeout() {
        let url = Url::parse("http://127.0.0.1:8080").expect("a URL");
        let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
        let client = Client::new(
            KernelUrl::new(url).expect("a kernel's URL"),
            ApiCredential::new(secret).expect("an API credential"),
        );
        for (wait, timeout) in [
            (EventWait::default(), HttpClient::REQUEST_TIMEOUT),
            (
                EventWait::MAX,
                Duration::from_secs(55) + HttpClient::REQUEST_TIMEOUT,
            ),
        ] {
            let query = EventQuery {
                wait,
                ..EventQuery::default()
            };
            let request = client.events_request(&query).build().expect("a request");
            assert_eq!(request.timeout(), Some(&timeout));
        }
    }
}
