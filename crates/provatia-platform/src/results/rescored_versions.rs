//! What the rescorings that a revision of a result took in put in the place of
//! what: the versions of its questions and of its test, and the pass marks
//! that moved with these, by who asked for each rescoring, when, and why
//! ([`super::rescorings`]).

use std::collections::BTreeMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, ContentDescription, ItemVersion, RequestError,
    RescoringTakenIn, RevisionChange, ScoredItem, TestId,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::corrected_content::CorrectedKind;
use super::revisions;
use crate::content::outcome_labels::label_of;
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::records::Actor;
use crate::state::ApiState;

/// A rescoring that put versions in the place of those that scored a result.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
pub(super) struct RescoringOfResult {
    /// Who asked for it: the identifier of a staff member or of a platform
    /// credential; absent where another client of the kernel did, as
    /// `asked_at` and `reason` are.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = String, required = false, nullable = false)]
    asked_by: Option<Actor>,
    /// When it was asked for.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    asked_at: Option<OffsetDateTime>,
    /// Why, as they wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
    /// Each version it put in place: that of the test first.
    versions: Vec<VersionInPlace>,
    /// Each pass mark that the version of the test moved.
    pass_marks: Vec<MovedPassMark>,
}

/// A version of a question or of the test that scores a result in the place
/// of another.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
struct VersionInPlace {
    /// The identifier of the item or of the test.
    id: String,
    /// Which of the two it is.
    kind: CorrectedKind,
    /// The title of the version.
    title: String,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: u32,
    /// The number of the version that scored the result before: the same where
    /// the item was annulled since.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    replaced_version: Option<u32>,
}

/// The least value of an outcome that passes, before and after a rescoring.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
struct MovedPassMark {
    /// The outcome's identifier, such as `SCORE`.
    identifier: String,
    /// What the test says it means, its `interpretation`, when it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The least value that passed before; absent where the outcome had no
    /// pass mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    before: Option<f64>,
    /// The least value that passes since; absent where it has none any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    after: Option<f64>,
}

/// A rescoring of an examination, as the table holds it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct AskedRescoring {
    /// Its place among those of the delivery that the kernel accepted, those
    /// of its other clients included.
    #[sqlx(try_from = "i32")]
    number: u32,
    #[sqlx(flatten)]
    pub(super) actor: Actor,
    pub(super) asked_at: OffsetDateTime,
    pub(super) reason: String,
}

/// The rescorings of an examination, by their numbers.
pub(super) type AskedRescorings = BTreeMap<u32, AskedRescoring>;

/// Every rescoring of `examination` that the kernel accepted.
pub(super) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<AskedRescorings, sqlx::Error> {
    let asked: Vec<AskedRescoring> = sqlx::query_as(
        "SELECT number, actor, actor_id, asked_at, reason FROM rescorings
         WHERE examination_id = $1 AND number IS NOT NULL",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    Ok(asked
        .into_iter()
        .map(|asked| (asked.number, asked))
        .collect())
}

/// Where versions are described: what is kept, and the kernel, with a client of
/// the organisation's tenant.
type Descriptions<'a> = (&'a ApiState, &'a Client, OrganizationId);

/// The revisions of the result of `attempt`, of `test`, before `current`, in
/// order, with the rescorings that each and `current` took in, by its number,
/// and who of `asked` asked for each.
pub(super) async fn read<Items>(
    read: Descriptions<'_>,
    (attempt, test): (&AttemptId, &TestId),
    current: &AttemptResult<Items>,
    asked: &AskedRescorings,
) -> Result<
    (
        Vec<AttemptResult<Vec<ScoredItem>>>,
        BTreeMap<u32, Vec<RescoringOfResult>>,
    ),
    RequestError,
> {
    let (_, client, _) = read;
    let earlier = revisions::read_before(client, attempt, current.revision).await?;
    let after = earlier.iter().skip(1);
    let after = after.map(|result| (result.revision, &result.change));
    let after = after.chain([(current.revision, &current.change)]);
    let mut taken_in = BTreeMap::new();
    for (before, (number, change)) in earlier.iter().zip(after) {
        if let Some(RevisionChange::Rescoring { rescorings }) = change {
            let described = describe(read, test, (before, rescorings), asked).await?;
            taken_in.insert(number, described);
        }
    }
    Ok((earlier, taken_in))
}

/// Each of `rescorings`, which the revision after `before`, of a result of
/// `test`, took in, with who of `asked` asked for it: nobody where another
/// client of the kernel did.
async fn describe(
    read: Descriptions<'_>,
    test: &TestId,
    (before, rescorings): (&AttemptResult<Vec<ScoredItem>>, &[RescoringTakenIn]),
    asked: &AskedRescorings,
) -> Result<Vec<RescoringOfResult>, RequestError> {
    let mut replaced_version = before.scored_test_version;
    let mut described = Vec::with_capacity(rescorings.len());
    for rescoring in rescorings {
        let mut versions = Vec::new();
        let mut pass_marks = Vec::new();
        if let Some(version) = rescoring.test_version {
            let (title, moved) = describe_test(read, test, (replaced_version, version)).await?;
            versions.push(VersionInPlace {
                id: test.to_string(),
                kind: CorrectedKind::Test,
                title,
                version,
                replaced_version: Some(replaced_version),
            });
            pass_marks = moved;
            replaced_version = version;
        }
        versions.extend(describe_items(read, &rescoring.replacements, before).await?);
        let asked = asked.get(&rescoring.number);
        described.push(RescoringOfResult {
            asked_by: asked.map(|asked| asked.actor),
            asked_at: asked.map(|asked| asked.asked_at),
            reason: asked.map(|asked| asked.reason.clone()),
            versions,
            pass_marks,
        });
    }
    Ok(described)
}

/// The title of the version `after` of `test`, and each pass mark that it has
/// otherwise than the version `before`.
async fn describe_test(
    (state, client, organization): Descriptions<'_>,
    test: &TestId,
    (before, after): (u32, u32),
) -> Result<(String, Vec<MovedPassMark>), RequestError> {
    let described = |version| {
        let of = (test, version);
        state.descriptions.of_test(client, organization, of)
    };
    let (before, after) = tokio::try_join!(described(before), described(after))?;
    Ok((after.title.clone(), moved_pass_marks(&before, &after)))
}

/// Each pass mark that the version `after` of a test has otherwise than the
/// version `before`, that of an outcome which one of them alone declares
/// included.
fn moved_pass_marks(before: &ContentDescription, after: &ContentDescription) -> Vec<MovedPassMark> {
    let gone = (before.outcomes.iter())
        .filter(|outcome| after.outcome(outcome.identifier.as_str()).is_none());
    let moved = after.outcomes.iter().chain(gone).filter_map(|outcome| {
        let identifier = outcome.identifier.as_str();
        let least = |version: &ContentDescription| version.outcome(identifier)?.mastery;
        let (before, after) = (least(before), least(after));
        (before != after).then(|| MovedPassMark {
            identifier: identifier.to_owned(),
            label: label_of(outcome),
            before,
            after,
        })
    });
    moved.collect()
}

/// Each of `replacements`, versions of items that score a result since, with
/// the one that did in `before`.
async fn describe_items(
    (state, client, organization): Descriptions<'_>,
    replacements: &[ItemVersion],
    before: &AttemptResult<Vec<ScoredItem>>,
) -> Result<Vec<VersionInPlace>, RequestError> {
    stream::iter(replacements.iter().cloned())
        .map(async |ItemVersion { item, version }| {
            let of = (&item, version);
            let described = state.descriptions.of_item(client, organization, of).await?;
            let held = before.items.iter().find(|held| held.item == item);
            Ok(VersionInPlace {
                id: item.to_string(),
                kind: CorrectedKind::Item,
                title: described.title.clone(),
                version,
                replaced_version: held.map(|held| held.scored_version),
            })
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    /// platform/results#Pass mark moved
    #[test]
    fn a_pass_mark_is_named_also_where_one_version_alone_declares_its_outcome() {
        let version = |least: &[(&str, Option<f64>)]| -> ContentDescription {
            let outcomes: Vec<Value> = least
                .iter()
                .map(|(identifier, mastery)| {
                    json!({
                        "identifier": identifier, "cardinality": "single", "base_type": "float",
                        "mastery": mastery,
                    })
                })
                .collect();
            let described = answer("ContentDescription", json!({ "outcomes": outcomes }));
            serde_json::from_value(described).expect("a description")
        };
        let before = version(&[("TWK", Some(65.0)), ("TIU", Some(80.0)), ("TKP", None)]);
        let after = version(&[("TKP", None), ("TWK", Some(60.0)), ("SKB", Some(70.0))]);

        let moved = moved_pass_marks(&before, &after).into_iter();

        assert_eq!(
            moved
                .map(|mark| (mark.identifier, mark.before, mark.after))
                .collect::<Vec<_>>(),
            [
                ("TWK".to_owned(), Some(65.0), Some(60.0)),
                ("SKB".to_owned(), None, Some(70.0)),
                ("TIU".to_owned(), Some(80.0), None),
            ]
        );
    }
}
