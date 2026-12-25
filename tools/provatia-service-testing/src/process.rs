//! Child processes of tests, each with a total timeout.

use std::io::{self, Read, Write};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::TOTAL_TIMEOUT;

/// How often [`run`] checks whether its child has exited: the standard
/// library offers no wait with a deadline.
const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// Runs `command` as [`Command::output`] does, with no standard input and
/// its standard output and error captured, and kills it once it has run for
/// [`TOTAL_TIMEOUT`].
///
/// # Errors
///
/// Returns why the command cannot start or its output cannot be read, or an
/// error of kind [`io::ErrorKind::TimedOut`] for a command that was killed.
pub fn output(command: &mut Command) -> io::Result<Output> {
    run(command, Vec::new(), TOTAL_TIMEOUT)
}

/// [`output`], with `input` written to the command's standard input, which
/// is then closed.
///
/// # Errors
///
/// As [`output`], and why `input` cannot be written.
pub fn output_with_input(command: &mut Command, input: Vec<u8>) -> io::Result<Output> {
    run(command, input, TOTAL_TIMEOUT)
}

/// [`output`], killing the command once it has run for `timeout` in place
/// of [`TOTAL_TIMEOUT`], for a command such as a build, which takes minutes.
///
/// # Errors
///
/// As [`output`].
pub fn output_within(command: &mut Command, timeout: Duration) -> io::Result<Output> {
    run(command, Vec::new(), timeout)
}

/// Runs `command` as [`Command::output`] does, with `input` written to its
/// standard input, which is then closed, and its standard output and error
/// captured, and kills it once it has run for `timeout`.
///
/// # Errors
///
/// Returns why the command cannot start, its input cannot be written, or its
/// output cannot be read, or an error of kind [`io::ErrorKind::TimedOut`]
/// for a command that was killed.
fn run(command: &mut Command, input: Vec<u8>, timeout: Duration) -> io::Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    // Written on a thread of its own, so that a child that reads no input
    // cannot hold the deadline off. A child that exits before reading its
    // input closes the pipe, which is its behaviour and no failure to run
    // it.
    let written = thread::spawn(
        move || match stdin.map(|mut stdin| stdin.write_all(&input)) {
            Some(Err(error)) if error.kind() != io::ErrorKind::BrokenPipe => Err(error),
            _ => Ok(()),
        },
    );
    let stdout = read_in_background(child.stdout.take());
    let stderr = read_in_background(child.stderr.take());
    let status = wait(&mut child, timeout)?;
    joined(written)?;
    Ok(Output {
        status,
        stdout: joined(stdout)?,
        stderr: joined(stderr)?,
    })
}

/// Waits for `child` to exit, killing it past `timeout`.
fn wait(child: &mut Child, timeout: Duration) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("the command ran for longer than {timeout:?} and was killed"),
            ));
        }
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}

/// Reads `pipe` to its end on a thread of its own, so that a child writing
/// more than a pipe holds never waits for its reader.
fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut read = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut read)?;
        }
        Ok(read)
    })
}

/// What the thread `thread`, which reads or writes a pipe, returned.
fn joined<T>(thread: JoinHandle<io::Result<T>>) -> io::Result<T> {
    // A panicking thread has already printed its message, and its payload
    // holds nothing more.
    thread
        .join()
        .map_err(|_| io::Error::other("the thread of a command's pipe panicked"))?
}
