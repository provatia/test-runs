//! What the kernel's logs, metrics, and traces may not hold
//! (`specs/kernel/operations` "Logs and telemetry contents"): the clients of
//! the tests register each such text they send to a kernel or receive from it,
//! under the installation the kernel serves, and each `provatia-kernel serve`
//! process of the installation is scanned for all of them when it stops.
//!
//! A kernel served in the test's own process writes its log to the test
//! binary's standard output, which every test shares, so only processes are
//! scanned; what is sent to an in-process kernel of an installation is
//! still registered, and the installation's processes are scanned for it.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use reqwest::Url;
use serde_json::Value;

/// The members of a JSON body whose text values a record may not hold: a
/// candidate identifier, a PNP document, a candidate's comment, CAT engine
/// credentials, an API credential's secret, a candidate session token, and
/// an item's markup, a content body as the candidate is shown it.
const SENSITIVE_MEMBERS: [&str; 8] = [
    "candidate",
    "pnp_document",
    "comment",
    "client_id",
    "client_secret",
    "secret",
    "token",
    "markup",
];

/// The members of a JSON body every text value under which is a
/// candidate's response or the state of a portable custom interaction.
const RESPONSE_MEMBERS: [&str; 2] = ["responses", "states"];

/// The fewest characters of a value a client chose freely, such as a
/// response, that is registered: a shorter one, such as `A`, can appear in
/// a record, or in the bytes of an export, by chance.
const MIN_FREE_TEXT: usize = 6;

/// The start of the path of an asset URL, whose next segment is a grant.
const ASSET_PATH: &str = "/v1/assets/";

/// The texts registered for each installation, by the address, host and
/// port, of each kernel that serves it.
static REGISTERED: LazyLock<Mutex<HashMap<String, Texts>>> = LazyLock::new(Mutex::default);

/// The texts registered for one installation.
pub(crate) type Texts = Arc<Mutex<BTreeSet<String>>>;

/// The texts registered for an installation, which each kernel serving it
/// is scanned for. The kernels' addresses are forgotten when it is
/// dropped.
#[derive(Default)]
pub(crate) struct Sensitive {
    texts: Texts,
    addresses: Mutex<Vec<String>>,
}

impl Sensitive {
    /// Registers the texts sent to or received from the kernel at `url` as
    /// texts of this installation.
    pub(crate) fn serve(&self, url: &Url) {
        let address = address(url);
        lock(&REGISTERED).insert(address.clone(), Arc::clone(&self.texts));
        lock(&self.addresses).push(address);
    }

    /// The registered texts.
    pub(crate) fn texts(&self) -> Texts {
        Arc::clone(&self.texts)
    }
}

impl Drop for Sensitive {
    fn drop(&mut self) {
        let mut registered = lock(&REGISTERED);
        for address in lock(&self.addresses).iter() {
            // A port this installation's kernel left may since serve another
            // installation's kernel, whose texts stay registered.
            if registered
                .get(address)
                .is_some_and(|texts| Arc::ptr_eq(texts, &self.texts))
            {
                registered.remove(address);
            }
        }
    }
}

/// Registers `text` for the installation the kernel at `url` serves, if one
/// is scanned.
pub(crate) fn register(url: &Url, text: &str) {
    let texts = lock(&REGISTERED).get(&address(url)).cloned();
    if let Some(texts) = texts {
        lock(&texts).insert(text.to_owned());
    }
}

/// Registers the sensitive texts of `body`, sent to or received from the
/// kernel at `url`: in JSON, the values of [`SENSITIVE_MEMBERS`] and those
/// under [`RESPONSE_MEMBERS`]; otherwise, the body itself when it is text,
/// as a QTI document, a candidate's file, or a PNP document is. In either,
/// the grant of each asset URL it holds.
pub(crate) fn register_body(url: &Url, body: &[u8]) {
    let Ok(text) = std::str::from_utf8(body) else {
        return;
    };
    match serde_json::from_str::<Value>(text) {
        Ok(json) => register_members(url, &json, false),
        Err(_) => register_free_text(url, text),
    }
    for occurrence in text.split(ASSET_PATH).skip(1) {
        let grant: String = occurrence
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || "-_.".contains(*character))
            .collect();
        if !grant.is_empty() {
            register(url, &format!("{ASSET_PATH}{grant}"));
        }
    }
}

/// Each text of `texts` that a record of `records`, a line of a log or the
/// body of an export, holds.
pub(crate) fn disclosed(texts: &Texts, records: &[&[u8]]) -> Vec<String> {
    // An export is protobuf, whose strings are stored as UTF-8: a lossy
    // reading keeps each of them whole.
    let records: Vec<String> = records
        .iter()
        .map(|record| String::from_utf8_lossy(record).into_owned())
        .collect();
    lock(texts)
        .iter()
        .filter(|text| records.iter().any(|record| record.contains(text.as_str())))
        .cloned()
        .collect()
}

/// The host and port of `url`, which name the kernel serving it.
fn address(url: &Url) -> String {
    format!(
        "{}:{}",
        url.host_str().unwrap_or_default(),
        url.port_or_known_default().unwrap_or_default()
    )
}

/// Registers the sensitive texts of `json`, every text in it when
/// `response` holds, as under a member of [`RESPONSE_MEMBERS`].
fn register_members(url: &Url, json: &Value, response: bool) {
    match json {
        Value::String(text) if response => register_free_text(url, text),
        Value::Object(members) => {
            for (name, value) in members {
                match value {
                    Value::String(text) if SENSITIVE_MEMBERS.contains(&name.as_str()) => {
                        register_free_text(url, text);
                    }
                    _ => register_members(
                        url,
                        value,
                        response || RESPONSE_MEMBERS.contains(&name.as_str()),
                    ),
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                register_members(url, value, response);
            }
        }
        _ => {}
    }
}

/// Registers `text` unless it is shorter than [`MIN_FREE_TEXT`].
fn register_free_text(url: &Url, text: &str) {
    if text.chars().count() >= MIN_FREE_TEXT {
        register(url, text);
    }
}

/// The value `mutex` guards, which a test that panicked while holding it
/// left whole, since each change is one insertion or removal.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
