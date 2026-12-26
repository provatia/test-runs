//! Advisory locks: locks a transaction holds on a key the kernel names
//! rather than on a row, where no row stands for what is locked or the
//! tenant's role may not lock the row. PostgreSQL holds each until the
//! transaction ends, and waits for one at most the lock timeout of
//! `provatia_service::connect_options`.

use super::Transaction;
use crate::id::{DeliveryId, TenantId};

/// What an advisory lock is held on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LockKey<'a> {
    /// The roots of a tenant: shared by requests that add to one, or name
    /// the object of an asset one holds, and held alone by the deletion of
    /// one without content.
    Roots(TenantId),
    /// The topics of a tenant, held alone by a request that gives an item one
    /// or takes one from it, so that a topic is neither written twice nor
    /// deleted while an item is given it. It is the last lock of a request,
    /// after the rows of the items.
    Topics(TenantId),
    /// The API credentials of a tenant that start attempts, held alone while
    /// a request looks for another before it issues one, so that two requests
    /// cannot both find none.
    StartingCredentials(TenantId),
    /// A candidate's starts in a delivery, held while a request looks for
    /// the candidate's open attempt, so that two starts cannot both find
    /// none.
    Start(DeliveryId, &'a str),
}

impl LockKey<'_> {
    /// The text the lock's key is hashed from, which no two keys share.
    fn text(&self) -> String {
        match self {
            Self::Roots(tenant) => format!("roots {tenant}"),
            Self::Topics(tenant) => format!("topics {tenant}"),
            Self::StartingCredentials(tenant) => format!("starting credentials {tenant}"),
            Self::Start(delivery, candidate) => format!("start {delivery} {candidate}"),
        }
    }
}

/// How a lock is held.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LockMode {
    /// With other shared holders, while no transaction holds it alone.
    Shared,
    /// By one transaction alone.
    Exclusive,
}

/// Takes the lock on `key` in `mode` until the transaction ends.
pub(crate) async fn lock(
    transaction: &mut Transaction,
    key: LockKey<'_>,
    mode: LockMode,
) -> Result<(), sqlx::Error> {
    let query = match mode {
        LockMode::Shared => "SELECT pg_advisory_xact_lock_shared(hashtextextended($1, 0))",
        LockMode::Exclusive => "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
    };
    sqlx::query(query)
        .bind(key.text())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
