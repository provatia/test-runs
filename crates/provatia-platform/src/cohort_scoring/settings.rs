//! The cohort scores an examination states (`specs/platform/cohort-scoring`
//! "Cohort scoring settings", "Sources of a cohort score", and "Test outcomes
//! scored outside the kernel"): read from a request, checked against the test
//! the examination offers, and kept with the examination as the API writes
//! them.

use std::collections::{HashMap, HashSet};

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{
    BaseType, Cardinality, Client, ContentDescription, ExternalScored, RequestError as KernelError,
    TestId,
};
use provatia_qti::{AssessmentSection, AssessmentTest, Identifier, SectionMember, TestPartSection};

use super::ability_items::Unfit;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::decimals::of_hundredths;
use crate::examinations::offered_test::read_description;
use crate::examinations::{ExaminationSettings, needs};
use crate::id::OrganizationId;
use crate::state::ApiState;

/// The member that holds an examination's cohort scores.
const COHORT_SCORES: &str = "cohort_scores";

/// A member of a cohort score, and whether the request gives it.
type Given = (&'static str, bool);

/// The cohort scores the member `cohort_scores` of `members` states, when it
/// is present, each with a target of its own; each fault is recorded at the
/// member that holds it, as `/cohort_scores/0/source`. Their number is
/// bounded by the test outcomes the test declares `externalMachine`, one
/// for each score, which [`check`] holds them to, and before that by the
/// size of a request's body.
pub(crate) fn read(members: &mut Members<ApiError>) -> Option<Vec<CohortScore>> {
    let mut targets = HashSet::new();
    members.optional_each(COHORT_SCORES, .., |entry| {
        let score = read_one(entry)?;
        if targets.insert(score.target.clone()) {
            Some(score)
        } else {
            entry.fault("target", "must be the target of no other cohort score");
            None
        }
    })
}

/// The cohort score whose members `entry` holds.
fn read_one(entry: &mut Members<ApiError>) -> Option<CohortScore> {
    let method = entry.required("method", member::enumerated::<Method>);
    let mean = entry.required("mean", of_hundredths);
    let standard_deviation = entry.required("standard_deviation", |value| {
        of_hundredths(value)
            .ok()
            .filter(|deviation| *deviation > 0.0)
            .ok_or_else(|| "must be a number greater than 0 of at most 2 decimals".to_owned())
    });
    let target = entry.required("target", member::parsed::<Identifier>);
    let source = entry.optional("source", member::parsed::<Identifier>);
    let discrimination = entry.optional("discrimination", member::parsed::<Identifier>);
    let difficulty = entry.optional("difficulty", member::parsed::<Identifier>);
    let items_of = entry.optional("items_of", member::parsed::<Identifier>);
    if entry.has_faults() {
        return None;
    }
    let method = method?;
    let (wanted, unwanted): (&[Given], &[Given]) = match method {
        Method::Standardised => (
            &[("source", source.is_some())],
            &[
                ("discrimination", discrimination.is_some()),
                ("difficulty", difficulty.is_some()),
            ],
        ),
        Method::Irt2pl => (
            &[
                ("discrimination", discrimination.is_some()),
                ("difficulty", difficulty.is_some()),
            ],
            &[("source", source.is_some())],
        ),
    };
    for (name, _) in wanted.iter().filter(|(_, given)| !given) {
        entry.fault(
            name,
            &format!("is required of a {} cohort score", method.name()),
        );
    }
    for (name, _) in unwanted.iter().filter(|(_, given)| *given) {
        entry.fault(
            name,
            &format!("is not a member of a {} cohort score", method.name()),
        );
    }
    if entry.has_faults() {
        return None;
    }
    Some(CohortScore {
        method,
        mean: mean?,
        standard_deviation: standard_deviation?,
        target: target?,
        source,
        discrimination,
        difficulty,
        items_of,
    })
}

/// The test parts and sections of a test, with the identifiers of the item
/// references each holds at any depth.
#[derive(Debug, Default)]
pub struct Structure {
    /// The item references of each test part and section, by its identifier;
    /// `None` for one that holds sections in documents of their own, whose
    /// items the test's document does not name.
    pub(crate) parts: HashMap<String, Option<HashSet<String>>>,
}

impl Structure {
    /// The structure of the test that `document` holds, `None` when it is
    /// no test.
    pub(crate) fn of(document: &str) -> Option<Self> {
        let test = AssessmentTest::read(document).ok()?;
        let mut structure = Self::default();
        for part in &test.test_parts {
            let mut items = Some(HashSet::new());
            for section in &part.sections {
                match section {
                    TestPartSection::Section(section) => {
                        let held = structure.add(section);
                        if let (Some(items), Some(held)) = (&mut items, held) {
                            items.extend(held);
                        } else {
                            items = None;
                        }
                    }
                    TestPartSection::SectionRef(section) => {
                        structure.parts.insert(section.identifier.to_string(), None);
                        items = None;
                    }
                }
            }
            structure.parts.insert(part.identifier.to_string(), items);
        }
        Some(structure)
    }

    /// Adds `section` and the sections it holds, and returns the item
    /// references it holds, `None` where it holds a section in a document of
    /// its own.
    fn add(&mut self, section: &AssessmentSection) -> Option<HashSet<String>> {
        let mut items = Some(HashSet::new());
        for member in &section.members {
            let held = match member {
                SectionMember::ItemRef(item) => Some(HashSet::from([item.identifier.to_string()])),
                SectionMember::Section(nested) => self.add(nested),
                SectionMember::SectionRef(nested) => {
                    self.parts.insert(nested.identifier.to_string(), None);
                    None
                }
            };
            match (&mut items, held) {
                (Some(items), Some(held)) => items.extend(held),
                _ => items = None,
            }
        }
        self.parts
            .insert(section.identifier.to_string(), items.clone());
        items
    }
}

/// The structure of the version `version` of `test`, read with `client`;
/// `None` when its document is longer than the client reads alone, or holds
/// no test.
pub(crate) async fn structure_of(
    client: &Client,
    (test, version): (&TestId, u32),
) -> Result<Option<Structure>, KernelError> {
    let document = client.read_content_version(test, version).await?;
    Ok(document.and_then(|document| Structure::of(&String::from_utf8_lossy(&document))))
}

/// Checks the cohort scores of `settings`, of an examination of
/// `organization`, against its test: each target a test outcome declared
/// `externalMachine`, of single cardinality and base type `float`, and, when
/// `every` holds, as for a change of the scores, every test outcome the test
/// declares `human` or `externalMachine` some score's target, as
/// [`untargeted`] states, which a publication checks otherwise; each source a
/// test outcome of single cardinality and base type `integer` or `float`; and
/// each `items_of` a test part or section whose items the test's document
/// names.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`, naming the member, as
/// `/cohort_scores/0/target`, or the outcome no score targets; returns the
/// kernel's refusal, or the failure of a request to it.
pub(crate) async fn check(
    state: &ApiState,
    organization: OrganizationId,
    settings: &ExaminationSettings,
    every: bool,
) -> Result<(), ApiError> {
    let scores = &settings.cohort_scores;
    let (test, version) = settings.tested();
    let described = read_description(state, organization, settings).await?;
    let structure = if scores.iter().any(|score| score.items_of.is_some()) {
        let client = kernel::client(state, organization).await?;
        let failed = |error: KernelError| kernel::failure(&error);
        structure_of(&client, (&test, version))
            .await
            .map_err(failed)?
            .unwrap_or_default()
    } else {
        Structure::default()
    };
    let mut faults = if every {
        untargeted(&described, scores)
    } else {
        Vec::new()
    };
    for (index, score) in scores.iter().enumerate() {
        let at = |member: &str| json_pointer(&[COHORT_SCORES, &index.to_string(), member]);
        let target = &score.target;
        let written = described.outcome(target.as_str()).is_some_and(|outcome| {
            outcome.external_scored == Some(ExternalScored::ExternalMachine)
                && outcome.cardinality == Cardinality::Single
                && outcome.base_type == Some(BaseType::Float)
        });
        if !written {
            faults.push(InvalidField::new(
                at("target"),
                format!(
                    "must be a test outcome the test declares externalMachine, of single \
                     cardinality and base type float, which {target} is not"
                ),
            ));
        }
        if let Some(source) = &score.source {
            let numeric = described.outcome(source.as_str()).is_some_and(|outcome| {
                outcome.cardinality == Cardinality::Single
                    && matches!(outcome.base_type, Some(BaseType::Integer | BaseType::Float))
            });
            if !numeric {
                faults.push(InvalidField::new(
                    at("source"),
                    format!(
                        "must be a test outcome of single cardinality and base type integer or \
                         float, which {source} is not"
                    ),
                ));
            }
        }
        if let Some(part) = &score.items_of {
            match structure.parts.get(part.as_str()) {
                Some(Some(_)) => {}
                Some(None) => faults.push(InvalidField::new(
                    at("items_of"),
                    format!(
                        "names {part}, which holds sections in documents of their own, whose \
                         items the test's document does not name"
                    ),
                )),
                None => faults.push(InvalidField::new(
                    at("items_of"),
                    format!("must be a test part or section of the test, which {part} is not"),
                )),
            }
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// The fault of each of `unfit` at the cohort score it is of.
pub(crate) fn faults(unfit: Vec<Unfit>) -> impl Iterator<Item = InvalidField> {
    let unfit = unfit.into_iter();
    unfit.map(|(place, why)| {
        InvalidField::new(json_pointer(&[COHORT_SCORES, &place.to_string()]), why)
    })
}

/// The fault of each test outcome the test `described` declares `human` or
/// `externalMachine` that none of `scores` targets, since nothing else would
/// score it, named at `/cohort_scores`. A score that comes from elsewhere is
/// no fault, since staff give it, nor is an outcome `externalMachine` of a
/// test with an adaptive section, since the section's CAT engine can set it:
/// which outcomes it sets, no content names.
pub(crate) fn untargeted(
    described: &ContentDescription,
    scores: &[CohortScore],
) -> Vec<InvalidField> {
    let adaptive = !described.adaptive_sections.is_empty();
    described
        .outcomes
        .iter()
        .filter(|outcome| match outcome.external_scored {
            Some(ExternalScored::ExternalMachine) => {
                !adaptive && !needs::is_needed(described, outcome, scores)
            }
            Some(_) => true,
            None => false,
        })
        .filter(|outcome| {
            !scores
                .iter()
                .any(|score| score.target.as_str() == outcome.identifier.as_str())
        })
        .map(|outcome| {
            InvalidField::new(
                json_pointer(&[COHORT_SCORES]),
                format!(
                    "must have a score that targets {}, which the test declares scored outside it, \
                     and which nothing else would score",
                    outcome.identifier.as_str()
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const TEST: &str = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="T">
  <qti-test-part identifier="math" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="algebra" title="Algebra" visible="true">
      <qti-assessment-item-ref identifier="q1" href="q1.xml"/>
      <qti-assessment-section identifier="equations" title="Equations" visible="true">
        <qti-assessment-item-ref identifier="q2" href="q2.xml"/>
      </qti-assessment-section>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="reading" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="texts" title="Texts" visible="true">
      <qti-assessment-item-ref identifier="q3" href="q3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#;

    fn named(items: &[&str]) -> HashSet<String> {
        items.iter().map(|&item| item.to_owned()).collect()
    }

    #[test]
    fn each_part_and_section_holds_the_item_references_within_it() {
        let structure = Structure::of(TEST).expect("a test");
        assert_eq!(structure.parts["math"], Some(named(&["q1", "q2"])));
        assert_eq!(structure.parts["algebra"], Some(named(&["q1", "q2"])));
        assert_eq!(structure.parts["equations"], Some(named(&["q2"])));
        assert_eq!(structure.parts["reading"], Some(named(&["q3"])));
    }

    /// The cohort scores the body `body` gives, or the fields of their
    /// refusal.
    async fn read_of(body: &Value) -> Result<Vec<CohortScore>, Value> {
        let request = axum::extract::Request::builder()
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body.to_string()))
            .expect("a request");
        let mut members =
            <Members<ApiError> as axum::extract::FromRequest<()>>::from_request(request, &())
                .await
                .expect("members");
        let read = read(&mut members);
        match members.finish(read) {
            Ok(scores) => Ok(scores),
            Err(refused) => {
                let body = axum::response::IntoResponse::into_response(refused).into_body();
                let bytes = axum::body::to_bytes(body, usize::MAX)
                    .await
                    .expect("a body");
                let problem: Value = serde_json::from_slice(&bytes).expect("JSON");
                Err(serde_json::json!(
                    problem["errors"]
                        .as_array()
                        .expect("errors")
                        .iter()
                        .map(|error| error["field"].clone())
                        .collect::<Vec<_>>()
                ))
            }
        }
    }

    // platform/cohort-scoring#Two scores of one outcome
    #[tokio::test]
    async fn two_scores_of_one_outcome_are_refused_naming_the_second() {
        let score = |source: &str, target: &str| {
            serde_json::json!({
                "method": "standardised", "source": source, "mean": 500,
                "standard_deviation": 100, "target": target,
            })
        };
        let distinct = serde_json::json!({
            "cohort_scores": (0..22).map(|index| score("S", &format!("S{index}"))).collect::<Vec<_>>(),
        });
        assert_eq!(read_of(&distinct).await.map(|scores| scores.len()), Ok(22));

        let shared = serde_json::json!({
            "cohort_scores": [score("PU", "PU_STD"), score("PPU", "PU_STD")],
        });
        assert_eq!(
            read_of(&shared).await.map(|scores| scores.len()),
            Err(serde_json::json!(["/cohort_scores/1/target"]))
        );
    }

    #[tokio::test]
    async fn a_source_that_is_no_identifier_is_named_once() {
        let body = serde_json::json!({ "cohort_scores": [{
            "method": "standardised", "source": 5, "target": "PU_STD",
            "mean": 500, "standard_deviation": 100,
        }] });
        assert_eq!(
            read_of(&body).await.map(|scores| scores.len()),
            Err(serde_json::json!(["/cohort_scores/0/source"]))
        );
    }

    // platform/cohort-scoring#Scale of three decimals
    #[tokio::test]
    async fn a_scale_of_more_than_two_decimals_is_refused_naming_its_member() {
        let scale = |mean: f64, standard_deviation: f64| {
            serde_json::json!({ "cohort_scores": [{
                "method": "standardised", "source": "PU", "target": "PU_STD",
                "mean": mean, "standard_deviation": standard_deviation,
            }] })
        };
        for (mean, deviation, refused) in [
            (500.125, 100.0, "/cohort_scores/0/mean"),
            (525.5, 68.625, "/cohort_scores/0/standard_deviation"),
            (525.5, 0.0, "/cohort_scores/0/standard_deviation"),
        ] {
            assert_eq!(
                read_of(&scale(mean, deviation))
                    .await
                    .map(|scores| scores.len()),
                Err(serde_json::json!([refused]))
            );
        }
        assert_eq!(
            read_of(&scale(525.5, 68.62))
                .await
                .map(|scores| scores.len()),
            Ok(1)
        );
    }

    #[test]
    fn a_score_is_kept_as_the_api_writes_it() {
        let written = serde_json::json!([{
            "method": "irt_2pl",
            "mean": 500.0,
            "standard_deviation": 100.0,
            "target": "THETA",
            "discrimination": "IRT_A",
            "difficulty": "IRT_B",
            "items_of": "math",
        }]);
        let scores: Vec<CohortScore> =
            serde_json::from_value(written.clone()).expect("cohort scores");
        assert_eq!(scores[0].method, Method::Irt2pl);
        assert_eq!(serde_json::to_value(&scores).expect("JSON"), written);
    }
}
