//! The test an examination offers, as the kernel names it, its description,
//! and the numbers of its questions.

use std::sync::Arc;

use provatia_kernel_client::{Client, ContentDescription, RequestError};

use super::Examination;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::id::OrganizationId;
use crate::kernel::numbering::Numbering;
use crate::state::ApiState;

/// The description of the version of the test `examination`, of
/// `organization`, offers.
pub(crate) async fn described(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Arc<ContentDescription>, RequestError> {
    let (test, version) = tested(examination);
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
    let (test, version) = tested(examination);
    state
        .numberings
        .of_test(client, &state.descriptions, organization, (&test, version))
        .await
        .map_err(|error| kernel::failure(&error))
}

/// The test `examination` offers, and the number of its version, as the
/// kernel names them.
pub(crate) fn tested(examination: &Examination) -> (provatia_kernel_client::TestId, u32) {
    (
        provatia_kernel_client::TestId::from(examination.settings.test.to_string()),
        u32::try_from(examination.settings.test_version).expect("a test version is positive"),
    )
}
