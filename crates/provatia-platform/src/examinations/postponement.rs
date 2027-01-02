//! The hours of examinations after an outage of the assessment platform
//! (`specs/platform/outages` "Hours near an outage").

use provatia_service::outages::Outage;
use sqlx::PgConnection;

use super::kernel_requests::{self, Asked};
use super::storage::lock_met_by;
use super::{update, update_end_changes};
use crate::id::OrganizationId;
use crate::records::event_type::EventType;
use crate::records::{self, Actor};

/// Moves the hours of the published examinations of `organization`, which
/// `transaction` acts for, that are near `outage`, and has the kernel given each
/// end moved. Returns how many examinations that changed.
pub(crate) async fn postpone(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    outage: Outage,
) -> Result<usize, sqlx::Error> {
    let mut events = Vec::new();
    for met in lock_met_by(transaction, outage).await? {
        let given = met.settings.moved(|window| window.after(outage));
        let Some(changed) = update(transaction, met.id, &given).await? else {
            continue;
        };
        if given.window.ends_at() != met.settings.window.ends_at() {
            update_end_changes(transaction, met.id).await?;
            let actor = Actor::AssessmentPlatform;
            kernel_requests::insert(transaction, organization, met.id, Asked::End, actor).await?;
        }
        events.push(changed.event(EventType::ExaminationChanged));
    }
    let actor = Actor::AssessmentPlatform;
    records::write(transaction, organization, actor, &[], &events).await?;
    Ok(events.len())
}
