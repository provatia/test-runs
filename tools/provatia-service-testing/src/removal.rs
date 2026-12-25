//! Removing what a test created, such as its database, when the value that
//! owns it is dropped.

use std::error::Error;

use provatia_service::log;

/// Runs `remove`, which removes `what`, to its end on a thread and a runtime
/// of its own, since the runtime of a test whose value is dropped may be
/// ending. A drop cannot fail its test, so a failure is reported on the
/// standard error, with its chain of causes, and what was not removed stays
/// until it is removed by hand.
pub fn remove_on_drop<F>(what: &str, remove: impl FnOnce() -> F + Send + 'static)
where
    F: Future<Output = Result<(), Box<dyn Error + Send + Sync>>>,
{
    let removed = std::thread::spawn(move || -> Result<(), Box<dyn Error + Send + Sync>> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(remove())
    })
    .join();
    match removed {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("{what} was not removed: {}", log::chain(&*error)),
        // A panicking thread has already printed its message, and its
        // payload holds nothing more.
        Err(_) => eprintln!("{what} was not removed: the thread removing it panicked"),
    }
}
