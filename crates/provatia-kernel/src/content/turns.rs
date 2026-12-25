//! The turns by which an instance works on one package at a time, and on one
//! document sent alone, and the room it has for the bodies of those that wait
//! and for the files it sends CAT engines, so that content takes a stated
//! memory however many requests carry it. A request that waits too long for
//! either is refused, since its client may have left it waiting.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use provatia_api::{discard_rest, held_length};
use tokio::sync::{Mutex, OwnedMutexGuard, OwnedSemaphorePermit, Semaphore};

use crate::api::problem::{ApiError, Code};

/// How long a request waits for room, and again for its turn: 10 s, as for a
/// connection to the database or for a lock, so that a client with the 30 s
/// of `provatia_kernel_client` is answered before it gives up. Also what
/// `Retry-After` asks of one refused.
const MAX_WAIT: Duration = Duration::from_secs(10);

/// The turns of one kind of work. Copies share them.
#[derive(Debug, Clone)]
pub(crate) struct Turns {
    turn: Arc<Mutex<()>>,
    /// The bytes of bodies the instance holds at once, waiting or worked on.
    room: Arc<Semaphore>,
}

impl Turns {
    /// Turns whose work holds at most `max_held_bytes` of bodies.
    pub(crate) fn new(max_held_bytes: usize) -> Self {
        Self {
            turn: Arc::default(),
            room: Arc::new(Semaphore::new(max_held_bytes)),
        }
    }

    /// Room for `length` bytes, at most those the turns hold. It is taken
    /// before the turn, never after, so that neither waits for the other.
    ///
    /// # Errors
    ///
    /// Refuses the request once it has waited [`MAX_WAIT`].
    pub(crate) async fn room_for(&self, length: usize) -> Result<OwnedSemaphorePermit, ApiError> {
        // A length is at most 256 MiB, which u32 holds.
        let permits = u32::try_from(length).unwrap_or(u32::MAX);
        let room = Arc::clone(&self.room).acquire_many_owned(permits);
        // The semaphore is never closed.
        within_max_wait(room).await?.map_err(|_| busy())
    }

    /// Room for `body`, of at most `max_bytes`, of which nothing is read
    /// meanwhile. The body of a request refused is dropped as it arrives, so
    /// that a client still sending it reads why.
    ///
    /// # Errors
    ///
    /// As [`Turns::room_for`].
    pub(super) async fn room_for_body(
        &self,
        body: &mut Body,
        max_bytes: usize,
    ) -> Result<OwnedSemaphorePermit, ApiError> {
        let room = self.room_for(held_length(body, max_bytes)).await;
        if room.is_err() {
            discard_rest(body, 2 * max_bytes).await;
        }
        room
    }

    /// The turn, which the work keeps until it has ended.
    ///
    /// # Errors
    ///
    /// Refuses the request once it has waited [`MAX_WAIT`].
    pub(super) async fn take(&self) -> Result<OwnedMutexGuard<()>, ApiError> {
        within_max_wait(Arc::clone(&self.turn).lock_owned()).await
    }
}

/// What `waiting` comes to within [`MAX_WAIT`].
async fn within_max_wait<T>(waiting: impl Future<Output = T>) -> Result<T, ApiError> {
    tokio::time::timeout(MAX_WAIT, waiting)
        .await
        .map_err(|_| busy())
}

/// The refusal of a request that waited too long.
fn busy() -> ApiError {
    ApiError::new(
        Code::TemporarilyUnavailable,
        "the kernel instance is at work on other content; repeat the request after the seconds \
         Retry-After gives",
    )
    .with_retry_after(MAX_WAIT)
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use axum::http::{StatusCode, header};
    use axum::response::IntoResponse;
    use tokio::time::Instant;

    use super::*;

    /// kernel/content-repository#Room that does not come
    #[tokio::test(start_paused = true)]
    async fn a_request_waits_ten_seconds_for_room_or_its_turn_and_is_then_refused() {
        let turns = Turns::new(4);
        let room = turns.room_for(4).await.expect("there is room");
        let turn = turns.take().await.expect("the turn is free");
        let mut body = Body::from("four");

        let started = Instant::now();
        let refused = turns.room_for_body(&mut body, 4).await;
        assert_eq!(started.elapsed(), MAX_WAIT);
        let response = refused.expect_err("no room").into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::RETRY_AFTER], "10");
        let rest = to_bytes(body, 4).await.expect("the body ends");
        assert!(rest.is_empty(), "what the client still sends is read");
        assert!(turns.take().await.is_err());

        drop((room, turn));
        assert!(
            turns.room_for(4).await.is_ok(),
            "a wait given up holds none"
        );
        assert!(turns.take().await.is_ok());
    }
}
