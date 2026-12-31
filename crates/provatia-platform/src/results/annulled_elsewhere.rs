//! The questions of an examination's test that are annulled in another
//! examination and not in it (`specs/platform/rescoring` "Questions annulled in
//! another examination"), which whoever releases its results, or publishes it,
//! is told. The table `rescorings` names the questions annulled, and the kernel
//! says which are so still, and by which version each examination scores them.

use std::collections::{BTreeMap, HashMap, HashSet};

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{Client, Cursor, DeliveryId, ItemId, ListQuery, RequestError};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::database::organization_transaction;
use crate::examinations::Examination;
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::state::ApiState;

/// The deliveries of an item that a request asks for.
const DELIVERIES_A_REQUEST: u16 = 100;

/// A question that is annulled in another examination.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct AnnulledElsewhere {
    /// The item.
    #[sqlx(rename = "content_id", try_from = "String")]
    pub(crate) item: ItemId,
    /// Its title and the number of its version, as the examination asked for
    /// presents it.
    #[sqlx(skip)]
    pub(crate) title: String,
    #[sqlx(skip)]
    pub(crate) version: u32,
    /// The other examination, its title, and its delivery.
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    #[sqlx(rename = "title")]
    pub(crate) examination_title: String,
    delivery_id: String,
    /// When it was annulled there, by which staff member, unless a platform
    /// credential did or they are removed, and why.
    pub(crate) asked_at: OffsetDateTime,
    pub(crate) annulled_by: Option<String>,
    pub(crate) reason: String,
}

/// The version in which the test of `examination` holds each of its items, the
/// earliest of several, read with `client`.
pub(crate) async fn held_items(
    client: &Client,
    examination: &Examination,
) -> Result<HashMap<ItemId, u32>, ApiError> {
    let (test, version) = examination.settings.tested();
    let held = client.get_content_as_of(&test, version).await;
    let held = held.map_err(|error| kernel::failure(&error))?;
    let mut pinned: HashMap<ItemId, u32> = HashMap::new();
    for item in held.items.unwrap_or_default() {
        let version = pinned.entry(item.item).or_insert(item.version);
        *version = item.version.min(*version);
    }
    Ok(pinned)
}

/// The questions of the test of `examination`, of `organization`, that are
/// annulled in another examination, once for each of these, the last annulled
/// first, read with `client`: without one annulled in `examination` too, and
/// without one that it presents in a later version than the other, since it was
/// corrected. `pinned` are its [`held_items`].
pub(crate) async fn list(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
    pinned: &HashMap<ItemId, u32>,
) -> Result<Vec<AnnulledElsewhere>, ApiError> {
    let failed = |error: RequestError| kernel::failure(&error);
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let annulled = list_annulled(&mut transaction, examination.id, pinned.keys()).await?;
    transaction.commit().await?;
    let mut of_item: BTreeMap<String, Vec<AnnulledElsewhere>> = BTreeMap::new();
    for annulment in annulled {
        let item = annulment.item.to_string();
        of_item.entry(item).or_default().push(annulment);
    }
    let own = examination.delivery.as_ref().map(DeliveryId::as_str);
    let mut left: Vec<AnnulledElsewhere> = stream::iter(of_item.into_values())
        .map(|annulments| {
            let version = pinned[&annulments[0].item];
            still_annulled(client, own, version, annulments)
        })
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_concat()
        .await
        .map_err(failed)?;
    let versions = left.iter().map(|one| (one.item.clone(), one.version));
    let described = (state.descriptions).of_items(client, organization, versions);
    let described = described.await.map_err(failed)?;
    for annulment in &mut left {
        let version = (annulment.item.clone(), annulment.version);
        annulment.title.clone_from(&described[&version].title);
    }
    left.sort_by_key(|annulment| std::cmp::Reverse(annulment.asked_at));
    Ok(left)
}

/// Which of `items` were annulled in an examination other than `examination`,
/// of the organisation `transaction` acts for, by the last annulment in each.
async fn list_annulled(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    items: impl Iterator<Item = &ItemId>,
) -> Result<Vec<AnnulledElsewhere>, sqlx::Error> {
    let items: Vec<&str> = items.map(ItemId::as_str).collect();
    sqlx::query_as(
        "SELECT DISTINCT ON (annulment.content_id, annulment.examination_id)
                annulment.content_id, annulment.examination_id, other.title, other.delivery_id,
                annulment.asked_at, member.display_name AS annulled_by, annulment.reason
         FROM rescorings AS annulment
         JOIN examinations AS other USING (organization_id, examination_id)
         LEFT JOIN staff_members AS member
           ON member.organization_id = annulment.organization_id
          AND member.staff_member_id = annulment.actor_id AND annulment.actor = 'staff_member'
         WHERE annulment.reason IS NOT NULL AND annulment.number IS NOT NULL
           AND annulment.content_id = ANY($2) AND annulment.examination_id <> $1
           AND other.delivery_id IS NOT NULL
         ORDER BY annulment.content_id, annulment.examination_id, annulment.asked_at DESC",
    )
    .bind(examination)
    .bind(items)
    .fetch_all(transaction)
    .await
}

/// Those of `annulments`, of one item, that stand, in a version no earlier
/// than the one that scores the delivery `own`, if there is one, and otherwise
/// `version`; none where `own` has the item annulled.
async fn still_annulled(
    client: &Client,
    own: Option<&str>,
    mut version: u32,
    mut annulments: Vec<AnnulledElsewhere>,
) -> Result<Vec<AnnulledElsewhere>, RequestError> {
    let item = annulments[0].item.clone();
    // The deliveries not met yet, which the kernel lists among all of the item.
    let mut sought: HashSet<&str> = (annulments.iter())
        .map(|annulment| annulment.delivery_id.as_str())
        .chain(own)
        .collect();
    // By delivery, the last version that scores it, where the item is annulled.
    let mut annulled: HashMap<String, u32> = HashMap::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = ListQuery {
            limit: Some(DELIVERIES_A_REQUEST),
            cursor: cursor.as_ref(),
        };
        let page = client.list_item_deliveries(&item, &query).await?;
        for listed in page.data {
            sought.remove(listed.delivery.as_str());
            let is_own = own == Some(listed.delivery.as_str());
            if is_own && listed.annulled {
                return Ok(Vec::new());
            }
            if is_own {
                version = listed.versions.iter().copied().min().unwrap_or(version);
            } else if listed.annulled {
                let last = listed.versions.iter().copied().max().unwrap_or_default();
                annulled.insert(listed.delivery.to_string(), last);
            }
        }
        cursor = page.next_cursor;
        if cursor.is_none() || sought.is_empty() {
            break;
        }
    }
    annulments.retain_mut(|annulment| {
        annulment.version = version;
        (annulled.get(&annulment.delivery_id)).is_some_and(|last| *last >= version)
    });
    Ok(annulments)
}
