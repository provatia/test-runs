//! The command-line `main` of a binary: it reads the configuration, starts
//! the async runtime, and runs the command given.

use std::error::Error;
use std::fmt;
use std::io::BufRead;
use std::process::ExitCode;

use crate::configuration::Configured;
use crate::log;

/// The exit status of a command refused before it did anything, for its
/// configuration or with a [`RefusalError`].
const REFUSED: u8 = 2;

/// A command's refusal of what it was given or finds once started, such as
/// an identifier of nothing or a database it may not serve, having changed
/// nothing. [`run_command`] exits with status 2 for it, as for a
/// configuration refused: one of the two must change before the command can
/// succeed, and running it again as it is fails again.
#[derive(Debug)]
pub struct RefusalError(Box<dyn Error + Send + Sync>);

impl RefusalError {
    /// The refusal for `cause`, whose message the command writes.
    pub fn new(cause: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self(cause.into())
    }
}

impl fmt::Display for RefusalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Error for RefusalError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.source()
    }
}

/// `error` as a command returns it: a [`RefusalError`] where `refuses` says
/// that it is one.
pub fn refused_if<E>(refuses: impl FnOnce(&E) -> bool, error: E) -> Box<dyn Error>
where
    E: Error + Send + Sync + 'static,
{
    if refuses(&error) {
        RefusalError::new(error).into()
    } else {
        error.into()
    }
}

/// Runs `command` as the binary `program`, with the configuration it takes,
/// read from the environment, on a multi-threaded runtime. A failure is
/// written to standard error after the program's name, and the exit status is
/// 2 for a configuration refused or a [`RefusalError`], 1 for a runtime that
/// cannot start or a command that fails otherwise, and 0 otherwise.
pub fn run_command<C, F>(program: &str, command: impl FnOnce(C) -> F) -> ExitCode
where
    C: Configured,
    F: Future<Output = Result<(), Box<dyn Error>>>,
{
    let configuration = match C::from_environment() {
        Ok(configuration) => configuration,
        Err(error) => {
            eprintln!("{program}: configuration: {}", log::chain(&error));
            return ExitCode::from(REFUSED);
        }
    };
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{program}: cannot start the async runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    let ended = runtime.block_on(command(configuration));
    // Dropped, the runtime would wait for its threads, one of which may ask a
    // server that does not answer for the address of a name.
    runtime.shutdown_background();
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{program}: {}", log::chain(&*error));
            if error.is::<RefusalError>() {
                ExitCode::from(REFUSED)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

/// What `parse` makes of the first line of standard input, trimmed, where a
/// secret given to a command enters neither the shell's history nor the
/// process list.
///
/// # Errors
///
/// Returns why standard input cannot be read, or a refusal: `missing` when
/// the line is empty, and the error of `parse` when it takes it for none.
pub fn read_secret_line<T, E>(
    missing: &'static str,
    parse: impl FnOnce(String) -> Result<T, E>,
) -> Result<T, Box<dyn Error>>
where
    E: Error + Send + Sync + 'static,
{
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|error| format!("cannot read standard input: {}", log::chain(&error)))?;
    match line.trim() {
        "" => Err(RefusalError::new(missing).into()),
        secret => Ok(parse(secret.to_owned()).map_err(RefusalError::new)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::mpsc;
    use std::time::Duration;

    use tokio::sync::oneshot;

    use crate::configuration::{ConfigurationError, Variables};

    /// The configuration of a command that takes none.
    struct Unconfigured;

    impl Configured for Unconfigured {
        const PREFIX: &'static str = "PROVATIA_SERVICE_TEST";

        fn from_variables(_: &Variables) -> Result<Self, ConfigurationError> {
            Ok(Self)
        }
    }

    #[test]
    fn a_command_that_has_ended_does_not_wait_for_a_thread_that_works_on() {
        let (end, ended) = mpsc::channel::<()>();
        let exit = run_command("provatia-service", async |_: Unconfigured| {
            let (at_work, works) = oneshot::channel();
            tokio::task::spawn_blocking(move || {
                at_work.send(()).expect("the command waits");
                let _ = ended.recv_timeout(Duration::from_secs(30));
            });
            Ok(works.await?)
        });
        assert_eq!(exit, ExitCode::SUCCESS);
        assert!(end.send(()).is_ok(), "it has waited until the thread ended");
    }
}
