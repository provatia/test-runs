//! The items an examination shares with others: those it lists for linking,
//! which it shares on purpose (`specs/platform/examinations` "Items listed
//! for linking"), and the others that another published or closed
//! examination can present too, whatever its test ("Items shared with
//! another examination"). The module owns the table `examination_items`.

use std::collections::{BTreeSet, HashSet};

use provatia_kernel_client::{ContentDescription, QtiIdentifier};
use provatia_qti::Identifier;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::id::{ExaminationId, OrganizationId};

/// The member that holds an examination's linking items.
pub(crate) const LINKING_ITEMS: &str = "linking_items";

/// The linking items an examination lists at most.
const MAX_LINKING_ITEMS: usize = 1000;

/// The QTI identifiers of the items an examination shares with others on
/// purpose, each once, in order.
pub type LinkingItems = BTreeSet<Identifier>;

/// The linking items `value` lists: an array of at most 1,000 QTI
/// identifiers, an identifier listed twice being listed once.
pub(crate) fn read(value: &Value) -> Result<LinkingItems, String> {
    let refused = || format!("must be an array of at most {MAX_LINKING_ITEMS} QTI identifiers");
    let listed = value
        .as_array()
        .filter(|listed| listed.len() <= MAX_LINKING_ITEMS)
        .ok_or_else(refused)?;
    listed
        .iter()
        .map(|item| item.as_str().and_then(|item| item.parse().ok()))
        .collect::<Option<_>>()
        .ok_or_else(refused)
}

/// The linking items `held`, as the database holds them.
///
/// # Panics
///
/// Panics if one is not a QTI identifier, which only a request's are,
/// each read as one.
#[must_use]
pub fn from_database(held: Vec<String>) -> LinkingItems {
    held.into_iter()
        .map(|item| {
            item.parse()
                .expect("the database holds QTI identifiers of linking items")
        })
        .collect()
}

/// `items` as the database holds them.
#[must_use]
pub fn to_database(items: &LinkingItems) -> Vec<&str> {
    items.iter().map(Identifier::as_str).collect()
}

/// Another examination that can present items of an examination, which it
/// does not list for linking.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SharedItems {
    /// The other examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
    /// How many of the items it can present.
    #[schema(minimum = 1)]
    items: i64,
    /// Their QTI identifiers, in order, for a request with `content:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    qti_identifiers: Option<Vec<String>>,
}

/// Records the items of `described`, the description of the test version
/// of `examination`, of `organization`, which is published now, so that an
/// examination read alone finds it among those that can present its items.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    described: &ContentDescription,
) -> Result<(), sqlx::Error> {
    let items: Vec<&str> = described.items.iter().map(QtiIdentifier::as_str).collect();
    sqlx::query(
        "INSERT INTO examination_items (organization_id, examination_id, qti_identifier)
         SELECT $1, $2, item FROM unnest($3::text[]) AS item",
    )
    .bind(organization.uuid())
    .bind(examination.uuid())
    .bind(&items)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Each other examination, published or closed, that can present an item of
/// `described`, the description of the test version of `examination`, that
/// `linking` does not list, in order of identifier, with the identifiers of
/// those items where `identified`.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    described: &ContentDescription,
    linking: &LinkingItems,
    identified: bool,
) -> Result<Vec<SharedItems>, sqlx::Error> {
    // Only the items an examination does not share on purpose are looked
    // for, so that each row read is one the answer counts.
    let linked: HashSet<&str> = linking.iter().map(Identifier::as_str).collect();
    let items: Vec<&str> = described
        .items
        .iter()
        .map(QtiIdentifier::as_str)
        .filter(|item| !linked.contains(item))
        .collect();
    let shared: Vec<(Uuid, String, i64, Vec<String>)> = sqlx::query_as(
        "SELECT item.examination_id, examination.title, count(*),
                array_agg(item.qti_identifier ORDER BY item.qti_identifier)
         FROM examination_items AS item
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE item.qti_identifier = ANY ($2) AND item.examination_id <> $1
         GROUP BY item.examination_id, examination.title
         ORDER BY item.examination_id",
    )
    .bind(examination.uuid())
    .bind(&items)
    .fetch_all(transaction)
    .await?;
    Ok(shared
        .into_iter()
        .map(|(other, title, items, identifiers)| SharedItems {
            examination: ExaminationId::from(other),
            title,
            items,
            qti_identifiers: identified.then_some(identifiers),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn linking_items_are_qti_identifiers_each_listed_once() {
        assert_eq!(
            read(&json!(["q2", "q1", "q2"])).map(|items| to_database(&items).join(" ")),
            Ok("q1 q2".to_owned())
        );
        assert!(read(&json!(["2q"])).is_err());
        assert!(read(&json!("q1")).is_err());
        let most: Vec<String> = (0..=MAX_LINKING_ITEMS).map(|n| format!("q{n}")).collect();
        assert!(read(&json!(most[1..])).is_ok());
        assert!(read(&json!(most)).is_err());
    }
}
