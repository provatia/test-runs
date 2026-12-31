//! The inputs of an item session: the attempts it begins, suspends,
//! resumes, and ends, the responses and plays it records, the scores
//! supplied to it, and its re-evaluation and its end with its test.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_qti::{Identifier, Single, VariableValue};

use super::interaction::{self, Interaction, Media};
use super::visibility::Hidden;
use super::{
    AttemptEnd, BrokenConstraint, CompletionStatus, InvalidResponse, ItemContent, ItemInput,
    ItemInputError, ItemSession, ItemState, RefusedResponse, StoppedProcessing, processing,
    supplied,
};
use crate::time::Timestamp;

impl ItemSession {
    /// Supplies the value of an outcome scored externally, by a person or
    /// another program, once the session is closed. A value supplied again
    /// replaces the one before. The response processing of an item that is
    /// not adaptive runs again on the last attempt, so that a rule that reads
    /// the outcome reads the value (interpretation INT-044).
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is closed, `outcome` is declared `external-scored`, and
    /// `value` is not NULL and has its declared cardinality and base type.
    pub fn score_externally(
        &mut self,
        content: &ItemContent,
        outcome: &Identifier,
        value: VariableValue,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Closed, ItemInput::ExternalScore)?;
        let declaration = content
            .outcome_declaration(outcome)
            .filter(|declaration| declaration.external_scored.is_some())
            .ok_or_else(|| ItemInputError::NotExternallyScored(outcome.clone()))?;
        let value = supplied(
            outcome.clone(),
            value,
            declaration.cardinality,
            declaration.base_type,
        )?;
        if value.is_null() {
            return Err(ItemInputError::NullExternalScore(outcome.clone()));
        }
        self.engine_outcomes.remove(outcome);
        self.take_scores(content, [(outcome.clone(), value)]);
        Ok(())
    }

    /// Puts `scores`, which external scorers gave, in the place of the
    /// outcomes they are of, and lets the rules of an item that is not
    /// adaptive read them.
    pub(super) fn take_scores(
        &mut self,
        content: &ItemContent,
        scores: impl IntoIterator<Item = (Identifier, VariableValue)>,
    ) {
        for (outcome, score) in scores {
            self.externally_scored.insert(outcome.clone());
            self.outcomes.insert(outcome, score);
        }
        if !content.item().is_adaptive() && !self.externally_scored.is_empty() {
            self.process_again(content);
        }
    }

    /// Merges `outcomes`, which a CAT engine reports for the item and
    /// `content` lets it set ([`ItemContent::set_by_engines`]), into the
    /// session's, in whatever state it is. An outcome that an external
    /// scorer has given a value keeps it.
    pub(crate) fn merge_engine_outcomes(&mut self, outcomes: BTreeMap<Identifier, VariableValue>) {
        for (identifier, value) in outcomes {
            if !self.externally_scored.contains(&identifier) {
                self.engine_outcomes.insert(identifier, value.normalized());
            }
        }
    }

    /// Begins the first attempt: sets each response variable that has a
    /// default, as template processing set it or its declaration gives it, to
    /// that default, but for the variable of an end-attempt interaction, and
    /// changes `completionStatus` from `not_attempted` to `unknown`. After an
    /// attempt that allows a further one, begins the next with the responses
    /// as they are, `numAttempts` going up unless the attempt ended was not
    /// counted; a response, a play, or the end of an attempt begins it as
    /// well.
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is initial, or interacting after an attempt that allows
    /// a further one.
    pub fn begin(&mut self, content: &ItemContent, at: Timestamp) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        if self.state == ItemState::Interacting && self.ended_attempt.is_some() {
            self.begin_next_attempt();
            return Ok(());
        }
        self.require_state(ItemState::Initial, ItemInput::Begin)?;
        let defaults: Vec<(Identifier, VariableValue)> = content
            .response_identifiers()
            .filter(|identifier| !content.ends_attempt(identifier))
            .map(|identifier| (identifier.clone(), self.default_value(content, identifier)))
            .filter(|(_, default)| !default.is_null())
            .collect();
        self.responses.extend(defaults);
        self.completion_status = CompletionStatus::Unknown;
        self.num_attempts = self.num_attempts.saturating_add(1);
        self.state = ItemState::Interacting;
        self.interacting_since = Some(at);
        Ok(())
    }

    /// Records responses without ending the attempt. Every response is
    /// checked before any is recorded, and a rejection for responses that
    /// are not ones their interactions produce names each. A record of the
    /// fields of a text entry or extended text interaction is recorded with
    /// each field the interaction derives from its `stringValue`
    /// (interpretation INT-039).
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is interacting and every response is one its interaction
    /// can produce, inside no content the session hides.
    pub fn respond(
        &mut self,
        content: &ItemContent,
        responses: BTreeMap<Identifier, VariableValue>,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Interacting, ItemInput::Respond)?;
        let hidden = self.hidden(content);
        let mut recorded = BTreeMap::new();
        let mut refused = Vec::new();
        for (identifier, value) in responses {
            let declaration = content
                .response_declaration(&identifier)
                .ok_or_else(|| ItemInputError::UnknownResponse(identifier.clone()))?;
            let interaction = content
                .interaction(&identifier)
                .ok_or_else(|| ItemInputError::Unbound(identifier.clone()))?;
            if hidden.responses.contains(&identifier) {
                return Err(ItemInputError::Hidden(identifier));
            }
            let value = supplied(
                identifier.clone(),
                value,
                declaration.cardinality,
                declaration.base_type,
            )?;
            let checked = interaction.validate(value).and_then(|value| {
                match hidden.choices.get(&identifier).and_then(|hidden| {
                    named_choices(&value).find(|choice| hidden.contains(*choice))
                }) {
                    Some(choice) => Err(InvalidResponse::NotAChoice(choice.clone())),
                    None => Ok(value),
                }
            });
            match checked {
                Ok(value) => {
                    recorded.insert(identifier, value);
                }
                Err(invalid) => refused.push(RefusedResponse {
                    variable: identifier,
                    invalid,
                }),
            }
        }
        self.read_typed_numbers(content, &mut recorded, &mut refused);
        if !refused.is_empty() {
            refused.sort_by(|first, second| first.variable.cmp(&second.variable));
            return Err(ItemInputError::Responses(refused));
        }
        self.begin_next_attempt();
        for (identifier, value) in recorded {
            if value.is_null() {
                self.given.remove(&identifier);
            } else {
                self.given.insert(identifier.clone());
            }
            self.responses.insert(identifier, value);
        }
        Ok(())
    }

    /// Records a play of the media of the media interaction bound to
    /// `response`: its response, the count of plays, goes up by one.
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is interacting, a media interaction inside no content the
    /// session hides is bound to `response`, and its `max-plays` allows
    /// another play.
    pub fn play(
        &mut self,
        content: &ItemContent,
        response: &Identifier,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Interacting, ItemInput::Play)?;
        let Some(Interaction::Media(media)) = content.interaction(response) else {
            return Err(ItemInputError::NoMedia(response.clone()));
        };
        if self.hidden(content).responses.contains(response) {
            return Err(ItemInputError::Hidden(response.clone()));
        }
        let played = match self.responses.get(response) {
            Some(VariableValue::Single(Single::Integer(played))) => *played,
            _ => 0,
        };
        let plays = play(media, response, played)?;
        self.begin_next_attempt();
        self.responses.insert(
            response.clone(),
            VariableValue::Single(Single::Integer(plays)),
        );
        Ok(())
    }

    /// Ends the attempt by the default submission: each end-attempt
    /// response variable is set to false and response processing runs. The
    /// session stays interacting, and a further attempt may begin, where
    /// response processing left the `completionStatus` of an adaptive item
    /// other than `completed`, and where `max-attempts` allows another at an
    /// item that is not adaptive; otherwise it closes (QTI 3.0.1
    /// information model, section 2.5). A session that validates
    /// responses, as its setup says, first checks each response against the
    /// constraints of its interaction.
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, unless the
    /// session is interacting, and, when it validates responses, when a
    /// response breaks a constraint of its interaction.
    pub fn submit(&mut self, content: &ItemContent, at: Timestamp) -> Result<(), ItemInputError> {
        self.end_attempt_by(content, at, None)
    }

    /// Ends the attempt through the end-attempt interaction bound to
    /// `interaction`: its response variable is set to true, every other
    /// end-attempt response variable to false, and response processing
    /// runs. The session then closes or stays interacting as after
    /// [`ItemSession::submit`], except that an attempt the interaction does
    /// not count, as its `count-attempt="false"` says, leaves a further one
    /// at an item that is not adaptive; and the next attempt begins with
    /// `numAttempts` as it is (interpretation INT-046).
    ///
    /// # Errors
    ///
    /// Rejects the input as [`ItemSession::submit`] does, except that the
    /// responses of an attempt the interaction does not count are not
    /// validated (interpretation INT-028); when no end-attempt interaction
    /// is bound to `interaction`; and when content its session hides holds
    /// the interaction.
    pub fn end_attempt(
        &mut self,
        content: &ItemContent,
        at: Timestamp,
        interaction: &Identifier,
    ) -> Result<(), ItemInputError> {
        self.end_attempt_by(content, at, Some(interaction))
    }

    /// Ends the attempt through the end-attempt interaction bound to
    /// `through`, or by the default submission when it is `None`.
    fn end_attempt_by(
        &mut self,
        content: &ItemContent,
        at: Timestamp,
        through: Option<&Identifier>,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Interacting, ItemInput::Submit)?;
        let counted = match through {
            None => true,
            Some(response) => match content.interaction(response) {
                Some(Interaction::EndAttempt(_))
                    if self.hidden(content).responses.contains(response) =>
                {
                    return Err(ItemInputError::Hidden(response.clone()));
                }
                Some(Interaction::EndAttempt(end)) => end.counts(),
                _ => return Err(ItemInputError::NoEndAttempt(response.clone())),
            },
        };
        // An attempt not counted is no submission of the item, which alone
        // validate-responses checks (interpretation INT-028).
        if self.validate_responses && counted {
            self.check_constraints(content)?;
        }
        self.begin_next_attempt();
        self.stop_clock(at);
        if counted {
            self.last_submission.clear();
        }
        self.process_attempt(content, through);
        let further = if content.item().is_adaptive() {
            self.completion_status != CompletionStatus::Completed
        } else {
            !counted || self.attempts_left()
        };
        if further {
            self.ended_attempt = Some(if counted {
                AttemptEnd::Counted
            } else {
                AttemptEnd::Uncounted
            });
            self.interacting_since = Some(at);
        } else {
            self.state = ItemState::Closed;
        }
        Ok(())
    }

    /// Suspends the attempt: the candidate session ends, the responses are
    /// kept, and the session's clock stops until the attempt resumes (QTI
    /// 3.0.1 information model, sections 2.2.1 and 2.2.2.2).
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is interacting.
    pub fn suspend(&mut self, content: &ItemContent, at: Timestamp) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Interacting, ItemInput::Suspend)?;
        self.stop_clock(at);
        self.state = ItemState::Suspended;
        Ok(())
    }

    /// Resumes the suspended attempt in a new candidate session; the
    /// session's clock runs again.
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, and unless
    /// the session is suspended.
    pub fn resume(&mut self, content: &ItemContent, at: Timestamp) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Suspended, ItemInput::Resume)?;
        self.state = ItemState::Interacting;
        self.interacting_since = Some(at);
        Ok(())
    }

    /// Attaches `text`, the candidate's comment, in place of any comment
    /// attached before.
    pub(crate) fn attach_comment(
        &mut self,
        content: &ItemContent,
        text: &str,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.comment = Some(text.to_owned());
        Ok(())
    }

    /// Closes the session because its test, or a timed unit that holds it,
    /// has ended: an attempt in progress, suspended or not, ends and its
    /// responses are processed (interpretation INT-104), as they are after
    /// an attempt not counted, which submitted nothing (INT-028), and an item
    /// never attempted is processed with no response. After an attempt
    /// counted, its outcomes stay. The caller has checked that `content` is
    /// the session's.
    pub(crate) fn close(&mut self, content: &ItemContent, at: Timestamp) {
        if self.state == ItemState::Closed {
            return;
        }
        if self.ended_attempt == Some(AttemptEnd::Uncounted) {
            self.begin_next_attempt();
        }
        self.stop_clock(at);
        self.last_submission.clear();
        if self.ended_attempt.take().is_none() {
            if self.state == ItemState::Initial {
                processing::run(content, self);
            } else {
                self.process_attempt(content, None);
            }
        }
        self.state = ItemState::Closed;
    }

    /// The session, which is initial, closed as [`ItemSession::close`]
    /// closes an item never attempted, whenever that is.
    pub(crate) fn closed_unattempted(mut self, content: &ItemContent) -> Self {
        processing::run(content, &mut self);
        self.state = ItemState::Closed;
        self
    }

    /// The session, which is initial, in the place of one that is lost:
    /// closed after an attempt whose responses nobody knows. Its response
    /// processing counts as stopped until the item is annulled or, where its
    /// rules score no response, has each external score it declares.
    pub(crate) fn closed_without_responses(mut self, content: &ItemContent) -> Self {
        self.responses_lost = true;
        self.num_attempts = 1;
        self.completion_status = self.starting_status();
        if self.unscored(content).next().is_some() {
            self.stopped_processing
                .get_or_insert(StoppedProcessing::Response);
        } else {
            processing::run(content, &mut self);
        }
        self.state = ItemState::Closed;
        self
    }

    /// Submits and closes the session of an item the candidate leaves and
    /// cannot return to: what [awaits its submission](Self::awaits_submission)
    /// is submitted as [`ItemSession::submit`] does, its responses validated
    /// alike, and the session then closes as [`ItemSession::close`] closes
    /// it, since no further attempt can begin.
    pub(crate) fn submit_and_close(
        &mut self,
        content: &ItemContent,
        at: Timestamp,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        if self.awaits_submission() {
            self.submit(content, at)?;
        }
        self.close(content, at);
        Ok(())
    }

    /// Rejects an input with `content` unless it is the content of an item
    /// with the identifier of the session's item, declaring the session's
    /// response, outcome, template, and context variables.
    pub(crate) fn require_content(&self, content: &ItemContent) -> Result<(), ItemInputError> {
        if content.item().identifier == self.item
            && self.responses.keys().eq(content.response_identifiers())
            && self.outcomes.keys().eq(content.outcome_identifiers())
            && self.templates.keys().eq(content.template_identifiers())
            && self
                .context_defaults
                .keys()
                .eq(content.context_identifiers())
        {
            Ok(())
        } else {
            Err(ItemInputError::OtherContent)
        }
    }

    /// Rejects `input` unless the session is in `state`.
    pub(super) fn require_state(
        &self,
        state: ItemState,
        input: ItemInput,
    ) -> Result<(), ItemInputError> {
        if self.state == state {
            Ok(())
        } else {
            Err(ItemInputError::WrongState {
                input,
                state: self.state,
            })
        }
    }

    /// Begins the next attempt when the last ended with a further one
    /// allowed: `numAttempts` goes up unless the attempt ended was not
    /// counted.
    fn begin_next_attempt(&mut self) {
        let Some(end) = self.ended_attempt.take() else {
            return;
        };
        if end == AttemptEnd::Counted {
            self.num_attempts = self.num_attempts.saturating_add(1);
            self.last_submission.clone_from(&self.responses);
        }
        self.since_attempt = Duration::ZERO;
        self.further_attempts = self.further_attempts.saturating_add(1);
    }

    /// Runs response processing on the attempt that has ended, through the
    /// end-attempt interaction bound to `through`, whose response variable is
    /// set to true, or in any other way; every other end-attempt response
    /// variable is set to false (QTI 3.0.1 information model, section 5.45).
    fn process_attempt(&mut self, content: &ItemContent, through: Option<&Identifier>) {
        for (response, _) in content.end_attempts() {
            let chosen = through == Some(response);
            self.responses.insert(
                response.clone(),
                VariableValue::Single(Single::Boolean(chosen)),
            );
        }
        processing::run(content, self);
    }

    /// Runs response processing again on the last attempt, with the
    /// `duration` that it read at its end.
    pub(super) fn process_again(&mut self, content: &ItemContent) {
        let duration = self.duration;
        self.duration = duration.saturating_sub(self.since_attempt);
        processing::run(content, self);
        self.duration = duration;
    }

    /// Adds the time since the attempt began interacting to `duration`.
    fn stop_clock(&mut self, at: Timestamp) {
        if let Some(since) = self.interacting_since.take() {
            let spent = at.since(since);
            self.duration += spent;
            if self.ended_attempt.is_some() {
                self.since_attempt += spent;
            }
            self.stopped_interacting = Some(at);
        }
    }

    /// Whether the session allows an attempt beyond those counted so far at
    /// an item that is not adaptive.
    pub(super) fn attempts_left(&self) -> bool {
        self.max_attempts == 0 || self.num_attempts < i64::from(self.max_attempts)
    }

    /// Records in `recorded`, the responses an input gives that are valid, the
    /// number each text interaction of `content` bound to a number reads from
    /// the string its `string-identifier` variable captures, when the input
    /// gives either and `refused`, the responses it refuses, does not hold the
    /// string; a number given must be that number, and `refused` takes one
    /// that is not (interpretation INT-039).
    fn read_typed_numbers(
        &self,
        content: &ItemContent,
        recorded: &mut BTreeMap<Identifier, VariableValue>,
        refused: &mut Vec<RefusedResponse>,
    ) {
        for (numeric, typed) in content.typed_strings() {
            let unread = refused.iter().any(|response| response.variable == *typed);
            if unread || !recorded.contains_key(numeric) && !recorded.contains_key(typed) {
                continue;
            }
            let Some(declaration) = content.response_declaration(numeric) else {
                continue;
            };
            let string = recorded
                .get(typed)
                .or_else(|| self.responses.get(typed))
                .unwrap_or(&VariableValue::Null);
            let read =
                interaction::read_typed(string, declaration.cardinality, declaration.base_type);
            match recorded.get(numeric) {
                Some(given) if !same(given, &read) => {
                    refused.push(RefusedResponse {
                        variable: numeric.clone(),
                        invalid: InvalidResponse::UntypedNumber,
                    });
                }
                _ => {
                    recorded.insert(numeric.clone(), read);
                }
            }
        }
    }

    /// Rejects the end of an attempt whose responses break constraints the
    /// interactions of `content` declare, naming every constraint each
    /// response breaks.
    fn check_constraints(&self, content: &ItemContent) -> Result<(), ItemInputError> {
        let broken = self.broken_constraints(content, |response| self.responses.get(response));
        if broken.is_empty() {
            Ok(())
        } else {
            Err(ItemInputError::Constraints(broken))
        }
    }

    /// Whether the session refuses to be submitted while the candidate has
    /// given no response: its responses are validated, and an interaction of
    /// `content`, the session's content, declares a constraint that no
    /// response breaks, such as a `min-choices` above 0.
    #[must_use]
    pub fn requires_response(&self, content: &ItemContent) -> bool {
        self.validate_responses && !self.broken_constraints(content, |_| None).is_empty()
    }

    /// The constraints the interactions of `content` declare that the values
    /// `response_to` gives their response variables break, NULL where it
    /// gives none, in the order of the response variables and of the
    /// constraints. An interaction the session hides takes no response, so
    /// its constraints do not apply.
    fn broken_constraints<'v>(
        &self,
        content: &ItemContent,
        response_to: impl Fn(&Identifier) -> Option<&'v VariableValue>,
    ) -> Vec<BrokenConstraint> {
        let hidden = self.hidden(content);
        let mut broken = Vec::new();
        for (response, constraints) in content.constraints() {
            if hidden.responses.contains(response) {
                continue;
            }
            let value = response_to(response).unwrap_or(&VariableValue::Null);
            let hidden = hidden.choices.get(response).map_or(0, BTreeSet::len);
            for constraint in constraints {
                broken.extend(
                    constraint
                        .check(value, hidden)
                        .into_iter()
                        .map(|violation| BrokenConstraint {
                            variable: response.clone(),
                            violation,
                        }),
                );
            }
        }
        broken
    }

    /// What the session keeps from the candidate of `content`, its content.
    /// Finding it copies the body, which an item that hides nothing is
    /// spared.
    pub(super) fn hidden(&self, content: &ItemContent) -> Hidden {
        if content.varies() {
            Hidden::of(self, content)
        } else {
            Hidden::default()
        }
    }
}

/// The choices `value`, a response, names, in order.
fn named_choices(value: &VariableValue) -> impl Iterator<Item = &Identifier> {
    value
        .singles()
        .flat_map(|single| match single {
            Single::Identifier(choice) => [Some(choice), None],
            Single::Pair(pair) | Single::DirectedPair(pair) => {
                [Some(&pair.first), Some(&pair.second)]
            }
            _ => [None, None],
        })
        .flatten()
}

/// The count of plays of `media`, bound to `response`, after `played` plays
/// and one more.
fn play(media: &Media, response: &Identifier, played: i64) -> Result<i64, ItemInputError> {
    media.play(played).ok_or_else(|| ItemInputError::PlayLimit {
        variable: response.clone(),
        allowed: media.max_plays(),
    })
}

/// Whether `given` and `read` are one value: both NULL, or matching as
/// `qti-match` compares them.
fn same(given: &VariableValue, read: &VariableValue) -> bool {
    match (given.is_null(), read.is_null()) {
        (true, true) => true,
        (false, false) => given.matches(read) == Some(true),
        _ => false,
    }
}
