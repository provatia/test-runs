//! Question sets: items that several tests hold together and that are
//! corrected once, each stored in the kernel as a section of the item bank
//! (`specs/platform/item-bank` "Question sets"). What each version was made
//! of is kept, so that it is returned and changed. The module owns the
//! table `question_sets`.

pub(crate) mod endpoints;

use std::collections::HashMap;

use provatia_authoring::questions::texts::Text;
use provatia_authoring::references::item_ref;
use provatia_kernel_client::{PlacedItem, ResourceId};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use utoipa::ToSchema;

use super::placing::NamedItem;
use super::test_assembly::paper_points::maximum;
use super::test_assembly::{AssemblySection, Rules, qti_document};
use crate::id::{ItemId, OrganizationId, SectionId};

/// What a question set is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct QuestionSet {
    /// The title, of 1 to 200 characters.
    #[schema(min_length = 1, max_length = 200)]
    pub(crate) title: String,
    /// What candidates read with each of its items, such as how to answer:
    /// a text of a question, without pictures and sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, required = false, nullable = false)]
    pub(crate) instructions: Option<String>,
    /// Whether its items are shuffled anew for each attempt; not when absent
    /// from a request.
    #[serde(default)]
    #[schema(required = false, default = false)]
    pub(crate) shuffle: bool,
    /// How many of its items each attempt presents, chosen anew at random;
    /// all when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    pub(crate) select: Option<i32>,
    /// Its items, in order.
    #[schema(min_items = 1, max_items = 200)]
    pub(crate) items: Vec<NamedItem>,
}

impl QuestionSet {
    /// The most points to reach in it, whose items' `SCORE`s declare `maxima`,
    /// in its order; `None` where one declares no maximum, and where these are
    /// not the same for every candidate, since it presents some of its items.
    pub(crate) fn points(&self, maxima: &[Option<f64>]) -> Option<f64> {
        maximum(maxima.iter().copied(), Some(self.presented()))
    }

    /// How many of its items each attempt presents.
    pub(crate) fn presented(&self) -> usize {
        let select = self.select.and_then(|select| usize::try_from(select).ok());
        select.unwrap_or(self.items.len())
    }

    /// Its document, the section `identifier`, in a root that holds its items
    /// as `placed`, in its order. Each item reference has the identifier and
    /// the category [`reference()`] gives it.
    pub(crate) fn document(&self, identifier: &Identifier, placed: &[PlacedItem]) -> String {
        let stated = AssemblySection {
            title: self.title.clone(),
            qti_identifier: None,
            rules: Rules::default(),
            time_limit_seconds: None,
            instructions: self.instructions.clone(),
            pass_score: None,
            shuffle: self.shuffle,
            select: self.select,
            items: Vec::new(),
        };
        let members = placed.iter().enumerate().map(|(place, placed)| {
            let named = reference(identifier.as_str(), place);
            let category = named.clone();
            item_ref(named, qti_document::href(&placed.path), Some(category))
        });
        let members = members.collect();
        qti_document::section(identifier.clone(), &stated, members).to_xml()
    }
}

/// The identifier of the reference to the item at `place`, from 0, of the set
/// whose QTI identifier is `set`, and its category. A test that holds the
/// set holds no other of that identifier, and gives by the category the score
/// of the topic that the item has as the test is assembled.
pub(super) fn reference(set: &str, place: usize) -> Identifier {
    Identifier::try_from(format!("{set}-{}", place + 1))
        .expect("a QTI identifier with a hyphen and a number after it is one")
}

/// A version of a question set.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct StoredSet {
    /// The number of the version.
    #[sqlx(try_from = "i32")]
    pub(crate) version: u32,
    /// The QTI identifier of its section.
    pub(crate) qti_identifier: String,
    /// What it is made of.
    #[sqlx(json)]
    pub(crate) question_set: QuestionSet,
    /// The version of each of its items that it presents, in order.
    #[sqlx(json)]
    pub(crate) item_versions: Vec<u32>,
    /// The most points to reach in it, as [`QuestionSet::points`] says.
    pub(crate) points: Option<f64>,
}

impl StoredSet {
    /// Each of its items, in order, with the version of it that it presents.
    pub(crate) fn items(&self) -> impl Iterator<Item = (ItemId, u32)> {
        let items = self.question_set.items.iter().map(|item| item.item);
        items.zip(self.item_versions.iter().copied())
    }
}

/// Stores `set` for `section`, of the organisation `organization`, which
/// `transaction` acts for.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    section: &str,
    set: &StoredSet,
) -> Result<(), sqlx::Error> {
    let number = |version: u32| i32::try_from(version).unwrap_or(i32::MAX);
    let versions: Vec<i32> = set.item_versions.iter().copied().map(number).collect();
    sqlx::query(
        "INSERT INTO question_sets
             (organization_id, section_id, version, qti_identifier, question_set, item_versions,
              points)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(organization)
    .bind(section)
    .bind(number(set.version))
    .bind(&set.qti_identifier)
    .bind(Json(&set.question_set))
    .bind(versions)
    .bind(set.points)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Version `version` of the question set `section`, or its latest when
/// `None`, of the organisation `transaction` acts for.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    section: SectionId,
    version: Option<u32>,
) -> Result<Option<StoredSet>, sqlx::Error> {
    let held = list(transaction, &[(section.to_string(), version)]).await?;
    Ok(held.into_values().next())
}

/// Each of `versions`, a question set and the number of its version or none
/// for its latest, of the organisation `transaction` acts for, by the section;
/// those that are of no question set are missing.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    versions: &[(String, Option<u32>)],
) -> Result<HashMap<String, StoredSet>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Row {
        section_id: String,
        #[sqlx(flatten)]
        set: StoredSet,
    }
    let (sections, numbers) = columns(versions);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT held.*
         FROM unnest($1::text[], $2::integer[]) AS named (section_id, version)
         CROSS JOIN LATERAL (
             SELECT section_id, version, qti_identifier, question_set,
                    to_jsonb(item_versions) AS item_versions, points
             FROM question_sets
             WHERE section_id = named.section_id AND version = coalesce(named.version, version)
             ORDER BY version DESC LIMIT 1
         ) AS held",
    )
    .bind(sections)
    .bind(numbers)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.section_id, row.set))
        .collect())
}

/// The points of each of `versions`, of the organisation `transaction` acts
/// for, by the section, one version of each; those without are missing.
pub(crate) async fn points_of(
    transaction: &mut PgConnection,
    versions: &[(String, u32)],
) -> Result<HashMap<String, f64>, sqlx::Error> {
    let (sections, numbers) = columns(versions);
    let points: Vec<(String, f64)> = sqlx::query_as(
        "SELECT section_id, points FROM question_sets
         WHERE (section_id, version) IN (SELECT * FROM unnest($1::text[], $2::integer[]))
           AND points IS NOT NULL",
    )
    .bind(sections)
    .bind(numbers)
    .fetch_all(transaction)
    .await?;
    Ok(points.into_iter().collect())
}

/// The sections and the numbers of `versions`, as a statement takes them.
fn columns<V: Copy + Into<Option<u32>>>(versions: &[(String, V)]) -> (Vec<&str>, Vec<Option<i32>>) {
    let number = |version| i32::try_from(version).unwrap_or(i32::MAX);
    let versions = versions.iter();
    versions
        .map(|(section, version)| (section.as_str(), (*version).into().map(number)))
        .unzip()
}

/// Deletes what every version of `section` was made of, which the kernel no
/// longer holds.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    section: &ResourceId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM question_sets WHERE section_id = $1")
        .bind(section.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    /// A set of ten items that presents `select` of them, or all.
    fn set(select: Option<i32>) -> QuestionSet {
        let item = NamedItem {
            item: ItemId::generate(),
            version: None,
        };
        QuestionSet {
            title: "Ratios".to_owned(),
            instructions: None,
            shuffle: false,
            select,
            items: vec![item; 10],
        }
    }

    #[test]
    fn a_set_has_points_where_every_candidate_can_reach_the_same() {
        let tenths = [Some(0.1); 10];
        assert_eq!(set(None).points(&tenths), Some(1.0));
        assert_eq!(set(Some(10)).points(&tenths), Some(1.0));
        assert_eq!(set(Some(9)).points(&tenths), Some(0.9));
        let one_of_more = [&tenths[1..], &[Some(0.2)]].concat();
        assert_eq!(set(None).points(&one_of_more), Some(1.1));
        assert_eq!(set(Some(9)).points(&one_of_more), None);
        let one_unknown = [&tenths[1..], &[None]].concat();
        assert_eq!(set(None).points(&one_unknown), None);
    }

    /// The stored form of a question set, which a later release reads.
    #[test]
    fn the_stored_form_of_a_question_set_is_pinned() {
        let item = ItemId::generate();
        let written = json!({
            "title": "Ratios",
            "instructions": "<p>Round nothing.</p>",
            "shuffle": true,
            "select": 1,
            "items": [{ "item": item }, { "item": item, "version": 2 }],
        });
        let set: QuestionSet = serde_json::from_value(written.clone()).expect("a question set");
        assert_eq!(
            serde_json::to_value(&set).expect("the set is written"),
            written
        );
    }
}
