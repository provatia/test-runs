//! Child processes of tests, each with a total timeout.

use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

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

/// Tells `service`, the `serve` of a service, to stop by `SIGTERM` while it
/// starts: the database whose URL it reads from the variable `database_url`
/// takes its connection, and never answers.
///
/// # Panics
///
/// Panics if the service has not ended 5 s later, which is before it gives
/// the database up, ends with another status than 0, or logs anything but
/// that it stopped.
pub fn stops_while_it_starts(service: &mut Command, database_url: &str) {
    let database = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let address = database.local_addr().expect("its address");
    let url = format!("postgres://provatia@{address}/provatia?sslmode=disable");
    let mut service = service
        .env(database_url, url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the service starts");
    let stdout = read_in_background(service.stdout.take());
    let stderr = read_in_background(service.stderr.take());
    database
        .set_nonblocking(true)
        .expect("a port that is asked and not awaited");
    let deadline = Instant::now() + TOTAL_TIMEOUT;
    let _unanswered = loop {
        if let Ok(connection) = database.accept() {
            break connection;
        }
        let runs = matches!(service.try_wait(), Ok(None));
        assert!(runs && Instant::now() < deadline, "it asks no database");
        thread::sleep(EXIT_CHECK_INTERVAL);
    };
    let process = service.id().to_string();
    let kill = output(Command::new("kill").args(["-TERM", &process])).expect("kill runs");
    assert!(kill.status.success(), "the service is sent SIGTERM");

    let status = wait(&mut service, Duration::from_secs(5)).expect("it stops at once");
    let stderr = joined(stderr).expect("its errors are read");
    assert!(
        status.success(),
        "{status}: {}",
        String::from_utf8_lossy(&stderr)
    );
    let records = joined(stdout).expect("its log is read");
    let messages: Vec<Value> = serde_json::Deserializer::from_slice(&records)
        .into_iter::<Value>()
        .map(|record| record.expect("a record is JSON")["message"].clone())
        .collect();
    assert_eq!(messages, ["stopped"]);
}

/// [`output_with_input`], killing the command once it has run for `timeout`.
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
