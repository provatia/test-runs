//! The stored form of a result's revisions, of types of its own, apart from
//! the API's, with the version of the form, which a later release reads to tell
//! an older form apart.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::binding::to_json;
use provatia_qti::{Cardinality, Identifier, OutcomeDeclaration};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    AttemptResult, ItemProcessing, ItemResult, OutcomeScore, ResultStatus, RevisionChange,
    RevisionReason,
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
    pub(super) items: Vec<StoredItem>,
}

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
    /// The outcomes the revision records: the test's, and each item's by its
    /// key, opened or not.
    pub(super) fn outcomes(&self) -> Outcomes<'_> {
        let opened = self.items.iter().map(|item| (&item.key, &item.outcomes));
        (
            &self.content.test_outcomes,
            opened.chain(&self.content.unopened_items).collect(),
        )
    }

    /// Whether the revision says of the outcomes what `other` does: the
    /// versions that gave them, the items annulled, whether the test's outcome
    /// processing stopped, and of each item, the rescoring it was left out
    /// of, and the processing that stopped.
    pub(super) fn remarks_as(&self, other: &Self) -> bool {
        let remarks =
            |item: &StoredItem| (item.scored_version, item.left_out, item.stopped_processing);
        self.content.scored_test_version == other.content.scored_test_version
            && self.content.annulled_items == other.content.annulled_items
            && self.content.outcome_processing_stopped == other.content.outcome_processing_stopped
            && self
                .items
                .iter()
                .map(remarks)
                .eq(other.items.iter().map(remarks))
    }
}

/// What the result of `attempt` records, of the items at the plan indexes
/// `presented` marks, and of the others it was given.
pub(super) fn recorded_of(
    attempt: &AttemptSession,
    presented: &[bool],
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
    let unsettled_outcomes = attempt
        .session
        .unsettled_outcomes(&attempt.record.content)
        .into_iter()
        .cloned()
        .collect();
    let mut items = Vec::new();
    let outcome_processing_stopped = attempt.session.outcome_processing_stopped();
    let mut pending = !awaiting_scores.is_empty() || outcome_processing_stopped;
    for (planned, _) in attempt
        .plan
        .values()
        .zip(presented)
        .filter(|(_, presented)| **presented)
    {
        let (content, session) = attempt.item(&planned.key)?;
        let item = content.item();
        let stopped_processing = session.stopped_processing().map(ItemProcessing::from);
        let awaiting_scores = recorded::awaiting_scores(content, &session);
        pending |= !awaiting_scores.is_empty() || stopped_processing.is_some();
        items.push(StoredItem {
            key: planned.key.to_string(),
            item: planned.item.uuid(),
            delivered_version: planned.version,
            scored_version: attempt.scored_version(planned),
            left_out: attempt.left_out(planned),
            stopped_processing,
            outcomes: recorded::outcomes(item, &session),
            awaiting_scores,
            unsettled_outcomes: recorded::unsettled_outcomes(content, &session),
            responses: recorded::responses(item, &session),
            template_values: recorded::template_values(item, &session),
            comment: session.comment().map(str::to_owned),
            num_attempts: session.num_attempts(),
            duration: session.duration().as_secs_f64(),
        });
    }
    let given = attempt.session.question_numbers(&attempt.record.content);
    let unopened_items = attempt
        .plan
        .values()
        .zip(presented)
        .zip(given)
        .filter(|((_, presented), numbers)| !**presented && numbers.is_some())
        .map(|((planned, _), _)| {
            let (content, session) = attempt.item(&planned.key)?;
            let outcomes = recorded::outcomes(content.item(), &session);
            Ok((planned.key.to_string(), outcomes))
        })
        .collect::<Result<_, ApiError>>()?;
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
            outcome_processing_stopped,
            unopened_items,
            sections_cut_short: attempt.record.sections_cut_short.clone(),
            annulled_items: attempt.annulled_items(),
        },
        items,
    })
}

/// A revision's content as stored, beside its items.
#[derive(Serialize, Deserialize)]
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
    /// Whether the test's outcome processing stopped, absent when it ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    outcome_processing_stopped: bool,
    /// The outcomes of each item given and never opened, by its key, absent
    /// when every one was opened.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    unopened_items: BTreeMap<String, BTreeMap<Identifier, Value>>,
    sections_cut_short: Vec<Identifier>,
    /// The items annulled whose points the candidate has, absent when none
    /// is.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) annulled_items: BTreeSet<Uuid>,
}

/// The outcomes of a revision: the test's, and each item's by its key.
pub(super) type Outcomes<'a> = (
    &'a BTreeMap<Identifier, Value>,
    Vec<(&'a String, &'a BTreeMap<Identifier, Value>)>,
);

/// What a revision after the first changed, as stored.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum StoredChange {
    /// The scores `scorer` gave, with why, where they explained it.
    ExternalScore {
        scorer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        explanation: Option<String>,
        scores: Vec<StoredScore>,
    },
    /// The item versions a rescoring re-evaluated the item sessions against,
    /// and the version of the test whose scoring the test, absent where that
    /// stayed.
    Rescoring {
        replacements: Vec<StoredVersion>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test_version: Option<i32>,
    },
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
            StoredChange::Rescoring {
                replacements,
                test_version,
            } => Self::Rescoring {
                test_version,
                replacements: replacements
                    .into_iter()
                    .map(|stored| ItemVersion::new(ItemId::from(stored.item), stored.version))
                    .collect(),
            },
        }
    }
}

/// A score, as stored: of an outcome of the item of `key`, or of the test
/// without one.
#[derive(Serialize, Deserialize)]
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

/// A version of an item, as stored.
#[derive(Serialize, Deserialize)]
pub(super) struct StoredVersion {
    pub(super) item: Uuid,
    pub(super) version: i32,
}

/// What a revision records of one item presented, as stored.
#[derive(Serialize, Deserialize)]
pub(super) struct StoredItem {
    key: String,
    item: Uuid,
    delivered_version: i32,
    scored_version: i32,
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
    responses: BTreeMap<Identifier, Value>,
    template_values: BTreeMap<Identifier, Value>,
    comment: Option<String>,
    num_attempts: i64,
    duration: f64,
}

impl From<StoredItem> for ItemResult {
    fn from(stored: StoredItem) -> Self {
        Self {
            key: stored.key,
            item: ItemId::from(stored.item),
            delivered_version: stored.delivered_version,
            scored_version: stored.scored_version,
            left_out: stored.left_out,
            stopped_processing: stored.stopped_processing,
            outcomes: stored.outcomes,
            awaiting_scores: stored.awaiting_scores,
            unsettled_outcomes: stored.unsettled_outcomes,
            responses: stored.responses,
            template_values: stored.template_values,
            comment: stored.comment,
            num_attempts: stored.num_attempts,
            duration: stored.duration,
        }
    }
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
    /// `None` where the statement leaves them out.
    items: Option<sqlx::types::Json<Vec<StoredItem>>>,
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
        Ok(AttemptResult {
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
            outcome_processing_stopped: content.outcome_processing_stopped,
            unopened_items: self.items.is_some().then_some(content.unopened_items),
            items: self
                .items
                .map(|items| items.0.into_iter().map(ItemResult::from).collect()),
            sections_cut_short: content.sections_cut_short,
            annulled_items: content
                .annulled_items
                .into_iter()
                .map(ItemId::from)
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
            outcome_processing_stopped: true,
            unopened_items: BTreeMap::from([("I2".to_owned(), score())]),
            sections_cut_short: vec![Identifier::from_static("S2")],
            annulled_items: BTreeSet::new(),
        };
        let items = vec![StoredItem {
            key: "I1[2]".to_owned(),
            item: Uuid::from_u128(1),
            delivered_version: 2,
            scored_version: 3,
            left_out: Some(LeftOut {
                version: 4,
                reason: LeftOutReason::SeveralAdaptiveAttempts,
            }),
            stopped_processing: Some(ItemProcessing::Response),
            outcomes: score(),
            awaiting_scores: vec![Identifier::from_static("STYLE")],
            unsettled_outcomes: vec![Identifier::from_static("STYLE")],
            responses: BTreeMap::from([(
                Identifier::from_static("RESPONSE"),
                json!({ "base": { "identifier": "ChoiceA" } }),
            )]),
            template_values: BTreeMap::from([(
                Identifier::from_static("DISTANCE"),
                json!({ "base": { "integer": 228 } }),
            )]),
            comment: Some("Check units".to_owned()),
            num_attempts: 1,
            duration: 2.5,
        }];
        let stored = json!({
            "version": 1,
            "scored_test_version": 5,
            "test_outcomes": { "SCORE": { "base": { "float": 1.0 } } },
            "outcome_processing_stopped": true,
            "unopened_items": { "I2": { "SCORE": { "base": { "float": 1.0 } } } },
            "sections_cut_short": ["S2"]
        });
        let stored_items = json!([{
            "key": "I1[2]",
            "item": "00000000-0000-0000-0000-000000000001",
            "delivered_version": 2,
            "scored_version": 3,
            "left_out": { "version": 4, "reason": "several_adaptive_attempts" },
            "stopped_processing": "response",
            "outcomes": { "SCORE": { "base": { "float": 1.0 } } },
            "awaiting_scores": ["STYLE"],
            "unsettled_outcomes": ["STYLE"],
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceA" } } },
            "template_values": { "DISTANCE": { "base": { "integer": 228 } } },
            "comment": "Check units",
            "num_attempts": 1,
            "duration": 2.5
        }]);
        let read: (StoredContent, Vec<StoredItem>) =
            serde_json::from_value(json!([stored, stored_items])).expect("the stored form reads");
        for written in [(content, items), read] {
            assert_eq!(
                serde_json::to_value(written).expect("the form serialises"),
                json!([stored, stored_items])
            );
        }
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
    fn a_rescoring_is_stored_with_the_versions_it_applied() {
        let change = RevisedBy::Rescoring {
            items: vec![(ItemId::from(Uuid::from_u128(1)), 2)],
            test_version: Some(3),
        };
        assert_eq!(change.reason(), RevisionReason::Rescored);
        assert_eq!(
            serde_json::to_value(change.stored()).expect("the change serialises"),
            json!({
                "kind": "rescoring",
                "replacements": [{ "item": "00000000-0000-0000-0000-000000000001", "version": 2 }],
                "test_version": 3
            })
        );
    }
}
