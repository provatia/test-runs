use tokio::task::JoinHandle;

/// The longest wait before queued work that keeps failing is tried again, in
/// every service, so that one alarm serves them all (`docs/operating.md`,
/// "What to watch"). Work goes on at most this long after the cause of its
/// failures ends, while a row that always fails is processed 15 times an
/// hour. Chosen, not measured.
pub const LONGEST_RETRY_WAIT: time::Duration = time::Duration::minutes(4);

/// A task that goes on beside the requests, until this is dropped.
///
/// What a task does in the database is given to
/// [`unless_server_gone`](crate::transactions::unless_server_gone), since
/// nothing else ends its wait for a server that is gone. The work of a
/// request that must go on without it is
/// [`uninterrupted`](crate::transactions::uninterrupted) instead.
#[derive(Debug)]
#[must_use = "the task stops when this is dropped"]
pub struct Background(JoinHandle<()>);

impl Background {
    /// Starts `work`.
    pub fn start(work: impl Future<Output = ()> + Send + 'static) -> Self {
        Self(tokio::spawn(work))
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use tokio::sync::oneshot;
    use tokio::time::timeout;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_task_stops_once_its_owner_is_dropped() {
        let (held_by_the_task, stopped) = oneshot::channel::<()>();
        let task = Background::start(async move {
            let _held = held_by_the_task;
            pending::<()>().await;
        });
        drop(task);
        let stopped = timeout(Duration::from_secs(1), stopped).await;
        assert!(stopped.is_ok(), "the task goes on without its owner");
    }
}
