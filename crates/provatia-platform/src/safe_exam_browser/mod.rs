//! Examinations taken in Safe Exam Browser: the configuration the
//! assessment platform writes and serves for each, and the check of each
//! request of its entries (`specs/platform/safe-exam-browser`).

pub(crate) mod configuration;
pub(crate) mod endpoints;
pub(crate) mod quit_passwords;

use std::convert::Infallible;

use axum::extract::{FromRef, FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Uri};
use provatia_api::InvalidField;
use provatia_api::safe_exam_browser::{MAX_BROWSER_EXAM_KEYS, key};
use provatia_authoring::QuestionKind;
use provatia_kernel_client::ContentDescription;
use provatia_qti::InteractionKind;
use serde_json::Value;

use self::configuration::{Configuration, Needs};
use crate::examinations::{DeviceCheck, Examination};
use crate::state::{ApiState, PublicUrl};

/// What a request carries of the hashes of Safe Exam Browser: its headers,
/// and the address it was made for.
#[derive(Debug)]
pub(crate) struct Hashes {
    headers: HeaderMap,
    uri: Uri,
}

impl Hashes {
    /// Whether the request carries the hashes of the keys of `examination`,
    /// published (`specs/kernel/safe-exam-browser` "Hashes of Safe Exam
    /// Browser").
    pub(crate) fn verified(&self, examination: &Examination) -> bool {
        examination.config_key.as_ref().is_some_and(|config_key| {
            provatia_api::safe_exam_browser::verified(
                &self.headers,
                &self.uri,
                config_key,
                &examination.settings.browser_exam_keys,
            )
        })
    }

    /// What the request of `parts` carries.
    pub(crate) fn of(parts: &Parts) -> Self {
        // The router of `/v1` sees the path without its prefix.
        let uri = parts
            .extensions
            .get::<OriginalUri>()
            .map_or(&parts.uri, |original| &original.0);
        Self {
            headers: parts.headers.clone(),
            uri: uri.clone(),
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Hashes {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        std::future::ready(Ok(Self::of(parts)))
    }
}

/// The configuration of `examination`, whose test `described` describes,
/// for the candidate interface and the kernel of `state`, which is quit with
/// `quit_password`. It allows the microphone where the device check records
/// the candidate's voice or the test records a spoken answer, and files where
/// the test asks for one.
pub(crate) fn configuration_of(
    state: &ApiState,
    examination: &Examination,
    described: &ContentDescription,
    quit_password: &str,
) -> Configuration {
    let candidate_interface = PublicUrl::from_ref(state).candidate_interface();
    let interactions = &described.interactions;
    let upload = InteractionKind::Upload.token();
    Configuration::new(
        examination.id,
        (&candidate_interface, state.kernel.url().as_url()),
        quit_password,
        Needs {
            microphone: examination.settings.device_check == DeviceCheck::SoundAndMicrophone
                || QuestionKind::of_content(interactions).contains(&QuestionKind::Spoken),
            files: interactions.iter().any(|interaction| interaction == upload),
        },
    )
}

/// Whether a request to create an examination asks for Safe Exam Browser,
/// `false` when it does not say, and the Browser Exam Keys it lists, which
/// [`browser_exam_keys`] then checks.
pub(crate) fn read<E: From<provatia_api::RequestError>>(
    members: &mut provatia_api::Members<E>,
) -> (bool, Vec<String>) {
    let required = members
        .optional("safe_exam_browser", provatia_api::member::boolean)
        .unwrap_or(false);
    let keys = members
        .optional("browser_exam_keys", listed_keys)
        .unwrap_or_default();
    (required, keys)
}

/// Reads a member that must be an array of at most 20 strings, the Browser
/// Exam Keys a request lists, which [`browser_exam_keys`] then checks.
///
/// # Errors
///
/// Returns why the member is refused.
pub(crate) fn listed_keys(value: &Value) -> Result<Vec<String>, String> {
    value
        .as_array()
        .filter(|keys| keys.len() <= MAX_BROWSER_EXAM_KEYS)
        .and_then(|keys| {
            keys.iter()
                .map(|key| key.as_str().map(str::to_owned))
                .collect()
        })
        .ok_or_else(|| format!("must be an array of at most {MAX_BROWSER_EXAM_KEYS} strings"))
}

/// The Browser Exam Keys `listed`, in lower-case hexadecimal.
///
/// # Errors
///
/// Names each key that is not 64 hexadecimal digits, as
/// `/browser_exam_keys/0`.
pub(crate) fn browser_exam_keys(listed: &[String]) -> Result<Vec<String>, Vec<InvalidField>> {
    let mut faults = Vec::new();
    let keys = listed
        .iter()
        .enumerate()
        .filter_map(|(index, listed)| {
            let read = key(listed);
            if read.is_none() {
                faults.push(InvalidField::new(
                    format!("/browser_exam_keys/{index}"),
                    "must be 64 hexadecimal digits",
                ));
            }
            read
        })
        .collect();
    if faults.is_empty() {
        Ok(keys)
    } else {
        Err(faults)
    }
}
