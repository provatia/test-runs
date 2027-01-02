//! What was changed since of the stimuli, the section documents, and the files
//! of a test that is delivered: what a later version of the test would present
//! in their place.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use super::cached_test::CachedTest;
use super::pins;
use super::presented::{corrects, presented_by_any_name};
use crate::database::Transaction;
use crate::id::{ItemId, SectionId, StimulusId, TestId};

/// What was changed of the documents a delivery presents, each with the number
/// of the version.
#[derive(Debug, Default)]
pub(crate) struct ChangedDocuments {
    /// The stimuli in the later versions that the latest version of the test
    /// pins.
    pub(crate) pinned: BTreeMap<StimulusId, i32>,
    /// The stimuli in the later versions that the questions about them find, and
    /// that are later than what the latest version of the test pins.
    pub(crate) unpinned: BTreeMap<StimulusId, i32>,
    /// The sections whose latest version refers to other items.
    pub(crate) sections: BTreeMap<SectionId, i32>,
    /// Whether the latest version of the test, or of a section document it
    /// pins, presents other files.
    pub(crate) files: bool,
}

/// What was changed of the documents that `in_force`, versions of `test`,
/// present: the one delivered, as `current` has it, and then each that a
/// rescoring put in place; `latest` is the latest version, where it is none of
/// them.
pub(crate) async fn load(
    transaction: &mut Transaction,
    test: TestId,
    (in_force, latest): ((i32, &[i32]), Option<i32>),
    current: &CachedTest,
) -> Result<ChangedDocuments, sqlx::Error> {
    let (delivered, corrected) = in_force;
    let versions = [&[delivered], corrected].concat();
    let last = corrected.last().copied().unwrap_or(delivered);
    let presented = pins::list_last_stimuli(transaction, test, &versions).await?;
    let held = pins::list_last_stimuli(transaction, test, latest.as_slice()).await?;
    let pinned = later_than(transaction, &presented, &held).await?;
    let mut found = found_stimuli(transaction, (test, delivered)).await?;
    found.retain(|stimulus, version| held.get(stimulus).is_none_or(|held| *version > *held));
    let unpinned = later_than(transaction, &presented, &found).await?;
    let files = match latest {
        Some(latest) => presents_other_files(transaction, test, (last, latest)).await?,
        None => false,
    };
    Ok(ChangedDocuments {
        pinned,
        unpinned,
        sections: changed_sections(transaction, (test, last), current).await?,
        files,
    })
}

/// Those of `versions`, versions of stimuli, that correct the earlier version
/// `presented` has of the stimulus.
async fn later_than(
    transaction: &mut Transaction,
    presented: &BTreeMap<StimulusId, i32>,
    versions: &BTreeMap<StimulusId, i32>,
) -> Result<BTreeMap<StimulusId, i32>, sqlx::Error> {
    let compared: Vec<(Uuid, i32, i32)> = versions
        .iter()
        .filter_map(|(stimulus, version)| {
            let presented = *presented.get(stimulus)?;
            (*version > presented).then(|| (stimulus.uuid(), presented, *version))
        })
        .collect();
    let later: Vec<(Uuid, i32)> = sqlx::query_as(concat!(
        "SELECT later.content_id, later.version
         FROM unnest($1::uuid[], $2::integer[], $3::integer[]) AS compared (content_id, presented, version)
         JOIN content_versions held ON (held.content_id, held.version) = (compared.content_id, compared.presented)
         JOIN content_versions later ON (later.content_id, later.version) = (compared.content_id, compared.version)
         WHERE ",
        corrects!("later", "held")
    ))
    .bind(compared.iter().map(|(id, _, _)| *id).collect::<Vec<_>>())
    .bind(compared.iter().map(|(_, held, _)| *held).collect::<Vec<_>>())
    .bind(compared.iter().map(|(_, _, later)| *later).collect::<Vec<_>>())
    .fetch_all(&mut **transaction)
    .await?;
    Ok(later
        .into_iter()
        .map(|(stimulus, version)| (StimulusId::from(stimulus), version))
        .collect())
}

/// The stimuli that the latest versions of the items of a test version refer
/// to, each in the latest version that one of them finds.
async fn found_stimuli(
    transaction: &mut Transaction,
    (test, version): (TestId, i32),
) -> Result<BTreeMap<StimulusId, i32>, sqlx::Error> {
    let found: Vec<(Uuid, i32)> = sqlx::query_as(concat!(
        "SELECT p.content_id, max(held.version)
         FROM (SELECT DISTINCT tenant_id, item_id AS content_id FROM test_version_items
               WHERE test_id = $1 AND test_version = $2) pinned
         JOIN content_references r USING (tenant_id, content_id)
         JOIN root_paths p ON (p.tenant_id, p.root_id, p.path) = (r.tenant_id, r.root_id, r.path)
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         CROSS JOIN LATERAL (SELECT ",
        held_version!(),
        " AS version OFFSET 0) held
         WHERE o.kind = 'stimulus'
         GROUP BY p.content_id"
    ))
    .bind(test.uuid())
    .bind(version)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(found
        .into_iter()
        .map(|(stimulus, version)| (StimulusId::from(stimulus), version))
        .collect())
}

/// Whether version `latest` of `test`, or a section document it pins, presents
/// another file than version `presented` does.
async fn presents_other_files(
    transaction: &mut Transaction,
    test: TestId,
    (presented, latest): (i32, i32),
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT EXISTS (
             SELECT FROM (
                 SELECT $1::uuid, $2::integer, $3::integer
                 UNION ALL
                 SELECT held.content_id, held.content_version, later.content_version
                 FROM test_version_documents held
                 JOIN test_version_documents later USING (tenant_id, test_id, content_id)
                 JOIN content_objects o USING (tenant_id, content_id)
                 WHERE held.test_id = $1 AND held.test_version = $2 AND later.test_version = $3
                   AND o.kind = 'section'
             ) AS compared (content_id, held, later)
             JOIN content_versions held ON (held.content_id, held.version) = (compared.content_id, compared.held)
             JOIN content_versions later ON (later.content_id, later.version) = (compared.content_id, compared.later)
             WHERE ",
        presented_by_any_name!("later"),
        " <> ",
        presented_by_any_name!("held"),
        ")"
    ))
    .bind(test.uuid())
    .bind(presented)
    .bind(latest)
    .fetch_one(&mut **transaction)
    .await
}

/// The sections of the test version `test`, which `current` presents, whose
/// latest version refers to other items than the one the test version pins.
async fn changed_sections(
    transaction: &mut Transaction,
    (test, version): (TestId, i32),
    current: &CachedTest,
) -> Result<BTreeMap<SectionId, i32>, sqlx::Error> {
    let revised: Vec<(String, Uuid, i32, Vec<Uuid>)> = sqlx::query_as(
        "SELECT pin.path, pin.content_id, latest.version,
                ARRAY(SELECT p.content_id FROM content_references r
                      JOIN root_paths p USING (tenant_id, root_id, path)
                      JOIN content_objects item ON (item.tenant_id, item.content_id) = (p.tenant_id, p.content_id)
                      WHERE r.content_id = pin.content_id AND item.kind = 'item')
         FROM test_version_documents pin
         JOIN content_objects o USING (tenant_id, content_id)
         CROSS JOIN LATERAL (
             SELECT v.version FROM content_versions v
             WHERE v.tenant_id = pin.tenant_id AND v.content_id = pin.content_id
             ORDER BY v.version DESC LIMIT 1) latest
         WHERE pin.test_id = $1 AND pin.test_version = $2 AND o.kind = 'section'
           AND latest.version > pin.content_version",
    )
    .bind(test.uuid())
    .bind(version)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(revised
        .into_iter()
        .filter(|(path, _, _, items)| {
            let items: BTreeSet<ItemId> = items.iter().copied().map(ItemId::from).collect();
            current.items_of_section(path) != items
        })
        .map(|(_, section, version, _)| (SectionId::from(section), version))
        .collect())
}
