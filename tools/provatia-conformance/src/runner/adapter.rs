//! The runner's side of the adapter protocol of `conformance/README.md`: one
//! JSON object per line, one answer per request.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Result;

/// How long the runner waits for the answer to one request before it ends
/// the run, so that an adapter that hangs cannot stall it; Provatia's
/// adapter answers in milliseconds.
pub(crate) const DEADLINE: Duration = Duration::from_secs(30);

/// How often the runner checks whether an adapter whose input it closed has
/// exited.
const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The maximum length of an answer the runner reads, in bytes: an answer
/// reports one session of a fixture, a few kilobytes, so a longer line is no
/// answer.
const MAX_ANSWER_BYTES: u64 = 1 << 20;

/// An implementation's adapter, as the runner talks to it.
pub(crate) trait Adapter {
    /// Sends one request and returns the answer. An error means the adapter
    /// can no longer be talked to, which ends the run.
    fn exchange(&mut self, request: &Value) -> Result<Value>;
}

/// An adapter's answer to one request.
pub(super) enum Answer {
    Report {
        report: Value,
        rejected: bool,
    },
    /// The implementation rejected the session's creation; no session
    /// exists, so nothing is reported.
    Rejected,
    Pending(String),
    Error(String),
}

impl Answer {
    pub(super) fn read(answer: Value) -> Result<Self, String> {
        let Value::Object(mut members) = answer else {
            return Err(format!(
                "the adapter answered with {answer}, which is not an object"
            ));
        };
        if let Some(reason) = members.remove("pending") {
            return Ok(Answer::Pending(one_line(reason)?));
        }
        if let Some(message) = members.remove("error") {
            return Ok(Answer::Error(one_line(message)?));
        }
        let rejected = match members.remove("rejected") {
            None => false,
            Some(Value::Bool(rejected)) => rejected,
            Some(other) => {
                return Err(format!(
                    "the adapter's answer has rejected {other}, which is not a boolean"
                ));
            }
        };
        match members.remove("report") {
            Some(report) => Ok(Answer::Report { report, rejected }),
            None if rejected => Ok(Answer::Rejected),
            None => Err(
                "the adapter's answer has none of report, rejected, pending, and error".to_owned(),
            ),
        }
    }
}

/// An adapter running as a child process, talking over its standard input
/// and output. Its standard error is passed through.
pub(crate) struct Process {
    child: Child,
    input: Option<ChildStdin>,
    /// The lines of the adapter's output, read on a thread of their own so
    /// that waiting for one can end at the deadline. An empty line is the
    /// end of the output.
    lines: Receiver<io::Result<String>>,
    deadline: Duration,
}

impl Process {
    /// Starts `command`, whose first element is the program and the rest its
    /// arguments, to answer each request within `deadline`.
    pub(crate) fn spawn(command: &[String], deadline: Duration) -> Result<Self> {
        let (program, arguments) = command.split_first().ok_or("no adapter command given")?;
        let mut child = Command::new(program)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot start adapter {program}: {error}"))?;
        let input = child.stdin.take().ok_or("adapter has no standard input")?;
        let output = child
            .stdout
            .take()
            .ok_or("adapter has no standard output")?;
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut line = String::new();
                let read = (&mut output)
                    .take(MAX_ANSWER_BYTES)
                    .read_line(&mut line)
                    .and_then(|length| {
                        if line.ends_with('\n')
                            || u64::try_from(length).ok() != Some(MAX_ANSWER_BYTES)
                        {
                            Ok(length)
                        } else {
                            Err(io::Error::other(format!(
                                "the adapter's answer exceeds {MAX_ANSWER_BYTES} bytes"
                            )))
                        }
                    });
                let ended = !matches!(read, Ok(length) if length > 0);
                if sender.send(read.map(|_| line)).is_err() || ended {
                    return;
                }
            }
        });
        Ok(Self {
            child,
            input: Some(input),
            lines,
            deadline,
        })
    }
}

impl Adapter for Process {
    fn exchange(&mut self, request: &Value) -> Result<Value> {
        let input = self.input.as_mut().ok_or("adapter input is closed")?;
        writeln!(input, "{request}")?;
        input.flush()?;
        let line = match self.lines.recv_timeout(self.deadline) {
            Ok(line) => line?,
            Err(RecvTimeoutError::Timeout) => {
                // A hung adapter would keep `Drop` waiting for it to exit.
                self.child.kill()?;
                return Err(format!(
                    "the adapter did not answer within {} ms",
                    self.deadline.as_millis()
                )
                .into());
            }
            Err(RecvTimeoutError::Disconnected) => String::new(),
        };
        if line.is_empty() {
            return Err("the adapter closed its output before answering".into());
        }
        serde_json::from_str(&line).map_err(|error| {
            format!("the adapter answered with invalid JSON ({error}): {line}").into()
        })
    }
}

impl Drop for Process {
    /// Closes the adapter's input, which ends the protocol, and waits for it
    /// to exit; an adapter still running at the deadline is killed.
    fn drop(&mut self) {
        drop(self.input.take());
        let closed = Instant::now();
        // The adapter's exit status carries nothing the run reports, and an
        // adapter whose status cannot be read is killed below.
        while let Ok(None) = self.child.try_wait() {
            if closed.elapsed() >= self.deadline {
                break;
            }
            thread::sleep(EXIT_POLL_INTERVAL);
        }
        // Killing an adapter that has exited fails, and waiting then
        // returns its status at once; neither carries anything the run
        // reports.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The text of a reason or message an adapter gives, which the report
/// writes on the line of its fixture, so that a control character, which
/// could start another line, is a protocol error.
fn one_line(value: Value) -> Result<String, String> {
    let text = match value {
        Value::String(text) => text,
        other => other.to_string(),
    };
    if text.contains(char::is_control) {
        return Err(format!(
            "the adapter's reason {text:?} holds a control character, which its line of the report cannot"
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// An adapter running `script` in a shell, answering within `deadline`.
    fn shell(script: &str, deadline: Duration) -> Process {
        Process::spawn(
            &["sh".to_owned(), "-c".to_owned(), script.to_owned()],
            deadline,
        )
        .expect("the shell starts")
    }

    #[test]
    fn each_request_gets_the_next_line() {
        let mut adapter = shell(
            r#"while IFS= read -r line; do printf '{"echo":%s}\n' "$line"; done"#,
            DEADLINE,
        );
        assert_eq!(
            adapter
                .exchange(&json!({ "a": 1 }))
                .expect("the adapter answers"),
            json!({ "echo": { "a": 1 } })
        );
        assert_eq!(
            adapter.exchange(&json!([2])).expect("the adapter answers"),
            json!({ "echo": [2] })
        );
    }

    #[test]
    fn an_adapter_that_exits_ends_the_run() {
        let mut adapter = shell("read -r line", DEADLINE);
        assert_eq!(
            adapter
                .exchange(&json!({}))
                .expect_err("the exchange fails")
                .to_string(),
            "the adapter closed its output before answering"
        );
    }

    #[test]
    fn an_adapter_that_does_not_answer_in_time_ends_the_run() {
        let mut adapter = shell("read -r line; exec sleep 60", Duration::from_millis(200));
        assert_eq!(
            adapter
                .exchange(&json!({}))
                .expect_err("the exchange fails")
                .to_string(),
            "the adapter did not answer within 200 ms"
        );
    }

    #[test]
    fn an_adapter_that_does_not_exit_at_the_end_of_its_input_is_killed() {
        let adapter = shell("while :; do sleep 1; done", Duration::from_millis(200));
        let (sender, stopped) = mpsc::channel();
        thread::spawn(move || {
            drop(adapter);
            // The receiver is gone only once the test has failed.
            let _ = sender.send(());
        });
        stopped
            .recv_timeout(Duration::from_secs(10))
            .expect("the adapter is stopped at its deadline");
    }

    #[test]
    fn invalid_json_is_an_error() {
        let mut adapter = shell("read -r line; echo not-json", DEADLINE);
        let message = adapter
            .exchange(&json!({}))
            .expect_err("the exchange fails")
            .to_string();
        assert!(
            message.starts_with("the adapter answered with invalid JSON (")
                && message.ends_with("): not-json\n"),
            "{message}"
        );
    }

    #[test]
    fn an_answer_longer_than_the_limit_ends_the_run() {
        let mut adapter = shell(
            "read -r line; head -c 1048577 /dev/zero | tr '\\0' 'a'",
            DEADLINE,
        );
        assert_eq!(
            adapter
                .exchange(&json!({}))
                .expect_err("the exchange fails")
                .to_string(),
            "the adapter's answer exceeds 1048576 bytes"
        );
    }
}
