//! The stored form of a result's revisions, of types of its own, apart from
//! the API's, with the version of the form, which a later release reads to tell
//! an older form apart.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use provatia_qti::binding::to_json;
use provatia_qti::{Cardinality, Identifier, OutcomeDeclaration};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    AttemptResult, ItemInAnnulment, ItemProcessing, ItemResult, OutcomeScore, RescoringTakenIn,
    ResultStatus, RevisionChange, RevisionReason, entity_tag,
};
use crate::api::problem::ApiError;
use crate::attempts::recorded;
use crate::attempts::reevaluation::LeftOut;
use crate::attempts::session::AttemptSession;
use crate::deliveries::ItemVersion;
use crate::id::{AttemptId, DeliveryId, ItemId, ResultId};

/// The version of the stored form of a revision's content that this build
/// writes and reads.
const FORM_VERSION: u32 = 1;

/// What a revision of a result records.
#[derive(sqlx::FromRow)]
pub(super) struct Recorded {
    pub(super) status: ResultStatus,
    #[sqlx(json)]
    pub(super) content: StoredContent,
    #[sqlx(json)]
    pub(super) items: Scorings,
}

/// What scoring gave of each item the attempt was given, by its key, `None`
/// for one that the result no longer holds.
type Scorings = BTreeMap<String, Option<StoredScoring>>;

/// The current revision of a result as stored, by its number, with the
/// result's identifier.
#[derive(sqlx::FromRow)]
pub(super) struct Current {
    pub(super) result_id: Uuid,
    pub(super) revision: i32,
    #[sqlx(flatten)]
    pub(super) recorded: Recorded,
}

impl Recorded {
    /// Leaves of the items those of which scoring gave something else than
    /// `current` holds, the revision before, and returns whether this one says
    /// anything that `current` does not.
    pub(super) fn keep_changes_from(&mut self, mut current: Self) -> bool {
        for (key, before) in current.items {
            match self.items.entry(key) {
                Entry::Occupied(item) if *item.get() == before => {
                    item.remove();
                }
                Entry::Vacant(item) if before.is_some() => {
                    item.insert(None);
                }
                Entry::Occupied(_) | Entry::Vacant(_) => {}
            }
        }
        // An item that stays annulled owes its points to what annulled it first.
        for (item, rescoring) in &current.content.annulled_items {
            if let Some(annulled) = self.content.annulled_items.get_mut(item) {
                *annulled = *rescoring;
            }
        }
        current.content.change = None;
        !self.items.is_empty() || self.content != current.content
    }
}

/// The items of `attempt`, completed, at the plan indexes `presented` marks,
/// with what the candidate did at each.
pub(super) fn presented_items(
    attempt: &AttemptSession,
    presented: &[bool],
) -> Result<Vec<StoredItem>, ApiError> {
    attempt
        .plan
        .values()
        .zip(presented)
        .filter(|(_, presented)| **presented)
        .map(|(planned, _)| {
            let (content, session) = attempt.item(&planned.key)?;
            Ok(StoredItem {
                key: planned.key.to_string(),
                item: planned.item.uuid(),
                delivered_version: planned.version,
                responses: recorded::responses(content.item(), &session),
                comment: session.comment().map(str::to_owned),
                num_attempts: session.num_attempts(),
                duration: session.duration().as_secs_f64(),
            })
        })
        .collect()
}

/// What scoring gave of `attempt`, completed: of the items at the plan indexes
/// `presented` marks, and of the others it was given; `annulled` are the items
/// annulled, each with the number of the rescoring that annulled it.
pub(super) fn recorded_of(
    attempt: &AttemptSession,
    presented: &[bool],
    annulled: BTreeMap<ItemId, i32>,
) -> Result<Recorded, ApiError> {
    let declarations: BTreeMap<&Identifier, &OutcomeDeclaration> = attempt
        .record
        .content
        .test()
        .outcome_declarations
        .iter()
        .map(|declaration| (&declaration.identifier, declaration))
        .collect();
    let test_outcomes = attempt
        .session
        .outcomes()
        .map(|(identifier, value)| {
            // An outcome a CAT engine set may have no declaration.
            let cardinality = declarations
                .get(identifier)
                .map(|declaration| declaration.cardinality)
                .or_else(|| value.cardinality())
                .unwrap_or(Cardinality::Single);
            (identifier.clone(), to_json(value, cardinality))
        })
        .collect();
    let awaiting_scores: Vec<Identifier> = attempt
        .session
        .awaiting_external_test_scores(&attempt.record.content)
        .into_iter()
        .cloned()
        .collect();
    let unsettled_outcomes: Vec<Identifier> = attempt
        .session
        .unsettled_outcomes(&attempt.record.content)
        .into_iter()
        .cloned()
        .collect();
    let outdated_outcomes = attempt
        .session
        .outdated_outcomes(&attempt.record.content)
        .into_iter()
        .cloned()
        .collect();
    let outcome_processing_stopped = attempt.session.outcome_processing_stopped();
    // An outcome may rest on the lost answer of an item that awaits nothing.
    let mut pending = !unsettled_outcomes.is_empty() || outcome_processing_stopped;
    let given = attempt.session.question_numbers(&attempt.record.content);
    let mut items = Scorings::new();
    for ((planned, is_presented), numbers) in attempt.plan.values().zip(presented).zip(given) {
        if !is_presented && numbers.is_none() {
            continue;
        }
        let (content, session) = attempt.item(&planned.key)?;
        let item = content.item();
        let mut scoring = StoredScoring {
            outcomes: recorded::outcomes(item, &session),
            ..StoredScoring::default()
        };
        if *is_presented {
            scoring = StoredScoring {
                scored_version: Some(attempt.scored_version(planned)),
                left_out: attempt.left_out(planned),
                stopped_processing: session.stopped_processing().map(ItemProcessing::from),
                awaiting_scores: recorded::awaiting_scores(content, &session),
                unsettled_outcomes: recorded::unsettled_outcomes(content, &session),
                template_values: recorded::template_values(item, &session),
                ..scoring
            };
            pending |= !scoring.awaiting_scores.is_empty() || scoring.stopped_processing.is_some();
        }
        items.insert(planned.key.to_string(), Some(scoring));
    }
    let status = if pending {
        ResultStatus::PendingExternalScoring
    } else {
        ResultStatus::Final
    };
    Ok(Recorded {
        status,
        content: StoredContent {
            version: FORM_VERSION,
            change: None,
            scored_test_version: attempt.scored_test_version(),
            test_outcomes,
            awaiting_scores,
            unsettled_outcomes,
            outdated_outcomes,
            outcome_processing_stopped,
            sections_cut_short: attempt.record.sections_cut_short.clone(),
            annulled_items: annulled
                .into_iter()
                .map(|(item, rescoring)| (item.uuid(), rescoring))
                .collect(),
        },
        items,
    })
}

/// A revision's content as stored, beside its items.
#[derive(PartialEq, Serialize, Deserialize)]
pub(super) struct StoredContent {
    version: u32,
    /// What the revision changed, absent from the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) change: Option<StoredChange>,
    scored_test_version: i32,
    test_outcomes: BTreeMap<Identifier, Value>,
    /// The test's outcomes that await an external score, absent when none
    /// does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    awaiting_scores: Vec<Identifier>,
    /// The test's outcomes that rest on a score still awaited, absent when
    /// none does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unsettled_outcomes: Vec<Identifier>,
    /// The test's outcomes that a rescoring outdated, absent when none is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    outdated_outcomes: Vec<Identifier>,
    /// Whether the test's outcome processing stopped, absent when it ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    outcome_processing_stopped: bool,
    /// The adaptive sections that a CAT engine's failure cut short, absent
    /// when none was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sections_cut_short: Vec<Identifier>,
    /// The items annulled whose points the candidate has, each with the number
    /// of the rescoring that annulled it, absent when none is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    annulled_items: BTreeMap<Uuid, i32>,
}

/// What a revision after the first changed, as stored.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum StoredChange {
    /// The scores `scorer` gave, with why, where they explained it.
    ExternalScore {
        scorer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        explanation: Option<String>,
        scores: Vec<StoredScore>,
    },
    /// The rescorings that put a version in place, in order.
    Rescoring { rescorings: Vec<StoredRescoring> },
    /// The outcomes answered to the last report of the adaptive section.
    LastReport { section: Identifier },
}

impl From<StoredChange> for RevisionChange {
    fn from(stored: StoredChange) -> Self {
        match stored {
            StoredChange::ExternalScore {
                scorer,
                explanation,
                scores,
            } => Self::ExternalScore {
                scorer,
                explanation,
                scores: scores.into_iter().map(OutcomeScore::from).collect(),
            },
            StoredChange::Rescoring { rescorings } => Self::Rescoring {
                rescorings: rescorings.into_iter().map(RescoringTakenIn::from).collect(),
            },
            StoredChange::LastReport { section } => Self::LastReport { section },
        }
    }
}

/// A score, as stored: of an outcome of the item of `key`, or of the test
/// without one.
#[derive(PartialEq, Serialize, Deserialize)]
pub(in crate::attempts) struct StoredScore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::attempts) key: Option<String>,
    pub(in crate::attempts) outcome: Identifier,
    pub(in crate::attempts) value: Value,
}

impl From<StoredScore> for OutcomeScore {
    fn from(stored: StoredScore) -> Self {
        Self {
            key: stored.key,
            outcome: stored.outcome,
            value: stored.value,
        }
    }
}

/// The versions that a rescoring put in place, as stored, by its number.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::attempts) struct StoredRescoring {
    pub(in crate::attempts) number: i32,
    pub(in crate::attempts) replacements: Vec<StoredVersion>,
    /// Absent where it put no version of the test in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::attempts) test_version: Option<i32>,
}

impl From<StoredRescoring> for RescoringTakenIn {
    fn from(stored: StoredRescoring) -> Self {
        let versions = stored.replacements.into_iter();
        Self {
            number: stored.number,
            replacements: versions
                .map(|stored| ItemVersion::new(ItemId::from(stored.item), stored.version))
                .collect(),
            test_version: stored.test_version,
        }
    }
}

/// A version of an item, as stored.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::attempts) struct StoredVersion {
    pub(in crate::attempts) item: Uuid,
    pub(in crate::attempts) version: i32,
}

/// What the candidate did at one item presented, as stored, which nothing
/// changes once the attempt is completed.
#[derive(Serialize, Deserialize)]
pub(super) struct StoredItem {
    key: String,
    item: Uuid,
    delivered_version: i32,
    responses: BTreeMap<Identifier, Value>,
    /// Absent when the candidate left none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    num_attempts: i64,
    duration: f64,
}

/// What scoring gave of one item, as stored: of one never opened, its outcomes
/// alone.
#[derive(Default, PartialEq, Serialize, Deserialize)]
pub(super) struct StoredScoring {
    /// The version whose processing gave the outcomes, absent for an item
    /// never opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scored_version: Option<i32>,
    /// The rescoring the item was left out of, absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    left_out: Option<LeftOut>,
    /// The processing that stopped, absent when every run ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stopped_processing: Option<ItemProcessing>,
    outcomes: BTreeMap<Identifier, Value>,
    /// The outcomes that await an external score, absent when none does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    awaiting_scores: Vec<Identifier>,
    /// The outcomes that rest on a score still awaited, absent when none does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unsettled_outcomes: Vec<Identifier>,
    /// The values of the template variables that version declares, absent when
    /// it declares none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    template_values: BTreeMap<Identifier, Value>,
}

/// The outcomes of each item never opened, by its key.
type Unopened = BTreeMap<String, BTreeMap<Identifier, Value>>;

/// The items `presented`, each with what `scorings` holds of it, and the
/// others there, which were never opened.
fn scored_items(
    presented: Vec<StoredItem>,
    mut scorings: Scorings,
) -> Result<(Vec<ItemResult>, Unopened), ApiError> {
    let items = presented
        .into_iter()
        .map(|item| {
            let scoring = scorings.remove(&item.key).flatten()?;
            Some(ItemResult {
                key: item.key,
                item: ItemId::from(item.item),
                delivered_version: item.delivered_version,
                scored_version: scoring.scored_version?,
                left_out: scoring.left_out,
                stopped_processing: scoring.stopped_processing,
                outcomes: scoring.outcomes,
                awaiting_scores: scoring.awaiting_scores,
                unsettled_outcomes: scoring.unsettled_outcomes,
                responses: item.responses,
                template_values: scoring.template_values,
                comment: item.comment,
                num_attempts: item.num_attempts,
                duration: item.duration,
            })
        })
        .collect::<Option<_>>()
        .ok_or_else(|| {
            ApiError::unusable_stored("result", "it does not say how an item presented was scored")
        })?;
    let unopened = scorings
        .into_iter()
        .filter_map(|(key, scoring)| Some((key, scoring?.outcomes)))
        .collect();
    Ok((items, unopened))
}

/// A result as stored, with one of its revisions.
#[derive(sqlx::FromRow)]
pub(in crate::attempts) struct ResultRow {
    #[sqlx(try_from = "Uuid")]
    id: ResultId,
    #[sqlx(try_from = "Uuid")]
    attempt: AttemptId,
    #[sqlx(try_from = "Uuid")]
    delivery: DeliveryId,
    candidate: String,
    preview: bool,
    pnp_document: Option<String>,
    status: ResultStatus,
    revision: i32,
    reason: RevisionReason,
    revised_at: OffsetDateTime,
    content: sqlx::types::Json<StoredContent>,
    /// `None` where the statement leaves the items out, as `items` then is.
    presented: Option<sqlx::types::Json<Vec<StoredItem>>>,
    items: Option<sqlx::types::Json<Scorings>>,
    completed_at: OffsetDateTime,
}

impl ResultRow {
    /// The result the row holds, whose content must be in the form this
    /// build reads.
    pub(in crate::attempts) fn result(self) -> Result<AttemptResult, ApiError> {
        let content = self.content.0;
        if content.version != FORM_VERSION {
            return Err(ApiError::unusable_stored(
                "result",
                &format!(
                    "it is in version {} of its form, and this build reads version {FORM_VERSION}",
                    content.version
                ),
            ));
        }
        let items = self
            .presented
            .zip(self.items)
            .map(|(presented, scorings)| scored_items(presented.0, scorings.0))
            .transpose()?;
        let (items, unopened_items) = items.unzip();
        Ok(AttemptResult {
            etag: entity_tag(self.attempt, self.revision),
            id: self.id,
            attempt: self.attempt,
            delivery: self.delivery,
            candidate: self.candidate,
            preview: self.preview,
            pnp_document: self.pnp_document,
            status: self.status,
            revision: self.revision,
            reason: self.reason,
            change: content.change.map(RevisionChange::from),
            revised_at: self.revised_at,
            scored_test_version: content.scored_test_version,
            test_outcomes: content.test_outcomes,
            awaiting_scores: content.awaiting_scores,
            unsettled_outcomes: content.unsettled_outcomes,
            outdated_outcomes: content.outdated_outcomes,
            outcome_processing_stopped: content.outcome_processing_stopped,
            unopened_items,
            items,
            sections_cut_short: content.sections_cut_short,
            annulled_items: content
                .annulled_items
                .into_iter()
                .map(|(item, rescoring)| ItemInAnnulment {
                    item: ItemId::from(item),
                    rescoring,
                })
                .collect(),
            completed_at: self.completed_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attempts::reevaluation::LeftOutReason;
    use crate::attempts::result::RevisedBy;

    use serde_json::json;

    #[test]
    fn a_result_is_stored_in_version_1_of_its_form() {
        let score = || {
            BTreeMap::from([(
                Identifier::from_static("SCORE"),
                json!({ "base": { "float": 1.0 } }),
            )])
        };
        let content = StoredContent {
            version: FORM_VERSION,
            change: None,
            scored_test_version: 5,
            test_outcomes: score(),
            awaiting_scores: Vec::new(),
            unsettled_outcomes: Vec::new(),
            outdated_outcomes: Vec::new(),
            outcome_processing_stopped: true,
            sections_cut_short: vec![Identifier::from_static("S2")],
            annulled_items: BTreeMap::from([(Uuid::from_u128(1), 2)]),
        };
        let presented = vec![StoredItem {
            key: "I1[2]".to_owned(),
            item: Uuid::from_u128(1),
            delivered_version: 2,
            responses: BTreeMap::from([(
                Identifier::from_static("RESPONSE"),
                json!({ "base": { "identifier": "ChoiceA" } }),
            )]),
            comment: Some("Check units".to_owned()),
            num_attempts: 1,
            duration: 2.5,
        }];
        let scoring = StoredScoring {
            scored_version: Some(3),
            left_out: Some(LeftOut {
                version: 4,
                reason: LeftOutReason::SeveralAdaptiveAttempts,
            }),
            stopped_processing: Some(ItemProcessing::Response),
            outcomes: score(),
            awaiting_scores: vec![Identifier::from_static("STYLE")],
            unsettled_outcomes: vec![Identifier::from_static("STYLE")],
            template_values: BTreeMap::from([(
                Identifier::from_static("DISTANCE"),
                json!({ "base": { "integer": 228 } }),
            )]),
        };
        let unopened = StoredScoring {
            outcomes: score(),
            ..StoredScoring::default()
        };
        let items = Scorings::from([
            ("I1[2]".to_owned(), Some(scoring)),
            ("I2".to_owned(), Some(unopened)),
            ("I3".to_owned(), None),
        ]);
        let stored = json!({
            "version": 1,
            "scored_test_version": 5,
            "test_outcomes": { "SCORE": { "base": { "float": 1.0 } } },
            "outcome_processing_stopped": true,
            "sections_cut_short": ["S2"],
            "annulled_items": { "00000000-0000-0000-0000-000000000001": 2 }
        });
        let stored_presented = json!([{
            "key": "I1[2]",
            "item": "00000000-0000-0000-0000-000000000001",
            "delivered_version": 2,
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceA" } } },
            "comment": "Check units",
            "num_attempts": 1,
            "duration": 2.5
        }]);
        let stored_items = json!({
            "I1[2]": {
                "scored_version": 3,
                "left_out": { "version": 4, "reason": "several_adaptive_attempts" },
                "stopped_processing": "response",
                "outcomes": { "SCORE": { "base": { "float": 1.0 } } },
                "awaiting_scores": ["STYLE"],
                "unsettled_outcomes": ["STYLE"],
                "template_values": { "DISTANCE": { "base": { "integer": 228 } } }
            },
            "I2": { "outcomes": { "SCORE": { "base": { "float": 1.0 } } } },
            "I3": null
        });
        let stored = json!([stored, stored_presented, stored_items]);
        let read: (StoredContent, Vec<StoredItem>, Scorings) =
            serde_json::from_value(stored.clone()).expect("the stored form reads");
        for written in [(content, presented, items), read] {
            assert_eq!(
                serde_json::to_value(written).expect("the form serialises"),
                stored
            );
        }
    }

    /// kernel/results#Annulment taken back and made again
    #[test]
    fn an_item_that_stays_annulled_is_laid_to_the_rescoring_that_annulled_it_first() {
        let annulled_by = |rescoring: i32| {
            let content = json!({
                "version": 1, "scored_test_version": 1, "test_outcomes": {},
                "annulled_items": { "00000000-0000-0000-0000-000000000001": rescoring },
            });
            Recorded {
                status: ResultStatus::Final,
                content: serde_json::from_value(content).expect("the stored form reads"),
                items: Scorings::new(),
            }
        };
        let mut recorded = annulled_by(4);

        let is_changed = recorded.keep_changes_from(annulled_by(2));

        assert!(!is_changed);
        assert!(recorded.content == annulled_by(2).content);
    }

    #[test]
    fn corrected_scores_are_stored_with_their_scorer_and_each_with_its_outcome() {
        let change = RevisedBy::ExternalScore {
            scorer: "rater-12".to_owned(),
            explanation: Some("Typed wrong".to_owned()),
            scores: vec![
                StoredScore {
                    key: Some("I1[2]".to_owned()),
                    outcome: Identifier::from_static("SCORE"),
                    value: json!({ "base": { "float": 4.0 } }),
                },
                StoredScore {
                    key: None,
                    outcome: Identifier::from_static("PU_STD"),
                    value: json!({ "base": { "float": 541.29 } }),
                },
            ],
            corrected: true,
        };
        assert_eq!(change.reason(), RevisionReason::ExternalScoreCorrected);
        assert_eq!(
            serde_json::to_value(change.stored()).expect("the change serialises"),
            json!({
                "kind": "external_score",
                "scorer": "rater-12",
                "explanation": "Typed wrong",
                "scores": [
                    { "key": "I1[2]", "outcome": "SCORE", "value": { "base": { "float": 4.0 } } },
                    { "outcome": "PU_STD", "value": { "base": { "float": 541.29 } } }
                ]
            })
        );
    }

    #[test]
    fn a_rescoring_is_stored_with_the_versions_it_put_in_place() {
        let item = Uuid::from_u128(1);
        let rescoring = StoredRescoring {
            number: 4,
            replacements: vec![StoredVersion { item, version: 2 }],
            test_version: Some(3),
        };
        let change = RevisedBy::Rescoring {
            rescorings: vec![rescoring],
        };
        assert_eq!(change.reason(), RevisionReason::Rescored);
        assert_eq!(
            serde_json::to_value(change.stored()).expect("the change serialises"),
            json!({
                "kind": "rescoring",
                "rescorings": [
                    {
                        "number": 4,
                        "replacements": [
                            { "item": "00000000-0000-0000-0000-000000000001", "version": 2 }
                        ],
                        "test_version": 3
                    }
                ]
            })
        );
    }

    #[test]
    fn a_last_report_is_stored_with_its_section() {
        let change = RevisedBy::LastReport {
            section: Identifier::from_static("S1"),
        };
        assert_eq!(change.reason(), RevisionReason::LastReport);
        assert_eq!(
            serde_json::to_value(change.stored()).expect("the change serialises"),
            json!({ "kind": "last_report", "section": "S1" })
        );
    }
}
