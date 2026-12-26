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
    BaseType, Cardinality, Client, ContentDescription, QtiIdentifier, RequestError, ResourceId,
    TestId, TimeLimits,
};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use utoipa::ToSchema;

use crate::content::outcome_labels::label_of;
use crate::examinations::needs::CandidateNeeds;
use crate::examinations::{DeviceCheck, breaks};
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
    /// The longest an attempt at it runs without additional time, in seconds;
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
    /// Its title, when it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) title: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) title: Option<String>,
}

/// A unit of a test that has a time limit: the test, a part, or a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct TimedUnit {
    /// Its QTI identifier.
    pub(crate) identifier: String,
    /// Its title, when it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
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
                title: part.title.clone(),
                sections: part
                    .sections
                    .iter()
                    .map(|section| OutlinedSection {
                        identifier: section.identifier.as_str().to_owned(),
                        title: Some(section.title.clone()),
                    })
                    .collect(),
            })
            .collect();
        Self {
            title: described.title.clone(),
            outcomes,
            parts,
            timed_units: timed_units(described),
            maximum_seconds: breaks::maximum_time(described, &BTreeMap::new(), None)
                .map(|time| time.as_secs()),
            candidate_needs: CandidateNeeds::of(described, &[]),
            device_check: fitting_device_check(described),
            shows_solutions: described.shows_solutions(),
        }
    }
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
    let unit = |identifier: &QtiIdentifier, title: Option<&String>, limits: &TimeLimits| {
        Some(TimedUnit {
            identifier: identifier.as_str().to_owned(),
            title: title.cloned(),
            maximum_seconds: limits.maximum_seconds?,
        })
    };
    let mut units = Vec::new();
    if let Some(test) = &described.structure {
        let title = Some(&described.title);
        units.push(unit(&described.qti_identifier, title, &test.time_limits));
        for part in &test.parts {
            units.push(unit(
                &part.identifier,
                part.title.as_ref(),
                &part.time_limits,
            ));
            units.extend(part.sections.iter().map(|section| {
                unit(
                    &section.identifier,
                    Some(&section.title),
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
    test: &ResourceId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM test_outlines WHERE test_id = $1")
        .bind(test.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_outline_holds_the_tests_outcomes_and_its_parts_and_sections() {
        let outcomes: Vec<serde_json::Value> = ["SCORE", "TWK", "TIU", "TKP"]
            .map(|identifier| {
                json!({
                    "identifier": identifier, "cardinality": "single", "base_type": "float",
                    "maximum": 550.0,
                })
            })
            .into();
        let sections: Vec<serde_json::Value> = [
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
            json!({
                "depth": 0, "identifier": identifier, "title": title, "time_limits": limits,
                "item_references": [],
            })
        })
        .into();
        let described: ContentDescription = serde_json::from_value(json!({
            "title": "SKD CPNS", "qti_identifier": "skd", "root": "rot_1", "path": "test.xml",
            "outcomes": outcomes,
            "structure": { "time_limits": { "maximum_seconds": 6_000.0 }, "shows_solutions": true, "parts": [{
                "identifier": "P1", "navigation_mode": "nonlinear", "submission_mode": "individual",
                "time_limits": {},
                "sections": sections,
            }] },
            "interactions": [], "context_variables": [], "adaptive_sections": [], "features": [], "items": [], "vendor_extensions": [], "plays_sound": false,
        }))
        .expect("a description");
        let outline = Outline::of(&described);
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
            json!([{ "identifier": "P1", "sections": [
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
            let parts: Vec<serde_json::Value> = ["P1", "P2"]
                .into_iter()
                .zip(parts)
                .map(|(identifier, limits)| {
                    json!({
                        "identifier": identifier, "navigation_mode": "nonlinear",
                        "submission_mode": "individual", "time_limits": limits,
                        "sections": [{
                            "depth": 0, "identifier": format!("{identifier}-S"), "title": "Moons",
                            "time_limits": section, "item_references": [],
                        }],
                    })
                })
                .collect();
            let described = json!({
                "title": "Planets", "qti_identifier": "planets", "root": "rot_1",
                "path": "test.xml", "outcomes": [], "interactions": [],
                "structure": { "time_limits": test, "shows_solutions": true, "parts": parts },
                "context_variables": [], "adaptive_sections": [], "features": [],
                "items": [], "vendor_extensions": [], "plays_sound": false,
            });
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
            let described = json!({
                "title": "Planets", "qti_identifier": "planets", "root": "rot_1",
                "path": "test.xml", "outcomes": [], "interactions": [interaction],
                "context_variables": [], "adaptive_sections": [], "features": [],
                "items": [], "vendor_extensions": [],
                "plays_sound": plays_sound,
            });
            let outline = Outline::of(&serde_json::from_value(described).expect("a description"));
            assert_eq!(outline.device_check, fitting, "{interaction} {plays_sound}");
        }
    }
}
