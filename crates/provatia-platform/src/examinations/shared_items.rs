//! The items an examination shares with another published or closed one,
//! whatever its test (`specs/platform/examinations` "Items shared with
//! another examination"). The module owns the table `examination_items`.

use std::collections::HashMap;

use provatia_kernel_client::ContentDescription;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::Examination;
use crate::id::{ExaminationId, ItemId, OrganizationId};
use crate::results::corrected_elsewhere::ChangedElsewhere;

/// How many of the items shared with another examination are named.
const NAMED: usize = 3;

/// How many of the examinations that share items are listed.
const LISTED: usize = 20;

/// Another examination that can present items of an examination.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SharedItems {
    /// The other examination.
    examination: ExaminationId,
    /// Its title, which another may have too.
    title: String,
    /// When it opens.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// Whether it offers the same version of the same test, so that it can
    /// present every one of the items.
    same_test: bool,
    /// How many of the items it can present.
    #[schema(minimum = 1)]
    items: i64,
    /// The titles of the first 3 of them, in the order of their QTI
    /// identifiers, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, min_items = 1, max_items = 3)]
    titles: Option<Vec<String>>,
    /// For a draft, how many of the items are annulled there, in a version no
    /// earlier than that of the draft, so that everyone given one has its
    /// points.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    annulled: Option<usize>,
    /// The titles of these, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    annulled_titles: Option<Vec<String>>,
    /// For a draft, the items that are not annulled there, and of which a
    /// rescoring put a later version in place there than the draft's test
    /// holds, as after a wrong key.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    corrected_items: Option<Vec<CorrectedItem>>,
}

/// An item corrected in another examination.
#[derive(Debug, Serialize, ToSchema)]
struct CorrectedItem {
    /// Its identifier in the kernel.
    #[schema(value_type = ItemId)]
    item: provatia_kernel_client::ItemId,
    /// The number of the version in force there.
    #[schema(minimum = 1)]
    version: u32,
    /// Its title, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
}

/// The QTI identifiers of the items of `described`.
fn items_of(described: &ContentDescription) -> Vec<&str> {
    let items = described.items.iter();
    items.map(|item| item.qti_identifier.as_str()).collect()
}

/// Records the items of `described`, the description of the test version
/// of `examination`, of `organization`, which is published now, so that an
/// examination read alone finds it among those that can present its items.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    described: &ContentDescription,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO examination_items (organization_id, examination_id, qti_identifier)
         SELECT $1, $2, item FROM unnest($3::text[]) AS item",
    )
    .bind(organization)
    .bind(examination)
    .bind(items_of(described))
    .execute(transaction)
    .await?;
    Ok(())
}

/// The other examinations, published or closed, that can present an item of
/// `described`, the description of the test version of `examination`: the
/// [`LISTED`] that open last, the last first, after those in which an item is
/// annulled or corrected, as `changed` holds them for a draft; with the titles
/// of the first of those items, and of those annulled or corrected, where
/// `named`.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examination: &Examination,
    described: &ContentDescription,
    changed: Option<&ChangedElsewhere>,
    named: bool,
) -> Result<Vec<SharedItems>, sqlx::Error> {
    let settings = &examination.settings;
    let changed_in: Vec<ExaminationId> = changed.map_or_else(Vec::new, |changed| {
        let annulled = changed.annulled.iter().map(|one| one.examination);
        let corrected = changed.corrected.iter().map(|one| one.examination);
        annulled.chain(corrected).collect()
    });
    let shared: Vec<(
        ExaminationId,
        String,
        OffsetDateTime,
        bool,
        i64,
        Vec<String>,
    )> = sqlx::query_as(
        "SELECT item.examination_id, other.title, other.opens_at,
                (other.test_id, other.test_version) = ($3, $4), count(*),
                (array_agg(item.qti_identifier ORDER BY item.qti_identifier))[:$5]
         FROM examination_items AS item
         JOIN examinations AS other USING (organization_id, examination_id)
         WHERE item.qti_identifier = ANY ($2) AND item.examination_id <> $1
         GROUP BY item.examination_id, other.title, other.test_id, other.test_version,
                  other.opens_at
         ORDER BY item.examination_id = ANY ($7) DESC, other.opens_at DESC, item.examination_id DESC
         LIMIT $6",
    )
    .bind(examination.id)
    .bind(items_of(described))
    .bind(settings.test.to_string())
    .bind(settings.test_version)
    .bind(i32::try_from(NAMED).expect("few items are named"))
    .bind(i64::try_from(LISTED).expect("few examinations are listed"))
    .bind(changed_in)
    .fetch_all(transaction)
    .await?;
    let titles: HashMap<&str, &str> = described
        .items
        .iter()
        .map(|item| (item.qti_identifier.as_str(), item.title.as_str()))
        .collect();
    Ok(shared
        .into_iter()
        .map(|(other, title, opens_at, same_test, items, first)| {
            let annulled: Option<Vec<String>> = changed.map(|changed| {
                let there = (changed.annulled.iter()).filter(|one| one.examination == other);
                there.map(|annulment| annulment.title.clone()).collect()
            });
            let corrected_items = changed.map(|changed| {
                let there = (changed.corrected.iter()).filter(|one| one.examination == other);
                let named = there.map(|one| CorrectedItem {
                    item: one.corrected.item.clone(),
                    version: one.corrected.version,
                    title: named.then(|| one.title.clone()),
                });
                named.collect()
            });
            SharedItems {
                examination: other,
                title,
                opens_at,
                same_test,
                items,
                titles: named.then(|| {
                    let titles = first.iter().map(|item| titles[item.as_str()]);
                    titles.map(str::to_owned).collect()
                }),
                annulled: annulled.as_ref().map(Vec::len),
                annulled_titles: annulled.filter(|_| named),
                corrected_items,
            }
        })
        .collect())
}
