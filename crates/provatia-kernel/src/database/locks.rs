//! Advisory locks: locks a transaction holds on a key the kernel names
//! rather than on a row, where no row stands for what is locked or the
//! tenant's role may not lock the row. PostgreSQL holds each until the
//! transaction ends, and waits for one at most the lock timeout of
//! `provatia_service::connect_options`.

use provatia_qti::Identifier;
use uuid::Uuid;

use super::Transaction;
use crate::id::{DeliveryId, TenantId};

/// What an advisory lock is held on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LockKey<'a> {
    /// A content object: shared by requests that add or reference its
    /// versions, and held alone by its deletion, which therefore either
    /// commits before such a request reads the object, which then finds it
    /// gone, or waits for the request and then finds what it added. The
    /// tenant's role, which never updates content, may not lock its row.
    ContentObject(Uuid),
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
    /// The numbering of a content object's versions, held while a request
    /// takes the next number, so that two requests cannot take the same.
    VersionNumbers(Uuid),
    /// A QTI identifier of the kind of content whose noun is given, in a
    /// tenant, held by requests creating or versioning the tenant's content
    /// object with it, so that they are made one at a time. Advisory locks
    /// are shared by the whole database, so the tenant is part of the key.
    QtiIdentifier(TenantId, &'static str, &'a Identifier),
    /// A candidate's starts in a delivery, held while a request looks for
    /// the candidate's open attempt, so that two starts cannot both find
    /// none.
    Start(DeliveryId, &'a str),
}

impl LockKey<'_> {
    /// The text the lock's key is hashed from, which no two keys share.
    fn text(&self) -> String {
        match self {
            Self::ContentObject(id) => format!("content object {id}"),
            Self::Roots(tenant) => format!("roots {tenant}"),
            Self::Topics(tenant) => format!("topics {tenant}"),
            Self::StartingCredentials(tenant) => format!("starting credentials {tenant}"),
            Self::VersionNumbers(id) => format!("version numbers {id}"),
            Self::QtiIdentifier(tenant, kind, identifier) => {
                format!("qti identifier {tenant} {kind} {identifier}")
            }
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

/// Takes the lock on each of `keys` in `mode` until the transaction ends,
/// in the order of the keys' texts, so that two requests locking several
/// cannot each wait for the other.
pub(crate) async fn lock(
    transaction: &mut Transaction,
    keys: &[LockKey<'_>],
    mode: LockMode,
) -> Result<(), sqlx::Error> {
    let mut texts: Vec<String> = keys.iter().map(LockKey::text).collect();
    texts.sort_unstable();
    texts.dedup();
    // unnest reads the array's elements out in storage order (PostgreSQL,
    // "Array Functions and Operators"), the order sorted above.
    let query = match mode {
        LockMode::Shared => {
            "SELECT count(pg_advisory_xact_lock_shared(hashtextextended(key, 0))) FROM unnest($1::text[]) AS key"
        }
        LockMode::Exclusive => {
            "SELECT count(pg_advisory_xact_lock(hashtextextended(key, 0))) FROM unnest($1::text[]) AS key"
        }
    };
    sqlx::query(query)
        .bind(&texts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Takes the lock on each of `ids`, content objects, in `mode` until the
/// transaction ends, as [`LockKey::ContentObject`] states.
pub(crate) async fn lock_content_objects(
    transaction: &mut Transaction,
    ids: &[Uuid],
    mode: LockMode,
) -> Result<(), sqlx::Error> {
    let keys: Vec<LockKey<'_>> = ids.iter().copied().map(LockKey::ContentObject).collect();
    lock(transaction, &keys, mode).await
}

#[cfg(test)]
mod tests {
    use provatia_qti::Identifier;
    use uuid::Uuid;

    use super::LockKey;
    use crate::id::TenantId;

    #[test]
    fn tenants_hold_the_same_qti_identifier_under_different_keys() {
        // Scenario "Identifier from another tenant" (kernel/access).
        let identifier = "item1"
            .parse::<Identifier>()
            .expect("item1 is an identifier");
        let first = TenantId::from(Uuid::from_u128(1));
        let second = TenantId::from(Uuid::from_u128(2));
        assert_ne!(
            LockKey::QtiIdentifier(first, "item", &identifier).text(),
            LockKey::QtiIdentifier(second, "item", &identifier).text(),
        );
    }
}
