//! What became of the content of a draft beside it: the questions of its test
//! that are annulled in another examination, or of which a rescoring put a
//! later version in place there, and the latest version of the test
//! (`specs/platform/examinations` "Shared items corrected in another
//! examination"), which whoever publishes it is told. The table `rescorings`
//! names the examinations rescored, and the kernel says which versions are in
//! force in each.

use std::collections::HashMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    Client, ContentDescription, DeliveryId, ItemId, ItemVersion, RequestError,
};
use sqlx::PgConnection;

use super::annulled_elsewhere::{self, AnnulledElsewhere};
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::database::organization_transaction;
use crate::examinations::Examination;
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::{REQUESTS_AT_ONCE, if_held};
use crate::state::ApiState;

/// How many of the examinations rescored are asked for at most, those that
/// open last: more than are named of a draft, since a rescoring with a test may
/// have replaced none of its questions. Chosen, not measured.
const ASKED: i64 = 100;

/// A question of a draft, of which a rescoring put a later version in place in
/// another examination.
#[derive(Debug)]
pub(crate) struct CorrectedElsewhere {
    /// The item, and the later version.
    pub(crate) corrected: ItemVersion,
    /// Its title, as the draft presents it.
    pub(crate) title: String,
    /// The other examination.
    pub(crate) examination: ExaminationId,
}

/// What became of the content of a draft.
#[derive(Debug)]
pub(crate) struct ChangedElsewhere {
    /// Its questions annulled in another examination.
    pub(crate) annulled: Vec<AnnulledElsewhere>,
    /// Those corrected in one, and not annulled there.
    pub(crate) corrected: Vec<CorrectedElsewhere>,
    /// The number of the latest version of its test.
    pub(crate) latest_test_version: u32,
}

/// What became of the content of `draft`, of `organization`, whose test
/// version is `described`.
pub(crate) async fn load(
    state: &ApiState,
    organization: OrganizationId,
    draft: &Examination,
    described: &ContentDescription,
) -> Result<ChangedElsewhere, ApiError> {
    let client = kernel::client(state, organization).await?;
    let (test, _) = draft.settings.tested();
    let latest = async {
        let read = client.get_content(&test).await;
        read.map_err(|error| kernel::failure(&error))
    };
    let held = annulled_elsewhere::held_items(&client, draft);
    let (held, latest) = tokio::try_join!(held, latest)?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let rescored = list_rescored(&mut transaction, draft.id, &held, described).await?;
    transaction.commit().await?;
    let corrected = list_corrected(state, &client, organization, &held, rescored);
    let annulled = annulled_elsewhere::list(state, &client, organization, draft, &held);
    let (annulled, mut corrected) = tokio::try_join!(annulled, corrected)?;
    corrected.retain(|one| {
        !(annulled.iter()).any(|annulment| {
            annulment.examination == one.examination && annulment.item == one.corrected.item
        })
    });
    Ok(ChangedElsewhere {
        annulled,
        corrected,
        latest_test_version: latest.version,
    })
}

/// The [`ASKED`] examinations that open last, each with its delivery, of those
/// other than `draft`, of the organisation `transaction` acts for, that can
/// present an item of `described` and were rescored with a later version of
/// an item than `held` has, or with a version of their test.
async fn list_rescored(
    transaction: &mut PgConnection,
    draft: ExaminationId,
    held: &HashMap<ItemId, u32>,
    described: &ContentDescription,
) -> Result<Vec<(ExaminationId, String)>, sqlx::Error> {
    let (items, versions): (Vec<&str>, Vec<i32>) = (held.iter())
        .map(|(item, version)| (item.as_str(), i32::try_from(*version).unwrap_or(i32::MAX)))
        .unzip();
    let presented = described.items.iter();
    let presented: Vec<&str> = presented.map(|item| item.qti_identifier.as_str()).collect();
    sqlx::query_as(
        "SELECT other.examination_id, other.delivery_id FROM examinations AS other
         WHERE other.examination_id <> $1 AND other.delivery_id IS NOT NULL
           AND EXISTS (
               SELECT FROM rescorings AS rescoring
               LEFT JOIN unnest($2::text[], $3::integer[]) AS held (item, version)
                 ON held.item = rescoring.content_id
               WHERE rescoring.organization_id = other.organization_id
                 AND rescoring.examination_id = other.examination_id
                 AND rescoring.number IS NOT NULL
                 AND (rescoring.version > held.version
                      OR rescoring.version IS NOT NULL AND rescoring.content_id = other.test_id))
           AND EXISTS (
               SELECT FROM examination_items AS item
               WHERE item.organization_id = other.organization_id
                 AND item.examination_id = other.examination_id
                 AND item.qti_identifier = ANY ($4))
         ORDER BY other.opens_at DESC, other.examination_id DESC
         LIMIT $5",
    )
    .bind(draft)
    .bind(items)
    .bind(versions)
    .bind(presented)
    .bind(ASKED)
    .fetch_all(transaction)
    .await
}

/// The items of `held` of which one of `rescored`, examinations of
/// `organization` each with its delivery, has a later version in force, as
/// `client` reads the deliveries.
async fn list_corrected(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HashMap<ItemId, u32>,
    rescored: Vec<(ExaminationId, String)>,
) -> Result<Vec<CorrectedElsewhere>, ApiError> {
    let failed = |error: RequestError| kernel::failure(&error);
    let in_force: Vec<(ExaminationId, ItemVersion)> = stream::iter(rescored)
        .map(async |(examination, delivery)| {
            let read = if_held(client.get_delivery(&DeliveryId::from(delivery)).await)?;
            let replacements = read.into_iter().flat_map(|read| read.replacements);
            let corrected = replacements.filter(|replacement| {
                (held.get(&replacement.item)).is_some_and(|version| replacement.version > *version)
            });
            Ok(corrected.map(|one| (examination, one)).collect::<Vec<_>>())
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_concat()
        .await
        .map_err(failed)?;
    let presented = |item: &ItemId| (item.clone(), held[item]);
    let versions = in_force.iter().map(|(_, one)| presented(&one.item));
    let described = (state.descriptions).of_items(client, organization, versions);
    let described = described.await.map_err(failed)?;
    let named = in_force.into_iter().map(|(examination, corrected)| {
        let title = described[&presented(&corrected.item)].title.clone();
        CorrectedElsewhere {
            corrected,
            title,
            examination,
        }
    });
    Ok(named.collect())
}
