//! `provatia-platform serve` run as a process of its own, as an operator
//! runs it, for a test that signals it or configures what an instance in
//! the test's process cannot, such as telemetry.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use provatia_platform::configuration;
use provatia_service_testing::{StandIn, http_client};
use reqwest::{StatusCode, Url};
use serde_json::Value;

use super::PlatformDatabase;

/// How long the process is given to answer once it starts, and to exit
/// once signalled.
const DEADLINE: Duration = Duration::from_secs(30);

/// A running `provatia-platform serve`, killed when dropped before it
/// exits, as when its test fails, whose log records are kept.
#[derive(Debug)]
pub(crate) struct Served {
    child: Child,
    url: Url,
    /// The lines of its standard output so far, its log records, and of
    /// its standard error.
    log: Arc<Mutex<Vec<String>>>,
}

impl Served {
    /// Runs the executable at `executable` with `serve` on `database`, as a
    /// client of the kernel at `kernel_url`, with `variables` besides, on a
    /// port of `127.0.0.1` the system chooses, once it answers readiness.
    pub(crate) async fn start(
        database: &PlatformDatabase,
        executable: &str,
        kernel_url: &str,
        variables: &[(&str, &str)],
    ) -> Self {
        let mut child = database
            .command(executable, kernel_url)
            .arg("serve")
            .env(configuration::LISTEN_ADDRESS, "127.0.0.1:0")
            .envs(variables.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the assessment platform starts");
        let log: Arc<Mutex<Vec<String>>> = Arc::default();
        keep_lines(
            child.stdout.take().expect("the standard output is piped"),
            &log,
        );
        // What the process writes to its standard error, such as why it
        // refuses to start, is kept beside its records.
        keep_lines(
            child.stderr.take().expect("the standard error is piped"),
            &log,
        );
        let Some(address) = listened_on(&log).await else {
            // `kill` fails only for a process that has already exited.
            let _ = child.kill();
            panic!("the assessment platform listens: {log:?}");
        };
        let served = Self {
            child,
            url: Url::parse(&format!("http://{address}")).expect("a URL"),
            log,
        };
        assert_eq!(
            served.readiness_once(StatusCode::OK).await,
            Some(StatusCode::OK),
            "the assessment platform answers: {:?}",
            served.log()
        );
        served
    }

    /// As [`Self::start`], exporting its metrics to `collector` every
    /// second.
    pub(crate) async fn exporting(
        database: &PlatformDatabase,
        executable: &str,
        kernel_url: &str,
        collector: &StandIn,
    ) -> Self {
        let endpoint = collector.url().as_str().trim_end_matches('/').to_owned();
        Self::start(
            database,
            executable,
            kernel_url,
            &[
                (configuration::OTLP_ENDPOINT, &endpoint),
                ("OTEL_METRIC_EXPORT_INTERVAL", "1000"),
            ],
        )
        .await
    }

    /// The process's base URL.
    pub(crate) fn url(&self) -> &Url {
        &self.url
    }

    /// The log records and the errors the process has written so far, one
    /// a line.
    pub(crate) fn log(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The first log record of which `is_sought` holds, waited for: that of a
    /// request may be written after its answer is read.
    pub(crate) async fn logged(&self, is_sought: impl Fn(&Value) -> bool) -> Value {
        let found = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let mut records = (self.log().into_iter())
                    .filter_map(|line| serde_json::from_str::<Value>(&line).ok());
                if let Some(record) = records.find(&is_sought) {
                    return record;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        });
        (found.await).unwrap_or_else(|_| panic!("the record is logged: {:?}", self.log()))
    }

    /// The status readiness answers with, once `expected` or after 30 s;
    /// `None` when the process does not answer.
    pub(crate) async fn readiness_once(&self, expected: StatusCode) -> Option<StatusCode> {
        readiness_once(&self.url, expected).await
    }

    /// Sends the process `SIGTERM`, as an orchestrator stopping it does.
    pub(crate) fn terminate(&self) {
        let sent = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(sent.success(), "the process is sent SIGTERM");
    }

    /// How the process exited, and when, once it does or after 30 s.
    pub(crate) async fn exited(&mut self) -> Option<(ExitStatus, Instant)> {
        let deadline = Instant::now() + DEADLINE;
        loop {
            if let Some(status) = self.child.try_wait().expect("the process is read") {
                return Some((status, Instant::now()));
            }
            if Instant::now() >= deadline {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            // `kill` and `wait` fail only for a process that has already
            // exited.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// The status readiness of the instance at `url` answers with, once
/// `expected` or after 30 s; `None` when the instance does not answer, as
/// before it accepts connections or once it accepts none.
pub(crate) async fn readiness_once(url: &Url, expected: StatusCode) -> Option<StatusCode> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        // An instance that does not accept the connection answers nothing.
        let status = http_client()
            .get(url.join("/health/ready").expect("a path"))
            .send()
            .await
            .ok()
            .map(|answer| answer.status());
        if status == Some(expected) || Instant::now() >= deadline {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The address that the process whose log records are `log` says it listens
/// on, once it does; `None` when it does not within 30 s, as when it exits
/// before.
async fn listened_on(log: &Mutex<Vec<String>>) -> Option<String> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        let lines = log.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let listening = lines
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|record| record["message"] == "listening");
        if let Some(record) = listening {
            let address = record["address"].as_str();
            return Some(address.expect("the record names the address").to_owned());
        }
        if Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Keeps each line `output` gives in `log`, on a thread of its own that
/// ends with the output.
fn keep_lines(output: impl Read + Send + 'static, log: &Arc<Mutex<Vec<String>>>) {
    let kept = Arc::clone(log);
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line);
        }
    });
}
