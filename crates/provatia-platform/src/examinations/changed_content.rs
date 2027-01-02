//! What became of the content of a draft since its test version was stored,
//! which whoever publishes it is told.

use super::Examination;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::content::superseded::{self, SupersededContent};
use crate::id::OrganizationId;
use crate::results::annulled_elsewhere::{self, AnnulledElsewhere};
use crate::state::ApiState;

/// What became of the content of a draft.
#[derive(Debug)]
pub(crate) struct ChangedContent {
    /// The questions of its test annulled in another examination.
    pub(crate) annulled: Vec<AnnulledElsewhere>,
    /// What its test version holds in an earlier version than there is.
    pub(crate) superseded: Vec<SupersededContent>,
    /// The number of the latest version of its test.
    pub(crate) latest_test_version: u32,
}

/// What became of the content of `draft`, of `organization`.
pub(crate) async fn load(
    state: &ApiState,
    organization: OrganizationId,
    draft: &Examination,
) -> Result<ChangedContent, ApiError> {
    let client = kernel::client(state, organization).await?;
    let (test, version) = draft.settings.tested();
    let latest = async {
        let read = client.get_content(&test).await;
        read.map_err(|error| kernel::failure(&error))
    };
    let annulled = async {
        let held = annulled_elsewhere::held_items(&client, draft).await?;
        annulled_elsewhere::list(state, &client, organization, draft, &held).await
    };
    let superseded = superseded::list(&client, &test, version);
    let (latest, annulled, mut superseded) = tokio::try_join!(latest, annulled, superseded)?;
    if latest.version > version {
        for content in &mut superseded {
            content.compare(&latest);
        }
    }
    Ok(ChangedContent {
        annulled,
        superseded,
        latest_test_version: latest.version,
    })
}
