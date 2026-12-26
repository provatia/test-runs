//! How the requests of a load were answered.

use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

struct Sample {
    of: &'static str,
    status: u16,
    /// When it was answered, and how long after it was due.
    answered: Duration,
    took: Duration,
}

pub(crate) struct Report {
    begun: Instant,
    samples: Mutex<Vec<Sample>>,
    left_out: AtomicU64,
}

impl Report {
    pub(crate) fn new() -> Self {
        Self {
            begun: Instant::now(),
            samples: Mutex::default(),
            left_out: AtomicU64::new(0),
        }
    }

    pub(crate) const fn begun(&self) -> Instant {
        self.begun
    }

    /// Notes a request due at `due` that was answered now.
    pub(crate) fn record(&self, of: &'static str, status: u16, due: Instant) {
        let now = Instant::now();
        let (answered, took) = (now - self.begun, now.saturating_duration_since(due));
        let mut samples = self.samples.lock().expect("no holder panics");
        samples.push(Sample {
            of,
            status,
            answered,
            took,
        });
    }

    /// Notes a request that was due and not sent.
    pub(crate) fn leave_out(&self) {
        self.left_out.fetch_add(1, Ordering::Relaxed);
    }

    /// The report of what was answered after the first `warm` seconds.
    pub(crate) fn summary(&self, warm: f64, opened: u64) -> Value {
        let seconds = self.begun.elapsed().as_secs_f64();
        let samples = self.samples.lock().expect("no holder panics");
        let mut by_kind: BTreeMap<&str, Vec<&Sample>> = BTreeMap::new();
        for sample in samples
            .iter()
            .filter(|sample| sample.answered.as_secs_f64() >= warm)
        {
            by_kind.entry(sample.of).or_default().push(sample);
        }
        let answers: BTreeMap<&str, Value> = by_kind
            .into_iter()
            .map(|(kind, samples)| (kind, of_kind(&samples, seconds - warm)))
            .collect();
        json!({
            "seconds": rounded(seconds),
            "left_out": self.left_out.load(Ordering::Relaxed),
            "connections_opened": opened,
            "own_cpu_seconds": cpu_seconds(),
            "answers": answers,
        })
    }
}

fn of_kind(samples: &[&Sample], seconds: f64) -> Value {
    let mut statuses: BTreeMap<String, u64> = BTreeMap::new();
    let mut each_second: BTreeMap<u64, u64> = BTreeMap::new();
    let mut took = Vec::with_capacity(samples.len());
    let mut last = Duration::ZERO;
    for sample in samples {
        *statuses.entry(sample.status.to_string()).or_default() += 1;
        if (200..300).contains(&sample.status) {
            took.push(sample.took.as_secs_f64() * 1000.0);
            *each_second.entry(sample.answered.as_secs()).or_default() += 1;
            last = last.max(sample.answered);
        }
    }
    took.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let place = (took.len() as f64 * share).ceil() as usize;
        took.get(place.saturating_sub(1)).copied().map(rounded)
    };
    // The successes of each tenth of the time, which show a rate that falls.
    let highest = each_second.keys().last().copied().unwrap_or(0);
    let width = highest / 20 + 1;
    let mut course: BTreeMap<u64, u64> = BTreeMap::new();
    for (second, count) in each_second {
        *course.entry(second / width * width).or_default() += count;
    }
    json!({
        "statuses": statuses,
        "a_second": rounded(took.len() as f64 / seconds),
        "median_ms": at(0.5), "p90_ms": at(0.9), "p99_ms": at(0.99), "p999_ms": at(0.999),
        "most_ms": at(1.0),
        "last_success_s": rounded(last.as_secs_f64()),
        "course": { "seconds_each": width, "successes": course.into_values().collect::<Vec<_>>() },
    })
}

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// The CPU time this process has used, on Linux.
fn cpu_seconds() -> Option<f64> {
    let read = fs::read_to_string("/proc/self/stat").ok()?;
    let fields: Vec<&str> = read[read.rfind(')')? + 2..].split(' ').collect();
    let ticks: f64 = fields[11].parse::<f64>().ok()? + fields[12].parse::<f64>().ok()?;
    Some(ticks / 100.0)
}
