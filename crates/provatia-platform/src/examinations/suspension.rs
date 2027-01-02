//! The suspension of a whole examination, and its resumption, which moves the
//! end of admission (`specs/platform/invigilation` "End of admission in a
//! suspension").

use std::time::Duration;

use provatia_service::outages::Outage;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::changes::audited;
use super::storage::update_suspended;
use super::{Examination, ExaminationSettings, ExaminationState, lock, update};
use crate::id::{ExaminationId, OrganizationId};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord};

impl Examination {
    /// Its settings, with the hours that a resumption as it was read gives it.
    pub(super) fn settings_resumed(&self) -> ExaminationSettings {
        let ended_at = self.read_at;
        let began_at = self.suspended_at.unwrap_or(ended_at);
        let suspension = Outage { began_at, ended_at };
        (self.settings).moved(|window| window.after_suspension(suspension))
    }
}

/// Records that `actor` suspends every attempt of `examination`, of
/// `organization`, unless it is suspended. It is locked either way, so that a
/// start comes before or after.
pub(crate) async fn suspend(
    transaction: &mut PgConnection,
    (organization, actor): (OrganizationId, Actor),
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let locked = lock(transaction, examination).await?;
    let Some(locked) = locked.filter(|locked| locked.suspended_at.is_none()) else {
        return Ok(());
    };
    update_suspended(transaction, examination, Some(locked.read_at)).await?;
    let record = AuditRecord::new("examination.suspend", &examination);
    records::write(transaction, organization, actor, &[record], &[]).await
}

/// Records that `actor` resumes every attempt of `examination`, of
/// `organization`, if it is suspended, and moves the end of its admission, and
/// that of each of its rooms, by as long as it was. Returns until when its
/// candidates start attempts from then on, where that is still to come.
pub(crate) async fn resume(
    transaction: &mut PgConnection,
    (organization, actor): (OrganizationId, Actor),
    examination: ExaminationId,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let locked = lock(transaction, examination).await?;
    let Some(mut held) = locked.filter(|locked| locked.state == ExaminationState::Published) else {
        return Ok(None);
    };
    if held.suspended_at.is_some() {
        update_suspended(transaction, examination, None).await?;
        let mut audit = vec![AuditRecord::new("examination.resume", &examination)];
        let mut events = Vec::new();
        let given = held.settings_resumed();
        if let Some(moved) = update(transaction, examination, &given).await? {
            audit.push(audited(&held, &moved, Vec::new()));
            events.push(moved.event(EventType::ExaminationChanged));
            held = moved;
        }
        // The queue has put off an hour that did not move by the suspension.
        queue::insert_after(transaction, Kind::Closes, Duration::ZERO).await?;
        records::write(transaction, organization, actor, &audit, &events).await?;
    }
    let closes_at = held.settings.window.closes_at();
    Ok((closes_at > held.read_at).then_some(closes_at))
}
