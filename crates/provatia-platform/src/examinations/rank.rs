//! The rank an examination states (`specs/platform/examinations` "Rank of
//! an examination"): the outcomes its entries are ranked by, in order,
//! whether its candidates read their rank, and the cut it may state ("Cut
//! of a rank"); read from a request, checked against the test the
//! examination offers, and kept with the examination as the API writes it.

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_kernel_client::{BaseType, Cardinality, ContentDescription, TestId};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::held;
use crate::api::problem::ApiError;
use crate::id::OrganizationId;
use crate::state::ApiState;
use crate::text::bounded;

/// The member that holds an examination's rank.
pub(crate) const RANK: &str = "rank";

/// The outcomes a rank compares at most.
const MAX_RANK_OUTCOMES: usize = 5;

/// The places of a cut at most.
const MAX_CUT_PLACES: u32 = 1_000_000;

/// The multiple of a cut's places at most, in hundredths.
const MAX_CUT_MULTIPLE_HUNDREDTHS: u32 = 10_000;

/// The characters of a cut's label at most.
const MAX_CUT_LABEL_CHARACTERS: usize = 200;

/// How an examination ranks its entries, as the API writes it and the
/// database holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Rank {
    /// The test outcomes of single cardinality and base type `integer` or
    /// `float` that the test version declares, 1 to 5, in the order they
    /// are compared, each later one breaking the ties of those before.
    #[schema(value_type = Vec<String>, min_items = 1, max_items = 5, min_length = 1, max_length = 1024)]
    pub outcomes: Vec<Identifier>,
    /// Whether its candidates read their rank, from the close; false where
    /// they read `nothing`.
    pub shown_to_candidates: bool,
    /// The cut that passes a multiple of the places to the next stage, if
    /// the rank states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub cut: Option<Cut>,
}

/// The cut of a rank (`specs/platform/results` "Cut by rank"): an entry is
/// within it when fewer eligible entries rank above it than the places
/// times the multiple, rounded down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Cut {
    /// The places of the stage, from 1 to 1,000,000.
    #[schema(minimum = 1, maximum = 1_000_000)]
    pub places: u32,
    /// The multiple of the places that passes, from 1 to 100 with at most 2
    /// decimals.
    #[schema(value_type = f64, minimum = 1, maximum = 100, multiple_of = 0.01)]
    pub multiple: Multiple,
    /// The rule of the testing programme the cut applies, 1 to 200
    /// characters, none a control character.
    #[schema(min_length = 1, max_length = 200)]
    pub label: String,
    /// A test outcome of single cardinality and base type `boolean` that a
    /// result holds true to be within the cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 1024)]
    pub eligible: Option<Identifier>,
}

impl Cut {
    /// How many eligible entries may rank above an entry within the cut:
    /// the places times the multiple, rounded down.
    #[must_use]
    pub fn bound(&self) -> u64 {
        u64::from(self.places) * u64::from(self.multiple.hundredths) / 100
    }
}

/// A multiple of a cut's places, held in hundredths so that it is exact,
/// and written as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Multiple {
    hundredths: u32,
}

impl Multiple {
    /// The multiple `value`, when it is from 1 to 100 with at most 2
    /// decimals.
    #[must_use]
    pub fn of(value: f64) -> Option<Self> {
        let scaled = value * 100.0;
        let hundredths = scaled.round();
        ((scaled - hundredths).abs() < 1e-6
            && (100.0..=f64::from(MAX_CUT_MULTIPLE_HUNDREDTHS)).contains(&hundredths))
        .then_some(Self {
            // Within 100 and 10,000, so whole and positive.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            hundredths: hundredths as u32,
        })
    }
}

impl Serialize for Multiple {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(f64::from(self.hundredths) / 100.0)
    }
}

impl<'de> Deserialize<'de> for Multiple {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        Self::of(value).ok_or_else(|| serde::de::Error::custom("a multiple from 1 to 100"))
    }
}

/// A change of an examination's rank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RankChange {
    /// The rank it states from now on.
    To(Rank),
    /// It ranks no entry.
    Removed,
}

/// The rank the member `rank` of `members` states, when it is present;
/// each fault is recorded at the member that holds it, as `/rank/outcomes`.
pub(crate) fn read(members: &mut Members<ApiError>) -> Option<Rank> {
    members.optional_object(RANK, |rank| {
        let outcomes = rank.required("outcomes", |value| {
            value
                .as_array()
                .filter(|outcomes| (1..=MAX_RANK_OUTCOMES).contains(&outcomes.len()))
                .ok_or_else(|| {
                    format!("must be an array of 1 to {MAX_RANK_OUTCOMES} outcome identifiers")
                })?
                .iter()
                .enumerate()
                .map(|(position, outcome)| {
                    member::parsed::<Identifier>(outcome)
                        .map_err(|detail| format!("[{position}] {detail}"))
                })
                .collect::<Result<Vec<_>, _>>()
        });
        let shown_to_candidates = rank.required("shown_to_candidates", member::boolean);
        let cut = rank.optional_object("cut", |cut| {
            let places = cut.required("places", |value| {
                value
                    .as_u64()
                    .and_then(|places| u32::try_from(places).ok())
                    .filter(|places| (1..=MAX_CUT_PLACES).contains(places))
                    .ok_or_else(|| format!("must be a whole number from 1 to {MAX_CUT_PLACES}"))
            });
            let multiple = cut.required("multiple", |value| {
                value
                    .as_f64()
                    .and_then(Multiple::of)
                    .ok_or_else(|| "must be a number from 1 to 100 with at most 2 decimals".into())
            });
            let label = cut.required("label", label);
            let eligible = cut.optional("eligible", member::parsed::<Identifier>);
            Some(Cut {
                places: places?,
                multiple: multiple?,
                label: label?,
                eligible,
            })
        });
        Some(Rank {
            outcomes: outcomes?,
            shown_to_candidates: shown_to_candidates?,
            cut,
        })
    })
}

/// Reads the label of a cut: text of one line, which the database holds
/// in JSON, which takes no U+0000.
fn label(value: &Value) -> Result<String, String> {
    bounded(&member::string(value)?, MAX_CUT_LABEL_CHARACTERS).map_err(|error| error.to_string())
}

/// The change of the member `rank` of a merge patch `members`, when it is
/// present: `null` removes the rank.
pub(crate) fn read_change(members: &mut Members<ApiError>) -> Option<RankChange> {
    if members.optional(RANK, |value| Ok(value.is_null())) == Some(true) {
        return Some(RankChange::Removed);
    }
    read(members).map(RankChange::To)
}

/// The rank `value`, as the database holds it.
///
/// # Panics
///
/// Panics if `value` holds no rank, which only the settings of an
/// examination write.
#[must_use]
pub fn from_database(value: Option<Value>) -> Option<Rank> {
    value.map(|value| serde_json::from_value(value).expect("the database holds a rank"))
}

/// Checks `rank` against the version `version` of `test`, of the tenant of
/// `organization`, as [`not_numeric`] and [`not_boolean`] do.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`, naming the member; answers as
/// [`held::described`].
pub(crate) async fn check(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): (&TestId, u32),
    rank: Option<&Rank>,
) -> Result<(), ApiError> {
    let Some(rank) = rank else {
        return Ok(());
    };
    let described = held::described(state, organization, (test, version)).await?;
    let mut faults = not_numeric(&described, rank);
    faults.extend(not_boolean(&described, rank));
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// The fault of each outcome of `rank` that the test `described` does not
/// declare at test level with single cardinality and a numeric base type,
/// named as `/rank/outcomes/0`.
fn not_numeric(described: &ContentDescription, rank: &Rank) -> Vec<InvalidField> {
    rank.outcomes
        .iter()
        .enumerate()
        .filter(|(_, outcome)| {
            described.outcome(outcome.as_str()).is_none_or(|declared| {
                declared.cardinality != Cardinality::Single
                    || !matches!(
                        declared.base_type,
                        Some(BaseType::Integer | BaseType::Float)
                    )
            })
        })
        .map(|(index, outcome)| {
            InvalidField::new(
                json_pointer(&[RANK, "outcomes", &index.to_string()]),
                format!(
                    "must be a test outcome of single cardinality and base type integer or float \
                     the test declares, which {outcome} is not"
                ),
            )
        })
        .collect()
}

/// The fault of the outcome a cut of `rank` names as `eligible`, where the
/// test `described` does not declare it at test level with single
/// cardinality and base type `boolean`, named as `/rank/cut/eligible`.
fn not_boolean(described: &ContentDescription, rank: &Rank) -> Option<InvalidField> {
    let eligible = rank.cut.as_ref()?.eligible.as_ref()?;
    described
        .outcome(eligible.as_str())
        .is_none_or(|declared| {
            declared.cardinality != Cardinality::Single
                || declared.base_type != Some(BaseType::Boolean)
        })
        .then(|| {
            InvalidField::new(
                json_pointer(&[RANK, "cut", "eligible"]),
                format!(
                    "must be a test outcome of single cardinality and base type boolean the \
                     test declares, which {eligible} is not"
                ),
            )
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_rank_is_kept_as_the_api_writes_it() {
        let written = json!({ "outcomes": ["SCORE", "TKP"], "shown_to_candidates": true });
        let rank = from_database(Some(written.clone()));
        assert_eq!(
            rank.as_ref().map(|rank| rank.outcomes.len()),
            Some(2),
            "{rank:?}"
        );
        assert_eq!(serde_json::to_value(&rank).expect("JSON"), written);
    }

    #[test]
    fn a_cut_is_kept_as_the_api_writes_it() {
        let written = json!({
            "outcomes": ["SCORE"],
            "shown_to_candidates": true,
            "cut": { "places": 7, "multiple": 1.5, "label": "1.5 × kebutuhan", "eligible": "LULUS" },
        });
        let rank = from_database(Some(written.clone()));
        assert_eq!(
            rank.as_ref()
                .and_then(|rank| rank.cut.as_ref())
                .map(Cut::bound),
            Some(10)
        );
        assert_eq!(serde_json::to_value(&rank).expect("JSON"), written);
    }

    #[test]
    fn a_label_is_one_line_of_1_to_200_characters() {
        assert_eq!(
            label(&json!("3 × kebutuhan")),
            Ok("3 × kebutuhan".to_owned())
        );
        for refused in [
            json!(""),
            json!("a".repeat(201)),
            json!("a\u{0}b"),
            json!("a\nb"),
            json!(3),
        ] {
            assert!(label(&refused).is_err(), "{refused}");
        }
    }

    /// platform/results#Multiple that leaves a fraction
    #[test]
    fn a_multiple_of_hundredths_is_exact_and_one_of_thousandths_is_none() {
        assert_eq!(
            Multiple::of(1.13).map(|multiple| multiple.hundredths),
            Some(113)
        );
        assert_eq!(Multiple::of(1.125), None);
        assert_eq!(Multiple::of(0.99), None);
        assert_eq!(Multiple::of(100.01), None);
        let cut = |places, multiple| Cut {
            places,
            multiple: Multiple::of(multiple).expect("a multiple"),
            label: "rule".to_owned(),
            eligible: None,
        };
        assert_eq!(cut(7, 1.5).bound(), 10);
        assert_eq!(cut(2, 3.0).bound(), 6);
        assert_eq!(cut(1_000_000, 100.0).bound(), 100_000_000);
    }
}
