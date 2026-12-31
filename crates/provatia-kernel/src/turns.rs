//! The turns by which an instance works on one package at a time, and on one
//! document sent alone or described, and the room it has for the bodies of
//! those that wait, for the files and assets that arrive, for the files it
//! sends CAT engines, and for the tests it reads, so that each takes a stated
//! memory however many requests carry or need it. A request that waits too long
//! for either is refused, since its client may have left it waiting.

use std::sync::Arc;
use std::time::Duration;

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
    /// The bytes the instance holds at once, waiting or worked on.
    room: Arc<Semaphore>,
}

impl Turns {
    /// Turns whose work holds at most `max_held_bytes`.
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
        self.room_within(MAX_WAIT, length).await
    }

    /// [`Turns::room_for`], where the request may wait `max_wait`.
    ///
    /// # Errors
    ///
    /// Refuses the request once it has waited `max_wait`.
    pub(crate) async fn room_within(
        &self,
        max_wait: Duration,
        length: usize,
    ) -> Result<OwnedSemaphorePermit, ApiError> {
        // A length is at most 256 MiB, which u32 holds.
        let permits = u32::try_from(length).unwrap_or(u32::MAX);
        let room = Arc::clone(&self.room).acquire_many_owned(permits);
        // The semaphore is never closed.
        within(max_wait, room).await?.map_err(|_| busy())
    }

    /// [`Turns::room_for`], one at a time of those that ask so, the others
    /// waiting for their turn to: whoever asks for room alone waits behind one
    /// of them at most.
    ///
    /// # Errors
    ///
    /// Refuses the request once it has waited [`MAX_WAIT`] in all.
    pub(crate) async fn room_in_turn(
        &self,
        length: usize,
    ) -> Result<OwnedSemaphorePermit, ApiError> {
        within(MAX_WAIT, async {
            let _turn = self.turn.lock().await;
            self.room_for(length).await
        })
        .await?
    }

    /// The turn, which the work keeps until it has ended.
    ///
    /// # Errors
    ///
    /// Refuses the request once it has waited [`MAX_WAIT`].
    pub(crate) async fn take(&self) -> Result<OwnedMutexGuard<()>, ApiError> {
        within(MAX_WAIT, Arc::clone(&self.turn).lock_owned()).await
    }
}

/// What `waiting` comes to within `max_wait`.
async fn within<T>(max_wait: Duration, waiting: impl Future<Output = T>) -> Result<T, ApiError> {
    tokio::time::timeout(max_wait, waiting)
        .await
        .map_err(|_| busy())
}

/// The refusal of a request that waited too long.
fn busy() -> ApiError {
    ApiError::new(
        Code::TemporarilyUnavailable,
        "the kernel instance is at work on what others sent; repeat the request after the seconds \
         Retry-After gives",
    )
    .with_retry_after(MAX_WAIT)
}

#[cfg(test)]
mod tests {
    use axum::http::{StatusCode, header};
    use axum::response::IntoResponse;
    use tokio::time::Instant;

    use super::*;

    /// kernel/candidate-session#File that finds no room
    #[tokio::test(start_paused = true)]
    async fn a_request_that_may_wait_longer_for_room_does() {
        let turns = Turns::new(4);
        let _held = turns.room_for(4).await.expect("there is room");
        let may_wait = Duration::from_secs(25);

        let started = Instant::now();
        let refused = turns.room_within(may_wait, 1).await.expect_err("no room");
        assert_eq!(started.elapsed(), may_wait);
        let response = refused.into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::RETRY_AFTER], "10");
    }

    /// kernel/content-repository#Room that does not come
    /// kernel/results#Rescoring that finds no room
    #[tokio::test(start_paused = true)]
    async fn a_request_waits_ten_seconds_for_room_or_its_turn_and_is_then_refused() {
        let turns = Turns::new(4);
        let room = turns.room_for(4).await.expect("there is room");
        let turn = turns.take().await.expect("the turn is free");

        let started = Instant::now();
        let refused = turns.room_for(4).await.expect_err("no room");
        assert_eq!(started.elapsed(), MAX_WAIT);
        assert!(refused.may_pass(), "a background worker tries again");
        let response = refused.into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::RETRY_AFTER], "10");
        assert!(turns.take().await.is_err());

        drop((room, turn));
        assert!(
            turns.room_for(4).await.is_ok(),
            "a wait given up holds none"
        );
        assert!(turns.take().await.is_ok());
    }
}
