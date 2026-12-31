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
    #[sqlx(try_from = "i32")]
    version: u32,
    #[sqlx(flatten)]
    actor: Actor,
    asked_at: OffsetDateTime,
    reason: String,
}

/// Every rescoring of `examination` with a version that the kernel accepted,
/// in the order it did.
pub(super) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AskedRescoring>, sqlx::Error> {
    sqlx::query_as(
        "SELECT rescoring_id, content_id, version, actor, actor_id, asked_at, reason
         FROM rescorings
         WHERE examination_id = $1 AND version IS NOT NULL AND number IS NOT NULL
         ORDER BY number, asked_at",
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
}

impl<'r> Revised<'r> {
    fn of<Items>(result: &'r AttemptResult<Items>) -> Self {
        Self {
            number: result.revision,
            at: result.revised_at,
            change: result.change.as_ref(),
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
    let with_test = match *test_version {
        Some(version) => in_place_of(asked, test, (before.scored_test_version, version), after.at),
        None => Vec::new(),
    };
    let mut steps = Vec::new();
    for asked in &with_test {
        steps.push((Some(*asked), asked.version));
    }
    // What another client of the kernel asked for is in no table.
    if steps.is_empty() {
        steps.extend(test_version.map(|version| (None, version)));
    }
    let mut rescorings: Vec<(Option<RescoringId>, RescoringOfResult)> = Vec::new();
    let mut replaced_version = before.scored_test_version;
    for (with_it, version) in steps {
        let (title, pass_marks) = describe_test(read, test, (replaced_version, version)).await?;
        let in_place = VersionInPlace {
            id: test.to_string(),
            kind: CorrectedKind::Test,
            title,
            version,
            replaced_version: Some(replaced_version),
        };
        let rescoring = RescoringOfResult::of(with_it, in_place, pass_marks);
        rescorings.push((with_it.map(|asked| asked.rescoring_id), rescoring));
        replaced_version = version;
    }
    let mut held = Vec::new();
    // One version holds every item that came with it.
    if with_test.len() > 1 {
        for asked in &with_test {
            held.push((*asked, read_items(read, test, asked.version).await?));
        }
    }
    for item in describe_items(read, replacements, before).await? {
        let of_item = asked
            .iter()
            .filter(|asked| asked.puts(&item.id, item.version));
        let alone = annulments::done_by(of_item, |asked| asked.asked_at, after.at);
        // A version of the test brings those of its items with it, the first
        // that holds one before those that keep it.
        let with_it = alone.or_else(|| {
            let version = (item.id.clone(), item.version);
            let first = held.iter().find(|(_, items)| items.contains(&version));
            first.map(|(asked, _)| *asked).or(with_test.last().copied())
        });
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

/// Those of `asked` by which `after` came to be the version of `test` that
/// scored a result at `at` in the place of `before`, in order: a revision
/// names the last version alone, though one asked for earlier may not have
/// reached the result yet. None where another client asked for the last.
fn in_place_of<'r>(
    asked: &'r [AskedRescoring],
    test: &TestId,
    (before, after): (u32, u32),
    at: OffsetDateTime,
) -> Vec<&'r AskedRescoring> {
    let with_it = asked
        .iter()
        .filter(|asked| asked.puts(test.as_str(), after));
    let Some(last) = annulments::done_by(with_it, |asked| asked.asked_at, at) else {
        return Vec::new();
    };
    let of_test = asked
        .iter()
        .filter(|asked| asked.content_id == test.as_str());
    let mut since = Vec::new();
    for asked in of_test {
        if asked.rescoring_id == last.rescoring_id {
            break;
        }
        since.push(asked);
        if asked.version == before {
            since.clear();
        }
    }
    since.push(last);
    since
}

/// The items that the version `version` of `test` holds, by identifier and
/// version.
async fn read_items(
    (_, client, _): Descriptions<'_>,
    test: &TestId,
    version: u32,
) -> Result<Vec<(String, u32)>, RequestError> {
    let content = client.get_content_as_of(test, version).await?;
    let items = content.items.unwrap_or_default().into_iter();
    Ok(items
        .map(|held| (held.item.to_string(), held.version))
        .collect())
}

impl AskedRescoring {
    /// Whether it asked for `version` of `content`.
    fn puts(&self, content: &str, version: u32) -> bool {
        self.content_id == content && self.version == version
    }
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
    use crate::id::StaffMemberId;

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

    /// The rescorings of `test` that brought a result from one version to
    /// another at `minute`, by their place among those asked for with
    /// `versions`, one each minute.
    fn brought(versions: &[u32], (before, after): (u32, u32), minute: i64) -> Vec<usize> {
        let at = |minute| OffsetDateTime::UNIX_EPOCH + time::Duration::minutes(minute);
        let asked: Vec<AskedRescoring> = (0..)
            .zip(versions)
            .map(|(minute, version)| AskedRescoring {
                rescoring_id: RescoringId::generate(),
                content_id: "tst_1".to_owned(),
                version: *version,
                actor: Actor::StaffMember(StaffMemberId::generate()),
                asked_at: at(minute),
                reason: "Wrong pass mark".to_owned(),
            })
            .collect();
        let test = TestId::from("tst_1".to_owned());
        let since = in_place_of(&asked, &test, (before, after), at(minute)).into_iter();
        since
            .filter_map(|brought| {
                (asked.iter()).position(|asked| asked.rescoring_id == brought.rescoring_id)
            })
            .collect()
    }

    /// platform/results#Two versions of the test at once
    #[test]
    fn each_rescoring_since_the_version_that_scored_a_result_is_named_and_none_before() {
        assert_eq!(brought(&[2], (1, 2), 0), [0]);
        assert_eq!(brought(&[2, 3], (1, 3), 1), [0, 1]);
        assert_eq!(brought(&[2, 3], (2, 3), 1), [1]);
        // Taken back, and corrected anew.
        assert_eq!(brought(&[2, 1, 3], (1, 2), 0), [0]);
        assert_eq!(brought(&[2, 1, 3], (2, 1), 1), [1]);
        assert_eq!(brought(&[2, 1, 3], (1, 3), 2), [2]);
        assert_eq!(brought(&[2, 3, 2], (1, 2), 2), [0, 1, 2]);
        // Another client's.
        assert_eq!(brought(&[2], (2, 4), 1), [0_usize; 0]);
    }
}
