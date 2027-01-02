//! The versions of its items and of its test that scored a delivery at any
//! time: which of them a candidate was given, and which a later one is again.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::content::cached_test::CachedTest;
use crate::content::{pins, versions};
use crate::database::Transaction;
use crate::deliveries::Delivery;
use crate::id::DeliveryId;

/// A version of an item or of the test that scored a delivery.
#[derive(sqlx::FromRow)]
pub(super) struct Scored {
    pub(super) content: Uuid,
    pub(super) version: i32,
    /// Whether an attempt began while it did, and so was given it.
    pub(super) was_given: bool,
    /// The rescoring that took its place, by its place among those that the
    /// delivery accepted, counted from 1.
    replaced_by: Option<i32>,
}

/// The versions of `contents`, items or the test of the delivery `id`, that
/// scored it at any time. One that was put in place more than once, or whose
/// item was annulled since, may be there twice.
pub(super) async fn list(
    transaction: &mut Transaction,
    (id, delivery): (DeliveryId, &Delivery),
    contents: &[Uuid],
) -> Result<Vec<Scored>, sqlx::Error> {
    sqlx::query_as(
        "WITH scored AS (
             SELECT item_id AS content_id, item_version AS version, 0 AS since FROM test_version_items
             WHERE test_id = $2 AND test_version = $3 AND item_id = ANY($4)
             UNION SELECT $2, $3, 0 WHERE $2 = ANY($4)
             UNION SELECT content_id, version, rescoring FROM delivery_replacements
             WHERE delivery_id = $1 AND content_id = ANY($4)
         ), held AS (
             SELECT *, min(since) OVER (PARTITION BY content_id ORDER BY since
                                        RANGE BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) AS until
             FROM scored
         )
         SELECT content_id AS content, version,
                EXISTS (SELECT FROM attempts
                        WHERE delivery_id = $1 AND pinned_rescoring >= since
                          AND pinned_rescoring < coalesce(until, 2147483647)) AS was_given,
                CASE WHEN until IS NOT NULL
                     THEN (SELECT 1 + count(*)::integer FROM delivery_replacements
                           WHERE delivery_id = $1 AND rescoring < until AND NOT with_test)
                END AS replaced_by
         FROM held",
    )
    .bind(id.uuid())
    .bind(delivery.test.uuid())
    .bind(delivery.test_version)
    .bind(contents)
    .fetch_all(&mut **transaction)
    .await
}

/// What later versions of the items, the test, and the stimuli of a delivery
/// are again.
pub(super) struct Returned {
    /// By each later version, those that it does not correct.
    alike: BTreeMap<(Uuid, i32), BTreeSet<i32>>,
    /// Of those of the items and of the test that scored the delivery until
    /// another took their place, the last rescoring that put one there.
    replaced_by: BTreeMap<(Uuid, i32), i32>,
    /// The version of each that the delivery has now.
    in_force: BTreeMap<Uuid, i32>,
}

impl Returned {
    /// What `versions`, later ones of contents of the delivery `id`, which
    /// `current` scores, are again.
    pub(super) async fn load(
        transaction: &mut Transaction,
        (id, delivery): (DeliveryId, &Delivery),
        current: &CachedTest,
        versions: &[(Uuid, i32)],
    ) -> Result<Self, sqlx::Error> {
        let contents: Vec<Uuid> = versions.iter().map(|(content, _)| *content).collect();
        let before = list(transaction, (id, delivery), &contents).await?;
        let (test, delivered) = (delivery.test, delivery.test_version);
        let corrected = delivery.corrected_tests();
        let presenting = [&[delivered], &*corrected].concat();
        let stimuli = pins::list_last_stimuli(transaction, test, &presenting).await?;
        let stimuli = stimuli
            .into_iter()
            .map(|(id, version)| (id.uuid(), version));
        let mut in_force: BTreeMap<Uuid, i32> = stimuli.collect();
        in_force.insert(
            test.uuid(),
            delivery.scored_test_version.unwrap_or(delivered),
        );
        for pinned in current.pins().values() {
            let version = in_force.entry(pinned.item.uuid()).or_default();
            *version = pinned.version.max(*version);
        }
        let mut replaced_by = BTreeMap::new();
        for scored in &before {
            if let Some(number) = scored.replaced_by {
                let last = replaced_by.entry((scored.content, scored.version));
                let last = last.or_insert(number);
                *last = number.max(*last);
            }
        }
        Ok(Self {
            alike: versions::list_alike(transaction, versions).await?,
            replaced_by,
            in_force,
        })
    }

    /// The latest version before the one that the delivery has now that
    /// `version` is again.
    pub(super) fn restored(&self, version: (Uuid, i32)) -> Option<i32> {
        versions::restored(self.alike.get(&version)?, *self.in_force.get(&version.0)?)
    }

    /// The last rescoring that put another in the place of a version that
    /// `version` does not correct, as [`Scored::replaced_by`] counts it, where
    /// none scores the delivery now.
    pub(super) fn replaced_by(&self, version: (Uuid, i32)) -> Option<i32> {
        let alike = self.alike.get(&version)?;
        if alike.contains(self.in_force.get(&version.0)?) {
            return None;
        }
        let alike = alike.iter().map(|number| (version.0, *number));
        let replaced = alike.filter_map(|number| self.replaced_by.get(&number));
        replaced.max().copied()
    }
}
