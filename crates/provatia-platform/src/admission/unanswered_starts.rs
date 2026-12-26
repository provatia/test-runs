//! Starts of attempts that ended without an answer of the kernel, as where it
//! failed, or the candidate's browser left. The kernel may have started the
//! attempt, which the candidate's next start is given, with what its entry
//! held then: so a change of that asks the kernel first
//! (`specs/platform/entries` "Settings changed before the start").

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::AttemptQuery;

use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::examinations::entries;
use crate::id::{EntryId, OrganizationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::state::ApiState;

/// Lets go of the settings of each of `entries`, of `organization`, that an
/// unanswered start holds and whose candidate has no attempt in the kernel.
///
/// # Errors
///
/// Returns the failure of the kernel, which leaves open whether one has.
pub(crate) async fn settle(
    state: &ApiState,
    organization: OrganizationId,
    entries: &[EntryId],
) -> Result<(), ApiError> {
    let tenant = state.tenant(organization);
    let unanswered = tenant
        .read(async |transaction| entries::list_unanswered_starts(transaction, entries).await)
        .await?;
    stream::iter(unanswered)
        .map(async |start| {
            let query = AttemptQuery {
                candidate: Some(&start.candidate),
                ..AttemptQuery::default()
            };
            let attempts = tenant
                .client()
                .await?
                .list_attempts(&start.delivery, &query)
                .await
                .map_err(|error| kernel::failure(&error))?;
            if attempts.data.is_empty() {
                let mut transaction = tenant.begin().await?;
                entries::end_unanswered_start(&mut transaction, &start).await?;
                transaction.commit().await?;
            }
            Ok(())
        })
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}
