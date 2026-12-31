//! What the rescorings that a revision of a result took in put in the place of
//! what: the versions of its questions and of its test, and the pass marks
//! that moved with these, by who asked for each rescoring, when, and why
//! ([`super::rescorings`]).

use std::collections::BTreeMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, ContentDescription, ItemVersion, RequestError,
    RevisionChange, ScoredItem, TestId,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::corrected_content::CorrectedKind;
use super::{annulments, revisions};
use crate::content::outcome_labels::label_of;
use crate::id::{ExaminationId, OrganizationId, RescoringId};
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

/// A rescoring of an examination with a version, as the table holds it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct AskedRescoring {
    rescoring_id: RescoringId,
    content_id: String,
    version: i32,
    #[sqlx(flatten)]
    actor: Actor,
    asked_at: OffsetDateTime,
    reason: String,
}

/// Every rescoring of `examination` with a version that the kernel accepted,
/// in order.
pub(super) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AskedRescoring>, sqlx::Error> {
    sqlx::query_as(
        "SELECT rescoring_id, content_id, version, actor, actor_id, asked_at, reason
         FROM rescorings
         WHERE examination_id = $1 AND version IS NOT NULL AND number IS NOT NULL
         ORDER BY asked_at, rescoring_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// A revision of a result, without its items.
struct Revised<'r> {
    number: u32,
    at: OffsetDateTime,
    change: Option<&'r RevisionChange>,
    test_version: u32,
}

impl<'r> Revised<'r> {
    fn of<Items>(result: &'r AttemptResult<Items>) -> Self {
        Self {
            number: result.revision,
            at: result.revised_at,
            change: result.change.as_ref(),
            test_version: result.scored_test_version,
        }
    }
}

/// Where versions are described: what is kept, and the kernel, with a client of
/// the organisation's tenant.
type Descriptions<'a> = (&'a ApiState, &'a Client, OrganizationId);

/// The revisions of the result of `attempt` before `current`, in order, with
/// the rescorings that each and `current` took in, as [`taken_in`] gives them.
pub(super) async fn read<Items>(
    read: Descriptions<'_>,
    (attempt, test): (&AttemptId, &TestId),
    current: &AttemptResult<Items>,
    asked: &[AskedRescoring],
) -> Result<
    (
        Vec<AttemptResult<Vec<ScoredItem>>>,
        BTreeMap<u32, Vec<RescoringOfResult>>,
    ),
    RequestError,
> {
    let (_, client, _) = read;
    let earlier = revisions::read_before(client, attempt, current.revision).await?;
    let rescorings = taken_in(read, test, (&earlier, current), asked).await?;
    Ok((earlier, rescorings))
}

/// The rescorings that each revision of `current`, a result of `test` whose
/// earlier ones are `earlier`, in order, took in, by its number, with who of
/// `asked`, the rescorings of its examination, asked for each.
async fn taken_in<Items>(
    read: Descriptions<'_>,
    test: &TestId,
    (earlier, current): (&[AttemptResult<Vec<ScoredItem>>], &AttemptResult<Items>),
    asked: &[AskedRescoring],
) -> Result<BTreeMap<u32, Vec<RescoringOfResult>>, RequestError> {
    let after = earlier.iter().skip(1).map(Revised::of);
    let after = after.chain([Revised::of(current)]);
    let mut taken_in = BTreeMap::new();
    for (before, after) in earlier.iter().zip(after) {
        let number = after.number;
        let rescorings = taken_in_by(read, test, (before, after), asked).await?;
        taken_in.insert(number, rescorings);
    }
    Ok(taken_in)
}

/// As [`taken_in`], of the revision `after`, which follows `before`.
async fn taken_in_by(
    read: Descriptions<'_>,
    test: &TestId,
    (before, after): (&AttemptResult<Vec<ScoredItem>>, Revised<'_>),
    asked: &[AskedRescoring],
) -> Result<Vec<RescoringOfResult>, RequestError> {
    let Some(RevisionChange::Rescoring {
        replacements,
        test_version,
    }) = after.change
    else {
        return Ok(Vec::new());
    };
    let asked_with = |content: &str, version: u32| {
        let with_it = asked.iter().filter(|asked| {
            asked.content_id == content && u32::try_from(asked.version) == Ok(version)
        });
        annulments::done_by(with_it, |asked| asked.asked_at, after.at)
    };
    let mut rescorings: Vec<(Option<RescoringId>, RescoringOfResult)> = Vec::new();
    let with_test = test_version.and_then(|version| asked_with(test.as_str(), version));
    if let Some(version) = *test_version {
        let versions = (before.scored_test_version, after.test_version);
        let (title, pass_marks) = describe_test(read, test, versions).await?;
        let in_place = VersionInPlace {
            id: test.to_string(),
            kind: CorrectedKind::Test,
            title,
            version,
            replaced_version: Some(before.scored_test_version),
        };
        let rescoring = RescoringOfResult::of(with_test, in_place, pass_marks);
        rescorings.push((with_test.map(|asked| asked.rescoring_id), rescoring));
    }
    for item in describe_items(read, replacements, before).await? {
        // A version of the test brings those of its items with it.
        let with_it = asked_with(&item.id, item.version).or(with_test);
        let id = with_it.map(|asked| asked.rescoring_id);
        match rescorings.iter_mut().find(|(held, _)| *held == id) {
            Some((_, rescoring)) => rescoring.versions.push(item),
            None => rescorings.push((id, RescoringOfResult::of(with_it, item, Vec::new()))),
        }
    }
    let mut rescorings: Vec<_> = rescorings.into_iter().map(|(_, held)| held).collect();
    rescorings.sort_by_key(|rescoring| rescoring.asked_at);
    Ok(rescorings)
}

impl RescoringOfResult {
    /// That of `asked`, if the assessment platform asked for it, which put
    /// `version` in place and moved `pass_marks`.
    fn of(
        asked: Option<&AskedRescoring>,
        version: VersionInPlace,
        pass_marks: Vec<MovedPassMark>,
    ) -> Self {
        Self {
            asked_by: asked.map(|asked| asked.actor),
            asked_at: asked.map(|asked| asked.asked_at),
            reason: asked.map(|asked| asked.reason.clone()),
            versions: vec![version],
            pass_marks,
        }
    }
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
