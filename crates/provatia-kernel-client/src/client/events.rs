//! The event log.

use std::fmt;
use std::time::Duration;

use reqwest::RequestBuilder;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::{Client, HttpClient, joined};
use crate::error::RequestError;
use crate::identifiers::{AttemptId, DeliveryId, ErasureId, EventPosition, ResourceId};

/// The largest page of the event log the API serves, which the client asks
/// for.
const EVENTS_A_PAGE: u8 = 100;

/// The type of an event, which a read of the log asks for.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::EventType;
///
/// assert_eq!(EventType::ResultFinalized.to_string(), "result.finalized");
/// ```
#[derive(Debug, Serialize)]
pub enum EventType {
    /// An attempt was completed: by the candidate, by a client that
    /// terminated it, or by the kernel at an end of its time or of its
    /// delivery.
    #[serde(rename = "attempt.completed")]
    AttemptCompleted,
    /// A candidate's attempts were erased; the event names them.
    #[serde(rename = "candidate.erased")]
    CandidateErased,
    /// The data of an erasure's attempts was removed; the event names the
    /// erasure.
    #[serde(rename = "candidate.removed")]
    CandidateRemoved,
    /// A delivery was closed, on request or at its end.
    #[serde(rename = "delivery.closed")]
    DeliveryClosed,
    /// The rescoring of a delivery ended.
    #[serde(rename = "delivery.rescored")]
    DeliveryRescored,
    /// A completed attempt's result was created, final or awaiting
    /// external scoring.
    #[serde(rename = "result.created")]
    ResultCreated,
    /// A result gained a revision that leaves it awaiting a score, or that
    /// changes it once final: a score supplied while another is still
    /// missing, a score corrected, or outcomes a rescoring changed.
    #[serde(rename = "result.revised")]
    ResultRevised,
    /// A result became final.
    #[serde(rename = "result.finalized")]
    ResultFinalized,
}

/// The type's name in the API, such as `result.finalized`: the name its
/// serialised form carries.
impl fmt::Display for EventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// Who caused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventActor {
    /// The candidate of the attempt.
    Candidate,
    /// A client, with an API credential.
    Credential,
    /// The kernel, acting on its own, as when a time limit elapses.
    Kernel,
}

/// The resource an event concerns.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EventResource {
    /// The resource's identifier, with the prefix of its type; `None` for a
    /// candidate, the resource of `candidate.erased` and `candidate.removed`.
    pub id: Option<ResourceId>,
}

/// The members of an event's resource state that the client reads, of
/// those `docs/kernel-api/events.md` lists for each type.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
pub struct EventState {
    /// The delivery of an attempt's event.
    pub delivery: Option<DeliveryId>,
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
}

/// An event of the log.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
    /// The position to read after next.
    pub position: EventPosition,
}

/// How long a read of the event log waits for an event when none follows
/// its position: whole seconds from 0, which does not wait, to 55, the
/// longest the API allows.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::EventWait;
///
/// assert_eq!(EventWait::from_seconds(56), None);
/// assert_eq!(EventWait::MAX, EventWait::from_seconds(55).expect("a wait"));
/// assert_eq!(EventWait::default(), EventWait::from_seconds(0).expect("a wait"));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct EventWait(u8);

impl EventWait {
    /// Maximum wait the API allows, 55 seconds.
    pub const MAX: Self = Self(55);

    /// A wait of `seconds`, or `None` beyond [`EventWait::MAX`].
    #[must_use]
    pub const fn from_seconds(seconds: u8) -> Option<Self> {
        if seconds <= Self::MAX.0 {
            Some(Self(seconds))
        } else {
            None
        }
    }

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
        self.send(self.events_request(query)).await
    }

    /// The request of [`Client::read_events`].
    fn events_request(&self, query: &EventQuery<'_>) -> RequestBuilder {
        self.get(&["events"])
            .query(&[("limit", EVENTS_A_PAGE)])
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
