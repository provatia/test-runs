//! The serialised form of an item session, and its restoring against the
//! content it was saved with.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_qti::{Cardinality, Identifier, Single, VariableValue};
use serde::{Deserialize, Serialize};

use super::content::Kind;
use super::setup::QTI_CONTEXT_FIELDS;
use super::variables::QTI_CONTEXT;
use super::{
    AttemptEnd, CompletionStatus, ItemContent, ItemSession, ItemState, StoppedProcessing, shuffle,
};
use crate::saved::{self, RestoreError, SavedValue, Token};
use crate::time::Timestamp;

/// The part of a saved session of one item.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemRecord {
    #[serde(
        serialize_with = "saved::serialize_token",
        deserialize_with = "saved::deserialize_token"
    )]
    state: ItemState,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    responses: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    given: BTreeSet<Identifier>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    last_submission: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    outcomes: BTreeMap<Identifier, SavedValue>,
    num_attempts: i64,
    #[serde(
        serialize_with = "saved::serialize_token",
        deserialize_with = "saved::deserialize_token"
    )]
    completion_status: CompletionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interacting_since: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stopped_interacting: Option<Timestamp>,
    duration_milliseconds: u64,
    #[serde(default, skip_serializing_if = "is_default")]
    since_attempt_milliseconds: u64,
    #[serde(default, skip_serializing_if = "is_default")]
    further_attempts: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    choice_orders: BTreeMap<Identifier, Vec<Identifier>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    externally_scored: BTreeSet<Identifier>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    engine_outcomes: BTreeMap<Identifier, SavedValue>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "saved::serialize_optional_token",
        deserialize_with = "saved::deserialize_optional_token"
    )]
    stopped_processing: Option<StoppedProcessing>,
    #[serde(default, skip_serializing_if = "is_default")]
    responses_lost: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    templates: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    correct_responses: BTreeMap<Identifier, SavedValue>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    defaults: BTreeMap<Identifier, SavedValue>,
    random_state: u64,
    qti_context: SavedValue,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    contexts: BTreeMap<Identifier, SavedValue>,
    validate_responses: bool,
    max_attempts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "saved::serialize_optional_token",
        deserialize_with = "saved::deserialize_optional_token"
    )]
    ended_attempt: Option<AttemptEnd>,
    seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    received: Option<BTreeMap<Identifier, SavedValue>>,
}

impl ItemSession {
    /// The session in its serialised form.
    #[must_use]
    pub fn save(&self) -> serde_json::Value {
        saved::to_versioned(&ItemRecord {
            state: self.state,
            responses: saved::to_saved(&self.responses),
            given: self.given.clone(),
            last_submission: saved::to_saved(&self.last_submission),
            outcomes: saved::to_saved(&self.outcomes),
            num_attempts: self.num_attempts,
            completion_status: self.completion_status,
            interacting_since: self.interacting_since,
            stopped_interacting: self.stopped_interacting,
            duration_milliseconds: saved::milliseconds(self.duration),
            since_attempt_milliseconds: saved::milliseconds(self.since_attempt),
            further_attempts: self.further_attempts,
            choice_orders: self.choice_orders.clone(),
            externally_scored: self.externally_scored.clone(),
            engine_outcomes: saved::to_saved(&self.engine_outcomes),
            stopped_processing: self.stopped_processing,
            responses_lost: self.responses_lost,
            templates: saved::to_saved(&self.templates),
            correct_responses: saved::to_saved(&self.correct_responses),
            defaults: saved::to_saved(&self.defaults),
            random_state: self.random,
            qti_context: (&self.qti_context).into(),
            contexts: saved::to_saved(&self.contexts),
            validate_responses: self.validate_responses,
            max_attempts: self.max_attempts,
            comment: self.comment.clone(),
            ended_attempt: self.ended_attempt,
            seed: self.seed,
            received: self.received.as_ref().map(saved::to_saved),
        })
    }

    /// Restores a session of `content`, the content it was saved with, from
    /// its serialised form.
    ///
    /// # Errors
    ///
    /// Returns why `saved` is not a session in a form this build reads, or
    /// why it is not a session of `content`: it names a variable the item
    /// does not declare, lacks a value of one it declares, holds a value of
    /// another cardinality or base type than its variable's, orders the
    /// choices of an interaction other than as that interaction's choices,
    /// lacks the order of the choices of an interaction that may shuffle
    /// them, or is in a state that no input leaves a session of it in.
    pub fn restore(content: &ItemContent, saved: &serde_json::Value) -> Result<Self, RestoreError> {
        let record: ItemRecord = saved::from_versioned(saved)?;
        let mut session = Self {
            item: content.item().identifier.clone(),
            state: record.state,
            responses: saved::from_saved(record.responses),
            given: record.given,
            last_submission: saved::from_saved(record.last_submission),
            outcomes: saved::from_saved(record.outcomes),
            num_attempts: record.num_attempts,
            completion_status: record.completion_status,
            interacting_since: record.interacting_since,
            stopped_interacting: record.stopped_interacting,
            duration: Duration::from_millis(record.duration_milliseconds),
            since_attempt: Duration::from_millis(record.since_attempt_milliseconds),
            further_attempts: record.further_attempts,
            choice_orders: record.choice_orders,
            externally_scored: record.externally_scored,
            engine_outcomes: saved::from_saved(record.engine_outcomes),
            stopped_processing: record.stopped_processing,
            responses_lost: record.responses_lost,
            templates: saved::from_saved(record.templates),
            correct_responses: saved::from_saved(record.correct_responses),
            defaults: saved::from_saved(record.defaults),
            random: record.random_state,
            qti_context: record.qti_context.into(),
            contexts: saved::from_saved(record.contexts),
            context_defaults: content.context_defaults(),
            validate_responses: record.validate_responses,
            max_attempts: record.max_attempts,
            comment: record.comment,
            ended_attempt: record.ended_attempt,
            seed: record.seed,
            received: record.received.map(saved::from_saved),
            patterns: BTreeMap::new(),
        };
        if !session.reachable(content) {
            return Err(RestoreError::Lifecycle);
        }
        check_restored(content, &session)?;
        session.compile_patterns(content);
        Ok(session)
    }

    /// Whether an input sequence of `content` leaves the session's state,
    /// `numAttempts`, `completionStatus`, how the last attempt ended, the
    /// time it began interacting, `duration`, and external scores as they
    /// are. A session of an item that is not adaptive counts at most
    /// `max_attempts` attempts, without limit where that is 0, and more
    /// only once closed; it awaits a further attempt after one not counted,
    /// or while attempts are left. One of an adaptive item awaits a further
    /// attempt only while `completionStatus` is not `completed`. A session
    /// that closes before an attempt begins, because its test ended, counts
    /// none, whatever `completionStatus` response processing set.
    fn reachable(&self, content: &ItemContent) -> bool {
        let adaptive = content.item().is_adaptive();
        // Re-evaluation against a version that is not adaptive keeps the
        // attempts made at one that is.
        let within = self.max_attempts == 0 || self.num_attempts <= i64::from(self.max_attempts);
        let attempted = match (self.num_attempts, self.completion_status) {
            (0, CompletionStatus::NotAttempted) => false,
            (0, _) if self.state == ItemState::Closed => false,
            (1, _) => true,
            (2.., _) if adaptive || within || self.state == ItemState::Closed => true,
            _ => return false,
        };
        let awaiting = match self.ended_attempt {
            None => true,
            Some(_) if adaptive => self.completion_status != CompletionStatus::Completed,
            Some(end) => end == AttemptEnd::Uncounted || self.attempts_left(),
        };
        let between = self.ended_attempt.is_some();
        let scored = !self.externally_scored.is_empty();
        let interacting = self.interacting_since.is_some();
        awaiting
            && match self.state {
                ItemState::Initial => {
                    !attempted && !between && !interacting && !scored && self.duration.is_zero()
                }
                ItemState::Interacting => attempted && interacting && !scored,
                ItemState::Suspended => attempted && !interacting && !scored,
                ItemState::Closed => {
                    !between && !interacting && (attempted || self.duration.is_zero())
                }
            }
    }
}

/// Whether `value` is left out of the saved form, which restores it.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Implements [`Token`] with the methods `enumeration!` generates.
macro_rules! saved_as_token {
    ($($name:ident),+) => {$(
        impl Token for $name {
            fn token(&self) -> &'static str {
                $name::token(*self)
            }

            fn from_token(token: &str) -> Option<Self> {
                $name::from_token(token)
            }
        }
    )+};
}

saved_as_token!(AttemptEnd, CompletionStatus, ItemState, StoppedProcessing);

/// Checks that `session`, as restored, is one of `content`: it holds a value
/// of each response, outcome, and template variable the item declares and of
/// no other, each of the declared cardinality and base type, names as given by
/// the candidate only responses it declares, and as scored only outcomes that
/// an external scorer or a CAT engine sets, holds context values, defaults,
/// correct responses, and a last submission that fit the variables they are
/// of, and an order of the choices of each of the item's interactions that may
/// shuffle them and of no other, by the response variable the interaction is
/// bound to. The orders of a session that was re-evaluated are those of the
/// version it was created with, which `content` is not.
fn check_restored(content: &ItemContent, session: &ItemSession) -> Result<(), RestoreError> {
    for (kind, values) in [
        (Kind::Response, &session.responses),
        (Kind::Outcome, &session.outcomes),
        (Kind::Template, &session.templates),
    ] {
        saved::check_variables(values, content.variables(kind))?;
    }
    if let Some(undeclared) = session
        .given
        .iter()
        .find(|response| !session.responses.contains_key(*response))
    {
        return Err(RestoreError::UndeclaredVariable(undeclared.clone()));
    }
    if !is_qti_context(&session.qti_context) {
        return Err(RestoreError::MistypedVariable(QTI_CONTEXT.clone()));
    }
    for responses in [&session.correct_responses, &session.last_submission] {
        check_replaced(responses, content, |kind| kind == Kind::Response)?;
    }
    check_replaced(&session.defaults, content, |kind| kind != Kind::Context)?;
    check_replaced(&session.contexts, content, |kind| kind == Kind::Context)?;
    if let Some(unscored) = session.externally_scored.iter().find(|outcome| {
        content
            .outcome_declaration(outcome)
            .is_none_or(|declaration| declaration.external_scored.is_none())
    }) {
        return Err(RestoreError::UndeclaredVariable(unscored.clone()));
    }
    for (identifier, value) in &session.engine_outcomes {
        if !content.set_by_engines(identifier) {
            return Err(RestoreError::UndeclaredVariable(identifier.clone()));
        }
        if !content.fits_declaration(identifier, value) {
            return Err(RestoreError::MistypedVariable(identifier.clone()));
        }
    }
    if session.reevaluated() {
        return Ok(());
    }
    shuffle::check(content.shufflables(), &session.choice_orders)
}

/// Checks `replaced`, restored correct responses, responses of the last
/// submission, default values, or context values, against the variables of
/// `content` of a kind `takes` admits: each is of such a variable and fits its
/// declaration.
fn check_replaced(
    replaced: &BTreeMap<Identifier, VariableValue>,
    content: &ItemContent,
    takes: impl Fn(Kind) -> bool,
) -> Result<(), RestoreError> {
    for (identifier, value) in replaced {
        match content
            .declared(identifier)
            .filter(|declared| takes(declared.kind))
        {
            None => return Err(RestoreError::UndeclaredVariable(identifier.clone())),
            Some(declared) if !value.fits(declared.cardinality, declared.base_type) => {
                return Err(RestoreError::MistypedVariable(identifier.clone()));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Whether `value` is a value of `QTI_CONTEXT`: NULL, or a record of strings
/// in [`QTI_CONTEXT_FIELDS`], each at most once.
pub(crate) fn is_qti_context(value: &VariableValue) -> bool {
    match value {
        VariableValue::Null => true,
        VariableValue::Record(fields) => {
            value.fits(Cardinality::Record, None)
                && fields.iter().all(|(name, value)| {
                    QTI_CONTEXT_FIELDS.contains(&name.as_str())
                        && matches!(value, Single::String(_))
                })
        }
        VariableValue::Single(_) | VariableValue::Multiple(_) | VariableValue::Ordered(_) => false,
    }
}
