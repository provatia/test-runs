//! The record of who was answered with a question and its key, or with a
//! passage (`specs/platform/audit` "Reading of questions recorded").

use std::fmt::Display;

use time::Duration;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::problem::ApiError;
use crate::database::read_time;
use crate::records::{self, AuditRecord};
use crate::state::ApiState;

/// How long a record stands for each answer with the same version to its
/// actor: a page asks for a question twice, and a marker takes many responses
/// to one. Of two answers at the same moment neither sees the record of the
/// other, and each leaves its own.
const STANDS_FOR: Duration = Duration::HOUR;

/// The record of a reading of version `version` of `content`.
pub(super) fn record_of(content: &impl Display, version: u32) -> AuditRecord {
    AuditRecord::new("content.read", &format!("{content}/versions/{version}"))
}

/// Records that `authenticated`, which holds `scope`, is answered with
/// version `version` of `content`, before it is.
///
/// # Errors
///
/// Returns 403 and `missing_scope`, or the database's error.
pub(crate) async fn record(
    state: &ApiState,
    authenticated: &Authenticated,
    scope: Scope,
    (content, version): (&impl Display, u32),
) -> Result<(), ApiError> {
    let actor = authenticated.actor();
    let record = record_of(content, version);
    change(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(scope),
        async |transaction| {
            let since = read_time(&mut *transaction).await? - STANDS_FOR;
            let stands = records::is_recorded_since(transaction, actor, &record, since).await?;
            Ok(Changed::recorded_if(!stands, (), record))
        },
    )
    .await
}
