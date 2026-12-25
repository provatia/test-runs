//! The cohort scores an examination states (`specs/platform/examinations`
//! "Cohort scoring settings", "Sources of a cohort score", and "Test
//! outcomes scored outside the kernel"): read from a request, checked
//! against the test the examination offers, and kept with the examination
//! as the API writes them.

use std::collections::{HashMap, HashSet};

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_kernel_client::{
    BaseType, Cardinality, Client, ContentDescription, ExternalScored, RequestError as KernelError,
    TestId,
};
use provatia_qti::{AssessmentSection, AssessmentTest, Identifier, SectionMember, TestPartSection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::estimates::Scale;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::decimals::of_hundredths;
use crate::examinations::held;
use crate::id::OrganizationId;
use crate::state::ApiState;

/// The member that holds an examination's cohort scores.
pub(crate) const COHORT_SCORES: &str = "cohort_scores";

provatia_api::named_values! {
    /// How a cohort score is computed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Method(
        "a method of a cohort score",
        "How a cohort score is computed: standardised over the cohort from a test outcome, or \
         the ability a two-parameter logistic model estimates from the items' parameters."
    ) {
        /// The source outcome standardised over the cohort.
        Standardised = "standardised",
        /// The ability a two-parameter logistic model estimates.
        Irt2pl = "irt_2pl",
    }
}

/// A cohort score an examination states, as the API writes it and the
/// database holds it. The members its method does not use are absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CohortScore {
    /// How it is computed.
    pub method: Method,
    /// The mean of its scale, of at most 2 decimals.
    pub mean: f64,
    /// The standard deviation of its scale, greater than 0 and of at most 2
    /// decimals.
    #[schema(exclusive_minimum = 0)]
    pub standard_deviation: f64,
    /// The test outcome it is written to, which the test declares
    /// `externalMachine`, of single cardinality and base type `float`.
    #[schema(value_type = String, min_length = 1, max_length = 1024)]
    pub target: Identifier,
    /// Of a `standardised` score, the test outcome, of single cardinality and
    /// base type `integer` or `float`, it standardises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub source: Option<Identifier>,
    /// Of an `irt_2pl` score, the item outcome variable whose default value
    /// is each item's discrimination a.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub discrimination: Option<Identifier>,
    /// Of an `irt_2pl` score, the item outcome variable whose default value
    /// is each item's difficulty b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub difficulty: Option<Identifier>,
    /// The test part or section whose attempts it covers, and whose items
    /// an ability uses; the whole test when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub items_of: Option<Identifier>,
}

impl CohortScore {
    /// The scale it is written on.
    #[must_use]
    pub const fn scale(&self) -> Scale {
        Scale {
            mean: self.mean,
            standard_deviation: self.standard_deviation,
        }
    }
}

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
    let mut fits = true;
    for (name, _) in wanted.iter().filter(|(_, given)| !given) {
        entry.fault(
            name,
            &format!("is required of a {} cohort score", method.name()),
        );
        fits = false;
    }
    for (name, _) in unwanted.iter().filter(|(_, given)| *given) {
        entry.fault(
            name,
            &format!("is not a member of a {} cohort score", method.name()),
        );
        fits = false;
    }
    if !fits {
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

/// The cohort scores `value`, as the database holds them.
///
/// # Panics
///
/// Panics if `value` holds no cohort scores, which only the settings of an examination write.
#[must_use]
pub fn from_database(value: Value) -> Vec<CohortScore> {
    serde_json::from_value(value).expect("the database holds cohort scores")
}

/// The test parts and sections of a test, with the identifiers of the item
/// references each holds at any depth.
#[derive(Debug, Default)]
pub struct Structure {
    /// The item references of each test part and section, by its identifier;
    /// `None` for one that holds sections in documents of their own, whose
    /// items the test's document does not name.
    pub parts: HashMap<String, Option<HashSet<String>>>,
}

impl Structure {
    /// The structure of the test that `document` holds, `None` when it is
    /// no test.
    #[must_use]
    pub fn of(document: &str) -> Option<Self> {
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
                SectionMember::Include(_) => None,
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
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of the request.
pub async fn structure_of(
    client: &Client,
    (test, version): (&TestId, u32),
) -> Result<Option<Structure>, KernelError> {
    let document = client.read_test_version(test, version).await?;
    Ok(document.and_then(|document| Structure::of(&String::from_utf8_lossy(&document))))
}

/// Checks `scores` against the version `version` of `test`, of the tenant
/// of `organization`: each target a test outcome declared `externalMachine`,
/// of single cardinality and base type `float`, and, when `every` holds, as
/// for a change of the scores, every test outcome the test declares `human`
/// or `externalMachine` some score's target, as [`untargeted`] states, which a
/// publication checks otherwise; each source a test outcome of single cardinality and base
/// type `integer` or `float`; and each `items_of` a test part or section
/// whose items the test's document names.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`, naming the member, as
/// `/cohort_scores/0/target`, or the outcome no score targets; returns the
/// kernel's refusal, or the failure of a request to it.
pub(crate) async fn check(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): (&TestId, u32),
    (scores, every): (&[CohortScore], bool),
) -> Result<(), ApiError> {
    let described = held::described(state, organization, (test, version)).await?;
    let structure = if scores.iter().any(|score| score.items_of.is_some()) {
        let client = kernel::client(state, organization).await?;
        let failed = |error: KernelError| kernel::failure(&error);
        structure_of(&client, (test, version))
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

/// The fault of each test outcome the test `described` declares `human` or
/// `externalMachine` that none of `scores` targets, since nothing else would
/// score it, named at `/cohort_scores`. An outcome `externalMachine` of a
/// test with an adaptive section is no fault, since the section's CAT engine
/// can set it: which outcomes it sets, no content names.
pub(crate) fn untargeted(
    described: &ContentDescription,
    scores: &[CohortScore],
) -> Vec<InvalidField> {
    let adaptive = !described.adaptive_sections.is_empty();
    described
        .outcomes
        .iter()
        .filter(|outcome| match outcome.external_scored {
            Some(ExternalScored::ExternalMachine) => !adaptive,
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

    // platform/examinations#Two scores of one outcome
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

    // platform/examinations#Scale of three decimals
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
        let scores = from_database(written.clone());
        assert_eq!(scores[0].method, Method::Irt2pl);
        assert_eq!(serde_json::to_value(&scores).expect("JSON"), written);
    }
}
