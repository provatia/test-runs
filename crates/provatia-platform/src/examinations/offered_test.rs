//! The test an examination offers, as the kernel names it, its description,
//! the numbers of its questions, and the version of it that scores the
//! examination.

use std::sync::Arc;
use std::time::Duration;

use provatia_api::InvalidField;
use provatia_kernel_client::{Client, ContentDescription, ProblemCode, RequestError, TestId};
use provatia_service::transactions::uninterrupted;
use tokio::time::timeout;

use super::{Examination, ExaminationSettings};
use crate::api::kernel;
use crate::api::problem::{ApiError, Code};
use crate::id::OrganizationId;
use crate::kernel::numbering::Numbering;
use crate::state::ApiState;

/// How long a request that can do without what the kernel tells of a test
/// waits for it. Chosen, not measured.
const DEADLINE: Duration = Duration::from_secs(1);

/// The reads that [`soon`] lets go on at once in an instance, so that a kernel
/// that answers nothing leaves no more of them. Chosen, not measured.
pub(crate) const MAX_READS_GOING_ON: usize = 32;

/// What `read` gives of a test within [`DEADLINE`], or `None` where it takes
/// longer or fails. It goes on then, and the instance keeps what it reads for
/// the next request, unless [`MAX_READS_GOING_ON`] others are at work.
pub(crate) async fn soon<T: Send + 'static>(
    state: &ApiState,
    read: impl Future<Output = Result<T, ApiError>> + Send + 'static,
) -> Option<T> {
    let read = match Arc::clone(&state.reads_going_on).try_acquire_owned() {
        Ok(permit) => {
            let read = async move {
                let _permit = permit;
                read.await
            };
            timeout(DEADLINE, uninterrupted(read)).await
        }
        Err(_) => timeout(DEADLINE, read).await,
    };
    read.ok()?.ok()
}

/// The description of the version of the test `examination`, of
/// `organization`, offers.
pub(crate) async fn described(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Arc<ContentDescription>, RequestError> {
    let (test, version) = examination.settings.tested();
    state
        .descriptions
        .of_test(client, organization, (&test, version))
        .await
}

/// The description of the version of the test whose scoring gives the results
/// of `examination`, of `organization`: that of the labels, the ranges, and
/// the kinds of the outcomes that stand beside a score.
pub(crate) async fn described_scoring(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Arc<ContentDescription>, RequestError> {
    let (test, version) = scored_by(examination);
    state
        .descriptions
        .of_test(client, organization, (&test, version))
        .await
}

/// The numbers of the questions of the test `examination`, of
/// `organization`, offers.
pub(crate) async fn numbering_of(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Arc<Numbering>, ApiError> {
    let (test, version) = examination.settings.tested();
    state
        .numberings
        .of_test(client, &state.descriptions, organization, (&test, version))
        .await
        .map_err(|error| kernel::failure(&error))
}

/// The answer to a request for whose examination the kernel did not serve the
/// version `version` of `test`: `invalid_request` in the words in which the
/// kernel refuses a delivery and a rescoring, where it holds no such version,
/// and otherwise as [`kernel::failure`] answers.
pub(crate) fn unread_version((test, version): (&TestId, u32), error: &RequestError) -> ApiError {
    if error.is_refused_with(&ProblemCode::NotFound) {
        let detail = format!("the test {test} has no version {version}");
        let fault = InvalidField::new("/test_version", detail);
        return provatia_api::RequestError::Invalid(vec![fault]).into();
    }
    kernel::failure(error)
}

/// The description of the test version `settings`, of an examination of
/// `organization`, offers, which the instance asks of the kernel once and
/// keeps; one kept is read without the credential.
///
/// # Errors
///
/// Answers as [`unread_version`] when the kernel does not describe it.
pub(crate) async fn read_description(
    state: &ApiState,
    organization: OrganizationId,
    settings: &ExaminationSettings,
) -> Result<Arc<ContentDescription>, ApiError> {
    let (test, version) = settings.tested();
    let kept = state
        .descriptions
        .kept_of_test(organization, (&test, version));
    if let Some(kept) = kept {
        return Ok(kept);
    }
    let client = kernel::client(state, organization).await?;
    state
        .descriptions
        .of_test(&client, organization, (&test, version))
        .await
        .map_err(|error| unread_version((&test, version), &error))
}

/// Refuses with `examination_changed` where `examination`, now locked, offers
/// another test than `read` does, or states other cohort scores: its settings
/// as they were when a request was checked against the description of that
/// test.
pub(crate) fn refuse_changed(
    examination: &Examination,
    read: &ExaminationSettings,
) -> Result<(), ApiError> {
    let held = &examination.settings;
    if held.tested() == read.tested() && held.cohort_scores == read.cohort_scores {
        return Ok(());
    }
    Err(ApiError::new(
        Code::ExaminationChanged,
        format!(
            "the test of the examination {} or its cohort scores were changed meanwhile: send the \
             request again",
            examination.id
        ),
    ))
}

/// The test `examination` offers, and the number of the version whose scoring
/// gives its results: the version it offers, or the one a rescoring that has
/// ended put in its place.
pub(crate) fn scored_by(examination: &Examination) -> (TestId, u32) {
    let (test, offered) = examination.settings.tested();
    let version = examination.scored_test_version.map_or(offered, |version| {
        u32::try_from(version).expect("a test version is positive")
    });
    (test, version)
}
