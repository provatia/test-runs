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

/// A rescoring of an examination with a version, as the table holds it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct AskedRescoring {
    /// Its place among those of the delivery that the kernel accepted, those
    /// of its other clients included.
    number: i32,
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
        "SELECT number, content_id, version, actor, actor_id, asked_at, reason
         FROM rescorings
         WHERE examination_id = $1 AND version IS NOT NULL AND number IS NOT NULL
         ORDER BY number",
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
    let mut left = asked;
    for (before, after) in earlier.iter().zip(after) {
        let (number, at) = (after.number, after.at);
        let rescorings = taken_in_by(read, test, (before, after), left).await?;
        let (places, rescorings): (Vec<_>, Vec<_>) = rescorings.into_iter().unzip();
        left = left_by(left, &places, at);
        taken_in.insert(number, rescorings);
    }
    Ok(taken_in)
}

/// Those of `asked` that can have made a revision after the one of `at`, which
/// took in the rescorings at `places` among those that the kernel accepted,
/// `None` for another client's: a revision takes in every one accepted before
/// the last that it does.
fn left_by<'r>(
    asked: &'r [AskedRescoring],
    places: &[Option<i32>],
    at: OffsetDateTime,
) -> &'r [AskedRescoring] {
    let last = match places.iter().flatten().max() {
        Some(last) => asked.iter().rposition(|asked| asked.number <= *last),
        None if places.is_empty() => None,
        // The place of another client's is not known, but its time is.
        None => asked.iter().rposition(|asked| asked.asked_at <= at),
    };
    &asked[last.map_or(0, |last| last + 1)..]
}

/// As [`taken_in`], of the revision `after`, which follows `before`, each with
/// its place among those that the kernel accepted, in that order; `asked` are
/// those that no earlier revision took in.
async fn taken_in_by(
    read: Descriptions<'_>,
    test: &TestId,
    (before, after): (&AttemptResult<Vec<ScoredItem>>, Revised<'_>),
    asked: &[AskedRescoring],
) -> Result<Vec<(Option<i32>, RescoringOfResult)>, RequestError> {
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
    let mut rescorings: Vec<(Option<i32>, RescoringOfResult)> = Vec::new();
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
        rescorings.push((with_it.map(|asked| asked.number), rescoring));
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
        let last = with_test.last().copied();
        let since = since_taken_back(asked, (&item.id, item.version), last);
        let of_item = since
            .iter()
            .filter(|asked| asked.puts(&item.id, item.version));
        let alone = annulments::done_by(of_item, |asked| asked.asked_at, after.at);
        // A version of the test brings those of its items with it, the first
        // that holds one before those that keep it.
        let with_it = alone.or_else(|| {
            let version = (item.id.clone(), item.version);
            let mut held = (held.iter())
                .filter(|(asked, _)| since.iter().any(|since| since.number == asked.number));
            let first = held.find(|(_, items)| items.contains(&version));
            first.map(|(asked, _)| *asked).or(last)
        });
        let place = with_it.map(|asked| asked.number);
        match rescorings.iter_mut().find(|(held, _)| *held == place) {
            Some((_, rescoring)) => rescoring.versions.push(item),
            None => rescorings.push((place, RescoringOfResult::of(with_it, item, Vec::new()))),
        }
    }
    rescorings.sort_by_key(|(place, _)| *place);
    Ok(rescorings)
}

/// Those of `asked` that can have put `version` of `item` in place, in a
/// revision whose last version of the test is that of `with_test`: those since
/// an earlier version of the item was put back before it. A later one between
/// them took nothing back: the test brings no version earlier than the one in
/// place, so that the result could not be scored with it.
fn since_taken_back<'r>(
    asked: &'r [AskedRescoring],
    (item, version): (&str, u32),
    with_test: Option<&AskedRescoring>,
) -> &'r [AskedRescoring] {
    let taken_back = with_test.and_then(|with_test| {
        asked.iter().rposition(|asked| {
            asked.number < with_test.number && asked.content_id == item && asked.version < version
        })
    });
    &asked[taken_back.map_or(0, |place| place + 1)..]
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
        if asked.number == last.number {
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

    /// The rescorings that the kernel accepted with the versions `put`, one each
    /// minute.
    fn asked(put: &[(&str, u32)]) -> Vec<AskedRescoring> {
        (1..)
            .zip(put)
            .map(|(number, (content, version))| AskedRescoring {
                number,
                content_id: (*content).to_owned(),
                version: *version,
                actor: Actor::StaffMember(StaffMemberId::generate()),
                asked_at: at(number),
                reason: "Wrong pass mark".to_owned(),
            })
            .collect()
    }

    fn at(minute: i32) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + time::Duration::minutes(minute.into())
    }

    /// The rescorings with `versions` of the test that each of the revisions
    /// after the first names, by their place, each revision given as the
    /// version that scores it and the last rescoring asked for before it.
    fn named(versions: &[u32], first: u32, revisions: &[(u32, i32)]) -> Vec<Vec<i32>> {
        let test = TestId::from("tst_1".to_owned());
        let put: Vec<_> = versions.iter().map(|version| ("tst_1", *version)).collect();
        let asked = asked(&put);
        let (mut left, mut before) = (asked.as_slice(), first);
        let named = revisions.iter().map(|(after, minute)| {
            let brought = in_place_of(left, &test, (before, *after), at(*minute));
            let brought: Vec<i32> = brought.iter().map(|asked| asked.number).collect();
            let places = if brought.is_empty() {
                vec![None]
            } else {
                brought.iter().copied().map(Some).collect()
            };
            left = left_by(left, &places, at(*minute));
            before = *after;
            brought
        });
        named.collect()
    }

    /// platform/results#Two versions of the test at once
    #[test]
    fn each_rescoring_since_the_version_that_scored_a_result_is_named_and_none_before() {
        assert_eq!(named(&[2], 1, &[(2, 1)]), [[1]]);
        assert_eq!(named(&[2, 3], 1, &[(3, 2)]), [[1, 2]]);
        assert_eq!(named(&[2, 3], 1, &[(2, 1), (3, 2)]), [[1], [2]]);
        // The second was asked for as the first reached the result.
        assert_eq!(named(&[2, 3], 1, &[(2, 2), (3, 2)]), [[1], [2]]);
        // Taken back, and corrected anew.
        assert_eq!(
            named(&[2, 1, 3], 1, &[(2, 1), (1, 2), (3, 3)]),
            [[1], [2], [3]]
        );
        assert_eq!(named(&[2, 1, 3], 1, &[(3, 3)]), [[3]]);
        assert_eq!(named(&[2, 3, 2], 1, &[(2, 3)]), [[1, 2, 3]]);
    }

    /// platform/results#Test corrected by another client in between
    #[test]
    fn a_rescoring_before_one_of_another_client_is_not_named_again_after_it() {
        assert_eq!(
            named(&[2, 5], 1, &[(2, 1), (4, 1), (5, 2)]),
            [vec![1], vec![], vec![2]]
        );
        // The first reached the result with that of the other client.
        assert_eq!(named(&[2, 5], 1, &[(4, 1), (5, 2)]), [vec![], vec![2]]);
        assert_eq!(
            named(&[2, 5, 6], 1, &[(2, 1), (4, 1), (6, 3)]),
            [vec![1], vec![], vec![2, 3]]
        );
        // The other client took the first back.
        assert_eq!(
            named(&[2, 3], 1, &[(2, 1), (1, 1), (3, 2)]),
            [vec![1], vec![], vec![2]]
        );
    }

    /// platform/results#Question put back and brought again by the test
    #[test]
    fn a_version_of_a_question_taken_back_before_the_test_brought_it_again_put_nothing_in_place() {
        let asked = asked(&[("itm_1", 2), ("itm_3", 3), ("itm_1", 1), ("tst_1", 2)]);
        let since = |item, version, with_test: Option<usize>| -> Vec<i32> {
            let with_test = with_test.map(|place| &asked[place]);
            let since = since_taken_back(&asked, (item, version), with_test);
            since.iter().map(|asked| asked.number).collect()
        };

        assert_eq!(since("itm_1", 2, Some(3)), [4]);
        assert_eq!(since("itm_2", 1, Some(3)), [1, 2, 3, 4]);
        // The result kept the second version, since the third could not score it.
        assert_eq!(since("itm_3", 2, Some(3)), [1, 2, 3, 4]);
        // Without a version of the test, one that follows may not have reached
        // the result yet.
        assert_eq!(since("itm_1", 2, None), [1, 2, 3, 4]);
    }
}
