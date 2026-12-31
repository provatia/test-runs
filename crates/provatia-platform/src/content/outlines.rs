//! The outline of a test version: its test-level outcome declarations, its
//! test parts and sections, those of them with a time limit, what it needs of
//! each candidate, and the device check that fits it, by which a staff member
//! who reads no content sets up an examination (`specs/platform/access` "Tests
//! named without their content" and "What a test needs of each candidate", and
//! `specs/platform/admission` "Device check that fits a test"). A version
//! never changes, so its outline is asked of the kernel once, the first time a
//! list of tests shows it, and kept: a list then asks the kernel for its page
//! of tests alone, however many tests it shows. The module owns the table
//! `test_outlines`.

use std::collections::BTreeMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::QuestionKind;
use provatia_kernel_client::{
    BaseType, Cardinality, Client, ContentDescription, ContentId, PartStructureDescription,
    RequestError, TestId, TimeLimitsSeconds,
};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use utoipa::ToSchema;

use crate::content::outcome_labels::{label_of, shortened};
use crate::examinations::DeviceCheck;
use crate::examinations::needs::CandidateNeeds;
use crate::examinations::test_times::TestTimes;
use crate::id::OrganizationId;
use crate::kernel::REQUESTS_AT_ONCE;

/// The outline of a test version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[schema(as = TestOutline)]
pub(crate) struct Outline {
    /// The title of the version.
    pub(crate) title: String,
    /// The outcome variables the test declares at test level, in order.
    pub(crate) outcomes: Vec<DeclaredOutcome>,
    /// Its test parts, in order.
    pub(crate) parts: Vec<OutlinedPart>,
    /// The units of it that have a time limit, to which an entry can add time
    /// of its own: the test itself, then its parts and sections in order.
    pub(crate) timed_units: Vec<TimedUnit>,
    /// The longest an attempt at it runs without additional time, in seconds,
    /// that of a candidate who takes every part where they choose among them;
    /// absent where nothing limits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    pub(crate) maximum_seconds: Option<u64>,
    /// What it needs of each candidate beside their answers, without the
    /// scores that a cohort score of its template sets.
    pub(crate) candidate_needs: CandidateNeeds,
    /// The device check that fits the test, which an examination of it
    /// states as any other: `sound_and_microphone` where a question of it
    /// records a spoken answer, `sound` where it plays a sound and records
    /// none, and `none` otherwise. What a portable custom interaction plays
    /// does not count, since its document does not say.
    pub(crate) device_check: DeviceCheck,
    /// Whether the test lets a review show the solution of any of its
    /// questions; where it does not, its candidates read none, whatever an
    /// examination states.
    pub(crate) shows_solutions: bool,
    /// Whether a section of it presents some of its members alone, so that
    /// chance chooses which items a candidate is given.
    draws_items: bool,
}

/// An outcome variable a test declares.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct DeclaredOutcome {
    /// Its identifier.
    pub(crate) identifier: String,
    /// What the test says it means, its `interpretation`, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) label: Option<String>,
    /// How many values it holds.
    #[schema(value_type = String)]
    pub(crate) cardinality: Cardinality,
    /// The type of its values; absent for a record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false)]
    pub(crate) base_type: Option<BaseType>,
    /// The greatest value it normally takes, when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) maximum: Option<f64>,
}

/// A test part, with its sections.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct OutlinedPart {
    /// Its QTI identifier.
    pub(crate) identifier: String,
    /// Its title, or those of its outermost sections where it declares none.
    pub(crate) title: String,
    /// Its sections, those held by another section included, in document
    /// order.
    pub(crate) sections: Vec<OutlinedSection>,
}

/// A section of a test part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct OutlinedSection {
    /// Its QTI identifier.
    pub(crate) identifier: String,
    /// Its title.
    pub(crate) title: String,
}

/// A unit of a test that has a time limit: the test, a part, or a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct TimedUnit {
    /// Its QTI identifier.
    pub(crate) identifier: String,
    /// Its title; that of a test part that declares none holds those of its
    /// outermost sections.
    title: String,
    /// The seconds it allows.
    maximum_seconds: f64,
}

impl Outline {
    /// The outline of the test `described` describes, from its outcomes
    /// and its structure.
    pub(crate) fn of(described: &ContentDescription) -> Self {
        let outcomes = described
            .outcomes
            .iter()
            .map(|outcome| DeclaredOutcome {
                identifier: outcome.identifier.as_str().to_owned(),
                label: label_of(outcome),
                cardinality: outcome.cardinality,
                base_type: outcome.base_type,
                maximum: outcome.maximum,
            })
            .collect();
        let parts = described
            .structure
            .iter()
            .flat_map(|test| &test.parts)
            .map(|part| OutlinedPart {
                identifier: part.identifier.as_str().to_owned(),
                title: title_of(part),
                sections: part
                    .sections
                    .iter()
                    .map(|section| OutlinedSection {
                        identifier: section.identifier.as_str().to_owned(),
                        title: section.title.clone(),
                    })
                    .collect(),
            })
            .collect();
        Self {
            title: described.title.clone(),
            outcomes,
            parts,
            timed_units: timed_units(described),
            maximum_seconds: (TestTimes::of(described).maximum_of_all()).map(|time| time.as_secs()),
            candidate_needs: CandidateNeeds::of(described, &[]),
            device_check: fitting_device_check(described),
            shows_solutions: described.shows_solutions(),
            draws_items: (described.structure.iter().flat_map(|test| &test.parts)).any(draws),
        }
    }
}

/// Whether a section of `part` presents fewer than all of its members, the
/// items and the sections that it holds itself.
fn draws(part: &PartStructureDescription) -> bool {
    (part.sections.iter().enumerate()).any(|(place, section)| {
        let within = part.sections[place + 1..].iter();
        let within = within.take_while(|later| later.depth > section.depth);
        let held = within.filter(|later| later.depth == section.depth + 1);
        let members = section.item_references.len() + held.count();
        let presented = section.presented.map(usize::try_from);
        presented.is_some_and(|presented| presented.is_ok_and(|presented| presented < members))
    })
}

/// The title of `part`, or those of its outermost sections where it declares
/// none, for staff.
pub(crate) fn title_of(part: &PartStructureDescription) -> String {
    part.title.clone().unwrap_or_else(|| {
        let sections = part.sections.iter().filter(|section| section.depth == 0);
        titled_by(sections.map(|section| section.title.as_str()))
    })
}

/// As [`title_of`], for candidates, who are not told of a section that is not
/// visible; `None` where that leaves none.
pub(crate) fn title_seen(part: &PartStructureDescription) -> Option<String> {
    let sections = part.sections.iter().filter(|section| section.depth == 0);
    let mut seen = (sections.filter(|section| section.visible))
        .map(|section| section.title.as_str())
        .peekable();
    (part.title.clone()).or_else(|| seen.peek().is_some().then(|| titled_by(seen)))
}

/// What a test part without a title of its own is called, which has sections
/// of these `titles`.
pub(crate) fn titled_by<'a>(titles: impl Iterator<Item = &'a str>) -> String {
    shortened(&titles.collect::<Vec<_>>().join(", "))
}

/// The device check that fits the test `described` describes.
fn fitting_device_check(described: &ContentDescription) -> DeviceCheck {
    if QuestionKind::of_content(&described.interactions).contains(&QuestionKind::Spoken) {
        DeviceCheck::SoundAndMicrophone
    } else if described.plays_sound {
        DeviceCheck::Sound
    } else {
        DeviceCheck::None
    }
}

/// The units of the test `described` describes that have a time limit: the
/// test, and then each part followed by its sections.
pub(crate) fn timed_units(described: &ContentDescription) -> Vec<TimedUnit> {
    let unit = |identifier: &str, title: &str, limits: &TimeLimitsSeconds| {
        Some(TimedUnit {
            identifier: identifier.to_owned(),
            title: title.to_owned(),
            maximum_seconds: limits.maximum_seconds?,
        })
    };
    let mut units = Vec::new();
    if let Some(test) = &described.structure {
        let title = &described.title;
        units.push(unit(&described.qti_identifier, title, &test.time_limits));
        for part in &test.parts {
            units.push(unit(
                part.identifier.as_str(),
                &title_of(part),
                &part.time_limits,
            ));
            units.extend(part.sections.iter().map(|section| {
                unit(
                    section.identifier.as_str(),
                    &section.title,
                    &section.time_limits,
                )
            }));
        }
    }
    units.into_iter().flatten().collect()
}

/// A test, as the kernel identifies it, and the number of a version.
pub(crate) type TestVersion = (TestId, u32);

/// The outline of each of `versions`, of `organization`, as the organisation
/// `transaction` acts for keeps it; one not kept is left out.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    versions: &[TestVersion],
) -> Result<BTreeMap<TestVersion, Outline>, sqlx::Error> {
    let (tests, numbers) = parameters(versions);
    let rows: Vec<(String, i32, Json<Outline>)> = sqlx::query_as(
        "SELECT test_id, version, outline FROM test_outlines
         WHERE (test_id, version) IN (SELECT * FROM unnest($1::text[], $2::integer[]))",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(test, version, Json(outline))| (stored(test, version), outline))
        .collect())
}

/// The titles of `versions`, as [`list`] finds their outlines, of which it
/// reads nothing else.
pub(crate) async fn list_titles(
    transaction: &mut PgConnection,
    versions: &[TestVersion],
) -> Result<BTreeMap<TestVersion, String>, sqlx::Error> {
    let (tests, numbers) = parameters(versions);
    let rows: Vec<(String, i32, String)> = sqlx::query_as(
        "SELECT test_id, version, outline ->> 'title' FROM test_outlines
         WHERE (test_id, version) IN (SELECT * FROM unnest($1::text[], $2::integer[]))",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(test, version, title)| (stored(test, version), title))
        .collect())
}

/// The tests and the numbers of `versions`, as a statement takes them.
fn parameters(versions: &[TestVersion]) -> (Vec<&str>, Vec<i32>) {
    versions
        .iter()
        .map(|(test, version)| (test.as_str(), i32::try_from(*version).unwrap_or(i32::MAX)))
        .unzip()
}

/// The version `version` of `test`, as a row holds them.
fn stored(test: String, version: i32) -> TestVersion {
    let version = u32::try_from(version).expect("a version is positive");
    (TestId::from(test), version)
}

/// Asks the kernel, with `client`, for the outline of each of `versions`:
/// its description, [`REQUESTS_AT_ONCE`] at a time.
pub(crate) async fn read(
    client: &Client,
    versions: &[TestVersion],
) -> Result<Vec<(TestVersion, Outline)>, RequestError> {
    let reads: Vec<_> = versions
        .iter()
        .map(|(test, version)| read_one(client, (test, *version)))
        .collect();
    stream::iter(reads)
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}

/// The outline of the version `version` of `test`, read with `client`.
async fn read_one(
    client: &Client,
    (test, version): (&TestId, u32),
) -> Result<(TestVersion, Outline), RequestError> {
    let described = client.describe_content_version(test, version).await?;
    Ok(((test.clone(), version), Outline::of(&described)))
}

/// Keeps `outlines` for the organisation `organization`, which
/// `transaction` acts for; one kept already stays as it is.
///
/// # Panics
///
/// Panics if an outline cannot be written as JSON, which none of finite
/// numbers fails to be.
pub(crate) async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    outlines: &[(TestVersion, Outline)],
) -> Result<(), sqlx::Error> {
    if outlines.is_empty() {
        return Ok(());
    }
    let tests: Vec<&str> = outlines
        .iter()
        .map(|((test, _), _)| test.as_str())
        .collect();
    let versions: Vec<i32> = outlines
        .iter()
        .map(|((_, version), _)| i32::try_from(*version).unwrap_or(i32::MAX))
        .collect();
    let kept: Vec<serde_json::Value> = outlines
        .iter()
        .map(|(_, outline)| serde_json::to_value(outline).expect("an outline is written as JSON"))
        .collect();
    sqlx::query(
        "INSERT INTO test_outlines (organization_id, test_id, version, outline)
         SELECT $1, * FROM unnest($2::text[], $3::integer[], $4::jsonb[])
         ON CONFLICT DO NOTHING",
    )
    .bind(organization)
    .bind(&tests)
    .bind(&versions)
    .bind(&kept)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Deletes the outlines of every version of `test`, which the kernel no
/// longer holds.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    test: &ContentId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM test_outlines WHERE test_id = $1")
        .bind(test.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn an_outline_holds_the_tests_outcomes_and_its_parts_and_sections() {
        let outcomes: Vec<Value> = ["SCORE", "TWK", "TIU", "TKP"]
            .map(|identifier| {
                json!({
                    "identifier": identifier, "cardinality": "single", "base_type": "float",
                    "maximum": 550.0,
                })
            })
            .into();
        let sections: Vec<Value> = [
            ("TWK", "Tes Wawasan Kebangsaan"),
            ("TIU", "Tes Intelegensia Umum"),
            ("TKP", "Tes Karakteristik Pribadi"),
        ]
        .map(|(identifier, title)| {
            let limits = if identifier == "TKP" {
                json!({ "maximum_seconds": 2_550.0 })
            } else {
                json!({})
            };
            json!({ "identifier": identifier, "title": title, "time_limits": limits })
        })
        .into();
        let described = answer(
            "ContentDescription",
            json!({
                "title": "SKD CPNS", "qti_identifier": "skd", "outcomes": outcomes,
                "structure": {
                    "time_limits": { "maximum_seconds": 6_000.0 }, "shows_solutions": true,
                    "parts": [{
                        "identifier": "P1", "navigation_mode": "nonlinear", "sections": sections,
                    }],
                },
            }),
        );
        let outline = Outline::of(&serde_json::from_value(described).expect("a description"));
        assert_eq!(outline.title, "SKD CPNS");
        let written = serde_json::to_value(&outline).expect("an outline is written");
        assert_eq!(
            written["outcomes"]
                .as_array()
                .expect("the outcomes")
                .iter()
                .map(|outcome| outcome["identifier"].clone())
                .collect::<Vec<_>>(),
            ["SCORE", "TWK", "TIU", "TKP"]
        );
        assert_eq!(
            written["outcomes"][1],
            json!({ "identifier": "TWK", "cardinality": "single", "base_type": "float", "maximum": 550.0 })
        );
        assert_eq!(
            written["parts"],
            json!([{ "identifier": "P1",
                "title": "Tes Wawasan Kebangsaan, Tes Intelegensia Umum, Tes Karakteristik Pribadi",
                "sections": [
                { "identifier": "TWK", "title": "Tes Wawasan Kebangsaan" },
                { "identifier": "TIU", "title": "Tes Intelegensia Umum" },
                { "identifier": "TKP", "title": "Tes Karakteristik Pribadi" },
            ] }])
        );
        assert_eq!(
            written["timed_units"],
            json!([
                { "identifier": "skd", "title": "SKD CPNS", "maximum_seconds": 6_000.0 },
                { "identifier": "TKP", "title": "Tes Karakteristik Pribadi", "maximum_seconds": 2_550.0 },
            ])
        );
        assert_eq!(written["maximum_seconds"], json!(6_000));
        assert_eq!(written["shows_solutions"], json!(true));
        assert_eq!(
            serde_json::from_value::<Outline>(written).expect("the stored form reads"),
            outline
        );
    }

    /// A section draws where its selection leaves out one of the items and the
    /// sections that it holds itself.
    #[test]
    fn a_test_draws_items_where_a_section_presents_some_of_its_members() {
        let section = |depth: u32, items: usize, presented: Option<i32>| {
            let mut section = json!({
                "depth": depth, "identifier": "S", "title": "S", "time_limits": {},
                "item_references": vec!["ITEM"; items],
            });
            if let Some(presented) = presented {
                section["presented"] = json!(presented);
            }
            section
        };
        let draws = |sections: Vec<Value>| {
            let described = answer(
                "ContentDescription",
                json!({
                    "title": "Mars", "qti_identifier": "mars",
                    "structure": { "parts": [{ "identifier": "P1", "sections": sections }] },
                }),
            );
            Outline::of(&serde_json::from_value(described).expect("a description")).draws_items
        };
        assert!(!draws(vec![section(0, 2, None)]));
        assert!(!draws(vec![section(0, 2, Some(2)), section(0, 1, None)]));
        assert!(draws(vec![section(0, 1, None), section(0, 2, Some(1))]));
        let holding = |drawn| {
            vec![
                section(0, 1, Some(drawn)),
                section(1, 1, None),
                section(2, 4, None),
            ]
        };
        assert!(!draws(holding(2)));
        assert!(draws(holding(1)));
    }

    /// platform/access#Invigilator reading how long tests last
    #[test]
    fn an_outline_says_the_longest_an_attempt_runs_where_the_test_or_each_part_has_a_time_limit() {
        let minutes = |minutes: f64| json!({ "maximum_seconds": minutes * 60.0 });
        for (test, parts, section, longest) in [
            (
                minutes(90.0),
                [json!({}), json!({})],
                json!({}),
                Some(5_400),
            ),
            (
                json!({}),
                [minutes(30.0), minutes(45.0)],
                json!({}),
                Some(4_500),
            ),
            (json!({}), [minutes(30.0), json!({})], json!({}), None),
            (json!({}), [json!({}), json!({})], minutes(10.0), None),
        ] {
            let parts: Vec<Value> = parts
                .into_iter()
                .map(|limits| {
                    json!({ "time_limits": limits, "sections": [{ "time_limits": section }] })
                })
                .collect();
            let described = answer(
                "ContentDescription",
                json!({ "structure": { "time_limits": test, "parts": parts } }),
            );
            let outline = Outline::of(&serde_json::from_value(described).expect("a description"));
            assert_eq!(outline.maximum_seconds, longest);
        }
    }

    /// platform/admission#Checks that fit four tests
    #[test]
    fn a_test_asks_for_the_microphone_where_it_records_and_for_sound_where_it_plays() {
        const SPOKEN: &str = "qti-portable-custom-interaction:urn:provatia:interaction:recording";
        for (interaction, plays_sound, fitting) in [
            (SPOKEN, true, DeviceCheck::SoundAndMicrophone),
            (SPOKEN, false, DeviceCheck::SoundAndMicrophone),
            ("qti-media-interaction", true, DeviceCheck::Sound),
            ("qti-choice-interaction", false, DeviceCheck::None),
        ] {
            let described = answer(
                "ContentDescription",
                json!({ "interactions": [interaction], "plays_sound": plays_sound }),
            );
            let outline = Outline::of(&serde_json::from_value(described).expect("a description"));
            assert_eq!(outline.device_check, fitting, "{interaction} {plays_sound}");
        }
    }
}
