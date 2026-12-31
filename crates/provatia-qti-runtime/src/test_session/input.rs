//! The inputs a test session takes: each checks what it needs before it
//! changes the session, which a rejected input leaves as it was.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::{Identifier, VariableValue};

use super::instance::ItemInstance;
use super::navigation::Destination;
use super::timing::Unit;
use super::{ItemKey, Move, Phase, Plan, TestContent, TestInputError, TestSession};
use crate::item_session::{ItemContent, ItemInputError, ItemSession, ItemState};
use crate::processing::is_scored_by_engine;
use crate::time::Timestamp;

/// The score an external scorer gave one outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalScore {
    /// The item whose outcome it is, or `None` for one of the test.
    pub key: Option<ItemKey>,
    /// The outcome.
    pub outcome: Identifier,
    /// The score.
    pub value: VariableValue,
}

impl TestSession {
    /// Begins an attempt at the current item.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not
    /// the session's, or when the item session rejects it.
    pub fn begin(&mut self, content: &TestContent, at: Timestamp) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            let mut is_first = false;
            session.apply_to_item(content, session.position, |session, item| {
                is_first = session.state() == ItemState::Initial;
                session.begin(item, at)
            })?;
            if is_first {
                let limits = session.limits(content, &Unit::Item(session.position));
                let minimum = limits.and_then(|limits| limits.minimum);
                session.item_begun = minimum.map_or(Duration::ZERO, |_| session.test_duration);
            }
            session.note_unreported(content, session.position);
            Ok(())
        })
    }

    /// Submits the item of `key`: its attempt ends, response processing
    /// runs, and then the test's outcome processing. The item is the current
    /// one or one the candidate has left in a nonlinear part, as
    /// [`TestSession::respond`] takes responses.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not
    /// the session's, in a part that submits its items simultaneously, for
    /// an item the session does not present or, in a part navigated in
    /// linear mode, that is not current, when the item session rejects it,
    /// as it does while the item is suspended, and unless the items
    /// [`TestSession::items_needed_to_submit`] gives were restored.
    pub fn submit(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            session.require_individual(content)?;
            session.require_outcomes_ready(content)?;
            let index = session.require_index(content, key)?;
            session.require_responded(content, index)?;
            session.apply_to_named_item(content, at, index, |session, item| {
                session.submit(item, at)
            })?;
            session.process_submission(content);
            session.end_late(content, at, index);
            Ok(())
        })
    }

    /// The candidate activates the end-attempt interaction bound to
    /// `interaction` in the item of `key`, which need not be the current
    /// item: the attempt at the item ends as [`ItemSession::end_attempt`]
    /// ends it, and then the test's outcome processing runs. An attempt the
    /// interaction ends is not held to `allow-skipping`, since the
    /// interaction is itself the candidate's response.
    ///
    /// # Errors
    ///
    /// Rejects the input as [`TestSession::submit`] does, except for
    /// `allow-skipping`, and when the item session rejects it, as it does
    /// when no end-attempt interaction is bound to `interaction`.
    pub fn end_attempt(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
        interaction: &Identifier,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            session.require_individual(content)?;
            session.require_outcomes_ready(content)?;
            let index = session.require_index(content, key)?;
            session.apply_to_named_item(content, at, index, |session, item| {
                session.end_attempt(item, at, interaction)
            })?;
            session.process_submission(content);
            session.end_late(content, at, index);
            Ok(())
        })
    }

    /// Moves to another item of the current test part. The session of the
    /// item left is suspended if it is interacting, and that of the item
    /// reached resumes if it is suspended (QTI 3.0.1 information model,
    /// sections 2.2.1 and 2.8.2); in a part navigated in linear mode with
    /// individual submission, the item left is submitted and its session
    /// closes, and the test's outcome processing runs before the move's
    /// branch rules and pre-conditions are evaluated (QTI 3 Best Practices
    /// and Implementation Guide, section 4.5.3). A move needs the items
    /// [`TestSession::items_needed`] gives restored.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that has no
    /// item at the candidate's position, when the move leads outside the
    /// part, in a part navigated in linear mode unless it is to the next
    /// item, when a minimum time or an item that may not be skipped holds
    /// the candidate, when the item session rejects the submission of the
    /// item left, as it does when a response it validates breaks a
    /// constraint of its interaction, and unless the items it needs were
    /// restored.
    pub fn navigate(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        to: Move,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            match session.check_move(content, at, to)? {
                Destination::Forward => session.forward(content, at),
                Destination::Stage(slot) => {
                    session.leave_item(content, at, session.position)?;
                    let test_part = session.test_part.clone();
                    if let Some(section) = session.adaptive_at(content, slot, &test_part) {
                        session.await_stage(at, slot, &test_part, section);
                    }
                    Ok(())
                }
                Destination::Item(target) => {
                    if target != session.position {
                        session.leave_item(content, at, session.position)?;
                        session.reach_item(content, at, target)?;
                    }
                    session.position = target;
                    Ok(())
                }
            }
        })
    }

    /// The candidate ends the current test part: its item sessions close as
    /// those of an ended test do, and outcome processing runs; the session
    /// moves to the first item of the next test part its pre-conditions
    /// allow, or the test ends after the last.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not
    /// the session's, when a minimum time holds the candidate, and unless
    /// every item session was restored.
    pub fn end_test_part(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.check_end_part(content, at)?;
            session.cut_part(content, at);
            Ok(())
        })
    }

    /// Suspends the session: the session of the current item is suspended
    /// if it is interacting, the time of the test, its parts, and its
    /// sections stands still, and the session accepts no candidate input
    /// until it resumes (QTI 3.0.1 information model, sections 2.2.1 and
    /// 2.2.2.2, and interpretation INT-006). A session that awaits a stage
    /// of an adaptive section still awaits it while suspended: a stage
    /// supplied meanwhile is taken, and the session presents it, or moves
    /// past the section a stage of no items ends, once it resumes.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, while the session is
    /// suspended, with content that is not the session's, and unless the
    /// current item was restored.
    pub fn suspend(&mut self, content: &TestContent, at: Timestamp) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            if let Phase::Awaiting { section } = &session.phase {
                // No item session is interacting, and the session's time
                // stands still already, but in a scheduled test part.
                let awaiting = Some(section.clone());
                session.phase = Phase::Suspended { awaiting };
                session.clock = None;
                return Ok(());
            }
            if session.opening.is_some() && session.phase == Phase::Interacting {
                // No item session is interacting, and the session's time
                // stands still already.
                session.phase = Phase::Suspended { awaiting: None };
                return Ok(());
            }
            session.accept(content)?;
            session.leave_item(content, at, session.position)?;
            session.phase = Phase::Suspended { awaiting: None };
            session.clock = None;
            Ok(())
        })
    }

    /// Resumes the suspended session: the time of the test, its parts, and
    /// its sections runs again, and so does the session of the current item
    /// if the suspension suspended it. A session suspended while it awaited
    /// a stage awaits it again, its time standing still, unless a stage of
    /// no items, or the news that none will come, ended the section
    /// meanwhile, which the session then moves past.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, unless the session is
    /// suspended, with content that is not the session's, unless the
    /// current item was restored, and, when the section the session awaited
    /// ended while it was suspended, unless every item session was
    /// restored.
    pub fn resume(&mut self, content: &TestContent, at: Timestamp) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            let awaiting = match &session.phase {
                Phase::Closed => return Err(TestInputError::Closed),
                Phase::Suspended { awaiting } => awaiting.clone(),
                Phase::Interacting | Phase::Awaiting { .. } => {
                    return Err(TestInputError::NotSuspended);
                }
            };
            if let Some(section) = awaiting {
                return session.resume_awaiting(content, at, section);
            }
            if session.opening.is_some() {
                return session.resume_opening(content, at);
            }
            session.require_restored(content, session.position)?;
            session.reach_item(content, at, session.position)?;
            session.phase = Phase::Interacting;
            session.clock = Some(at);
            Ok(())
        })
    }

    /// The delivery system terminates the test, wherever the session stands,
    /// suspended or awaiting a stage included: every item session closes,
    /// the responses of attempts still open are processed, items never
    /// attempted are processed with no response, and outcome processing
    /// runs. No minimum time holds it.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, and unless every item
    /// session was restored.
    pub fn terminate(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            if session.phase == Phase::Closed {
                return Err(TestInputError::Closed);
            }
            session.require_all_restored(content)?;
            session.cut_test(content, at);
            Ok(())
        })
    }

    /// Takes `scores`, which external scorers gave outcomes declared
    /// `external-scored`, into the session, each in the place of a score
    /// given before, and reruns outcome processing once, in which an outcome
    /// of the test keeps its score: those of a closed item during the test
    /// or after it has ended, and those of the test, NULL included, once it
    /// has ended. The items the session presents stay as they are: a test
    /// part that a pre-condition skipped before the score stays skipped.
    ///
    /// # Errors
    ///
    /// Rejects all of them when it rejects one: for an item the session does
    /// not present, as the item session rejects it, for an outcome of the
    /// test before the test has ended, for one the test does not declare
    /// `external-scored`, and for a value of another cardinality or base
    /// type than the outcome's; and unless every item session was restored.
    pub fn score_externally(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        scores: impl IntoIterator<Item = ExternalScore>,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.require_all_restored(content)?;
            let mut revised = session.clone();
            for score in scores {
                revised.take_score(content, score)?;
            }
            revised.process_outcomes(content);
            *session = revised;
            Ok(())
        })
    }

    /// Takes one score of [`Self::score_externally`], whose outcome
    /// processing follows.
    fn take_score(
        &mut self,
        content: &TestContent,
        ExternalScore {
            key,
            outcome,
            value,
        }: ExternalScore,
    ) -> Result<(), TestInputError> {
        if let Some(key) = key {
            let index = self
                .position_of(&key)
                .ok_or(TestInputError::UnknownItem(key))?;
            return self.apply_to_item(content, index, |session, item| {
                session.score_externally(item, &outcome, value)
            });
        }
        if self.phase != Phase::Closed {
            return Err(TestInputError::NotEnded);
        }
        let declaration = content
            .test()
            .outcome_declaration(&outcome)
            .filter(|declaration| declaration.external_scored.is_some())
            .ok_or_else(|| TestInputError::NotExternallyScored(outcome.clone()))?;
        let value = value.normalized();
        if !value.fits(declaration.cardinality, declaration.base_type) {
            return Err(TestInputError::WrongType(outcome));
        }
        self.drop_reported_with(&outcome);
        self.external_scores.insert(outcome, value);
        Ok(())
    }

    /// The test's outcomes declared `external-scored` that await their score:
    /// each `content` declares so to which neither an external scorer nor a
    /// CAT engine has given one, or an engine that has yet to answer its last
    /// report ([`TestSession::last_reports`]).
    #[must_use]
    pub fn awaiting_external_test_scores<'c>(
        &self,
        content: &'c TestContent,
    ) -> Vec<&'c Identifier> {
        content
            .test()
            .outcome_declarations
            .iter()
            .filter(|declaration| {
                let outcome = &declaration.identifier;
                declaration.external_scored.is_some()
                    && !self.external_scores.contains_key(outcome)
                    && (!is_scored_by_engine(declaration, &self.engine_outcomes)
                        || self.awaits_last_outcome(outcome))
            })
            .map(|declaration| &declaration.identifier)
            .collect()
    }

    /// Re-evaluates the closed item of `key` against `version`, another
    /// version of its item, as [`ItemSession::reevaluate`] does, during the
    /// test or after it has ended, and reruns outcome processing, which reads
    /// what the version declares, such as its correct responses; the items
    /// the session presents stay as they are, and so does what a CAT engine
    /// set, which [`TestSession::outdated_outcomes`] then gives. From then on
    /// the session runs, and restores, with content that carries the version
    /// ([`TestContent::with_item_version`]). The other instances of an item
    /// presented more than once are re-evaluated in turn, with that content;
    /// until the last is, a session whose version declares other variables
    /// does not restore, and rejects any other input that needs one left.
    ///
    /// # Errors
    ///
    /// Rejects the input for an item the session does not present, as the
    /// item session rejects it, against a version that the content does not
    /// take, with content that does not carry the version an item was
    /// re-evaluated against before, and unless every item session was
    /// restored.
    pub fn reevaluate(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
        version: &ItemContent,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.require_reevaluable(content, &key.reference)?;
            let index = session
                .position_of(key)
                .ok_or_else(|| TestInputError::UnknownItem(key.clone()))?;
            let versioned = content
                .with_item_version(&key.reference, version.clone())
                .map_err(TestInputError::ItemVersion)?;
            let version = version.scoring(session.given.holds(index));
            let before = session.outcomes_begun(key);
            session.apply_to_item(content, index, |item_session, item| {
                let delivered = content.delivered_item(&key.reference).unwrap_or(item);
                let own = content.item_of(&key.reference, item_session);
                item_session.reevaluate(own.unwrap_or(item), delivered, version)
            })?;
            if let Some(before) = before {
                session.record_counted(content, key, before);
            }
            session.process_outcomes(&versioned);
            Ok(())
        })
    }

    /// Runs the outcome processing of `content`, the session's content with
    /// the scoring of another version of its test
    /// ([`provatia_qti::ResolvedTest::compare_scoring`]), over the item
    /// sessions as they are. From then on the session runs, and restores,
    /// with `content`.
    ///
    /// # Errors
    ///
    /// Rejects the input with content that is not the session's, and unless
    /// every item session was restored.
    pub fn reevaluate_outcomes(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.require_all_restored(content)?;
            session.process_outcomes(content);
            Ok(())
        })
    }

    /// The candidate ends the test: every item session closes, the responses
    /// of attempts still open are processed, items never attempted are
    /// processed with no response, and outcome processing runs.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not
    /// the session's, when a minimum time holds the candidate, and unless
    /// every item session was restored.
    pub fn end_test(&mut self, content: &TestContent, at: Timestamp) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.check_end_test(content, at)?;
            session.cut_test(content, at);
            Ok(())
        })
    }

    /// Rejects an input that submits or leaves the item at `index`, which
    /// its item session control does not allow to be skipped, while the
    /// candidate has given it no response other than the default of its
    /// variable. An item that declares no response variable is never
    /// skipped: "By definition, an item with no response variables cannot
    /// be skipped" (QTI 3.0.1 information model, section 7.19.6). Nor is a
    /// closed item: the same section forbids candidates "to submit the item"
    /// without a response, and an item that a maximum time closed is no
    /// longer the candidate's to submit.
    pub(super) fn require_responded(
        &self,
        content: &TestContent,
        index: usize,
    ) -> Result<(), TestInputError> {
        let instance = self.require_restored(content, index)?;
        let Some(place) = self.place_at(content, index) else {
            return Err(TestInputError::OtherContent);
        };
        let responded = place.item.response_identifiers().next().is_none()
            || match &instance.session {
                Some(session) => {
                    session.state() == ItemState::Closed || session.responded(&place.item)
                }
                None => self.has_ended(content, place),
            };
        match self.key_at(index) {
            Some(key) if !place.control.allow_skipping && !responded => {
                Err(TestInputError::Skipped(key.clone()))
            }
            _ => Ok(()),
        }
    }

    /// Rejects a submission of an item in a test part that submits its items
    /// simultaneously.
    fn require_individual(&self, content: &TestContent) -> Result<(), TestInputError> {
        if content.simultaneous(&self.test_part) {
            Err(TestInputError::Simultaneous)
        } else {
            Ok(())
        }
    }

    /// Applies `change` to the session of the item at `index` when it is in
    /// the state `state`, an item whose session has not been needed being
    /// initial; the item must be restored.
    fn change_item(
        &mut self,
        content: &TestContent,
        index: usize,
        state: ItemState,
        change: impl FnOnce(&mut ItemSession, &ItemContent) -> Result<(), ItemInputError>,
    ) -> Result<(), TestInputError> {
        let current = self
            .require_restored(content, index)?
            .session
            .as_ref()
            .map_or(ItemState::Initial, ItemSession::state);
        if current == state {
            self.apply_to_item(content, index, change)?;
            self.note_unreported(content, index);
        }
        Ok(())
    }

    /// Suspends the session of the item at `position`, which the candidate
    /// leaves, if it is interacting: the candidate session ends, and its
    /// time stands still until the candidate returns (QTI 3.0.1 information
    /// model, sections 2.2.1 and 2.8.2).
    pub(super) fn leave_item(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        position: usize,
    ) -> Result<(), TestInputError> {
        self.change_item(
            content,
            position,
            ItemState::Interacting,
            |session, item| session.suspend(item, at),
        )
    }

    /// Submits the item at `position`, which the candidate leaves in a test
    /// part navigated in linear mode with individual submission and cannot
    /// return to: its session closes as [`ItemSession::submit_and_close`]
    /// closes it, and the test's outcome processing runs, so that the branch
    /// rules and pre-conditions the move then evaluates read its outcomes
    /// (QTI 3 Best Practices and Implementation Guide, section 4.5.3).
    pub(super) fn submit_left_item(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        position: usize,
    ) -> Result<(), TestInputError> {
        self.apply_to_item(content, position, |session, item| {
            session.submit_and_close(item, at)
        })?;
        self.process_submission(content);
        Ok(())
    }

    /// Resumes the session of the item at `position`, which the candidate
    /// reaches, if it is suspended.
    pub(super) fn reach_item(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        position: usize,
    ) -> Result<(), TestInputError> {
        self.change_item(content, position, ItemState::Suspended, |session, item| {
            session.resume(item, at)
        })
    }

    /// The instance of the item at `position`, rejecting an input that needs
    /// it unless it was restored, and one with content that lacks its item
    /// reference, places it elsewhere where it fixes the plan, or whose item
    /// is not that of its item session.
    pub(super) fn require_restored(
        &self,
        content: &TestContent,
        position: usize,
    ) -> Result<&ItemInstance, TestInputError> {
        let Some(key) = self.key_at(position) else {
            return Err(TestInputError::OtherContent);
        };
        let Some(instance) = self.items.get(&position) else {
            return Err(TestInputError::NotRestored(key.clone()));
        };
        let Some(place) = self.place_at(content, position) else {
            return Err(TestInputError::OtherContent);
        };
        let reevaluated = instance
            .session
            .as_ref()
            .is_some_and(ItemSession::reevaluated);
        let other_item = instance
            .session
            .as_ref()
            .is_some_and(|session| session.require_content(&place.item).is_err());
        // A reference with no occurrence number has one instance, which the
        // content carries a version of only once it was re-evaluated; the
        // instances of a numbered reference are checked together on restore.
        let carries = content.carries_version(&place.key.reference);
        let unversioned = !reevaluated && carries && !content.numbered(&place.key.reference);
        if other_item || (reevaluated && !carries) || unversioned {
            Err(TestInputError::OtherContent)
        } else {
            Ok(instance)
        }
    }

    /// Rejects the re-evaluation of an instance of `reference` as
    /// [`TestSession::require_all_restored`] does any input that needs every
    /// item, but admits an instance of `reference` whose item stood in its
    /// place before the version that another was re-evaluated against.
    fn require_reevaluable(
        &self,
        content: &TestContent,
        reference: &Identifier,
    ) -> Result<(), TestInputError> {
        let shared = content.numbered(reference) && content.carries_version(reference);
        for position in 0..self.plan.len() {
            let session = self
                .key_at(position)
                .filter(|key| shared && key.reference == *reference)
                .and_then(|_| self.items.get(&position)?.session.as_ref());
            if session.is_none_or(|session| content.item_of(reference, session).is_none()) {
                self.require_restored(content, position)?;
            }
        }
        Ok(())
    }

    /// Rejects an input that needs every item unless each was restored, with
    /// content that has its references where the plan places them.
    pub(super) fn require_all_restored(&self, content: &TestContent) -> Result<(), TestInputError> {
        for position in 0..self.plan.len() {
            self.require_restored(content, position)?;
        }
        Ok(())
    }
}

impl<P: Plan> TestSession<P> {
    /// Records responses to the item of `key`: the current item, or, in a
    /// part navigated in nonlinear mode, an item whose attempt has begun and
    /// that the candidate has left, as when the candidate answers it from
    /// another window. A left item takes them in a candidate session of no
    /// duration at `at`, and stays suspended, its time standing still.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not the
    /// session's, for an item the candidate cannot be at: one of another test
    /// part, or, in a part navigated in linear mode, another than the current
    /// one; and when the item session rejects it, as it does before an attempt
    /// at the item begins, while it is suspended, and once the item is closed.
    pub fn respond(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
        responses: BTreeMap<Identifier, VariableValue>,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            let index = session.require_index(content, key)?;
            session.apply_to_named_item(content, at, index, |session, item| {
                session.respond(item, responses)
            })
        })
    }

    /// Records a play of the media of the media interaction bound to
    /// `response` in the item of `key`, the current item or one the
    /// candidate has left in a nonlinear part, as [`TestSession::respond`]
    /// takes responses.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not the
    /// session's, for an item the candidate cannot be at: one of another test
    /// part, or, in a part navigated in linear mode, another than the current
    /// one; and when the item session rejects it.
    pub fn play(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
        response: &Identifier,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            let index = session.require_index(content, key)?;
            session.apply_to_named_item(content, at, index, |session, item| {
                session.play(item, response)
            })
        })
    }

    /// Attaches `text`, the candidate's comment, to the item of `key`, which
    /// need not be the current item, in place of any comment attached
    /// before, where its item session control allows comments. The comment
    /// is held with the item session, and no processing reads it.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, with content that is not the
    /// session's, for an item the candidate cannot be at, as
    /// [`TestSession::respond`] rejects it, and unless the item's session
    /// control allows comments.
    pub fn comment(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        key: &ItemKey,
        text: &str,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.accept(content)?;
            let index = session.require_index(content, key)?;
            let allowed = session
                .place_at(content, index)
                .is_some_and(|place| place.control.allow_comment);
            if !allowed {
                return Err(TestInputError::Comment(key.clone()));
            }
            session.apply_to_item(content, index, |session, item| {
                session.attach_comment(item, text)
            })
        })
    }

    /// Applies `input`, by which the candidate changes an item, to the
    /// suspended session, as where they gave it before the suspension and it
    /// arrives after: every item takes it in a candidate session of no
    /// duration, as [`TestSession::respond`] has an item take it that the
    /// candidate has left, the current one included. No time passes, and the
    /// session stays suspended.
    ///
    /// ```
    /// # use provatia_qti_runtime::{TestInputError, TestSession, TestState};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.begin(&content, start)?;
    /// session.suspend(&content, start)?;
    /// let late = session.respond(&content, start, &i1, mars.clone());
    /// assert_eq!(late, Err(TestInputError::Suspended));
    /// session.during_suspension(|session| {
    ///     session.respond(&content, start, &i1, mars)
    /// })?;
    /// assert_eq!(session.state(), TestState::Suspended);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Rejects the input as `input` does, unless the session is suspended,
    /// and while it awaits a stage or the opening of its part, when the
    /// candidate is at no item.
    pub fn during_suspension(
        &mut self,
        input: impl FnOnce(&mut Self) -> Result<(), TestInputError>,
    ) -> Result<(), TestInputError> {
        match &self.phase {
            Phase::Suspended { awaiting: None } if self.opening.is_none() => {}
            Phase::Suspended { .. } => return Err(TestInputError::Suspended),
            Phase::Closed => return Err(TestInputError::Closed),
            Phase::Interacting | Phase::Awaiting { .. } => {
                return Err(TestInputError::NotSuspended);
            }
        }
        self.phase = Phase::Interacting;
        let changed = input(self);
        self.phase = Phase::Suspended { awaiting: None };
        changed
    }

    /// The position of the item of `key`; an input naming an item the
    /// session does not present is rejected, or, without its whole plan, an
    /// item it does not hold; and so is one naming an item the candidate
    /// cannot be at: another than the current one in a part navigated in
    /// linear mode, and one of another part.
    fn require_index(&self, content: &TestContent, key: &ItemKey) -> Result<usize, TestInputError> {
        let position = self
            .position_of(key)
            .ok_or_else(|| match self.plan.items() {
                Some(_) => TestInputError::UnknownItem(key.clone()),
                None => TestInputError::NotRestored(key.clone()),
            })?;
        let reached = if content.linear(&self.test_part) {
            position == self.position
        } else {
            self.in_current_part(content, position)
        };
        if reached {
            Ok(position)
        } else {
            Err(TestInputError::NotCurrent(key.clone()))
        }
    }

    /// Rejects an input once the test has ended, while the session is
    /// suspended, awaits a stage, or awaits the opening of its part, and one
    /// with content that has no item at the candidate's position.
    pub(super) fn accept(&self, content: &TestContent) -> Result<(), TestInputError> {
        match self.phase {
            Phase::Closed => Err(TestInputError::Closed),
            Phase::Suspended { .. } => Err(TestInputError::Suspended),
            Phase::Awaiting { .. } => Err(TestInputError::AwaitingStage),
            Phase::Interacting if self.opening.is_some() => Err(TestInputError::AwaitingOpening),
            Phase::Interacting => {
                if self.place_at(content, self.position).is_some() {
                    Ok(())
                } else {
                    Err(TestInputError::OtherContent)
                }
            }
        }
    }

    /// Applies `input` to the session of the item at `index`, after checking
    /// that `content` names the item's reference there; the item session's
    /// rejection of another item's content is the test session's. A session
    /// derived for the input is kept only once it accepts it, so that a
    /// rejected input leaves the test session as it was.
    pub(super) fn apply_to_item(
        &mut self,
        content: &TestContent,
        index: usize,
        input: impl FnOnce(&mut ItemSession, &ItemContent) -> Result<(), ItemInputError>,
    ) -> Result<(), TestInputError> {
        let Some(place) = self.place_at(content, index) else {
            return Err(TestInputError::OtherContent);
        };
        let Some(instance) = self.items.get(&index) else {
            let key = self.plan.key_at(index).cloned();
            return Err(match key {
                Some(key) => TestInputError::NotRestored(key),
                None => TestInputError::OtherContent,
            });
        };
        let mut session = instance
            .session
            .clone()
            .unwrap_or_else(|| self.derived_session(content, place, (index, instance)));
        input(&mut session, &place.item).map_err(|error| {
            if error == ItemInputError::OtherContent {
                TestInputError::OtherContent
            } else {
                TestInputError::Item(error)
            }
        })?;
        if let Some(instance) = self.items.get_mut(&index) {
            instance.session = Some(session);
        }
        Ok(())
    }

    /// Applies `input`, at `at`, to the session of the item at `index`, which
    /// an input names: as [`TestSession::apply_to_item`] does, and, for an
    /// item whose session is suspended, as one of a nonlinear part that the
    /// candidate has left, or the current one [during a
    /// suspension](TestSession::during_suspension), as a candidate session of
    /// no duration at `at`, as when the candidate answers it from another
    /// window: the session resumes, takes the input, and is suspended again if
    /// it is still interacting. Where the test's time stands still, it was
    /// suspended when it was before, and not at `at`.
    fn apply_to_named_item(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        index: usize,
        input: impl FnOnce(&mut ItemSession, &ItemContent) -> Result<(), ItemInputError>,
    ) -> Result<(), TestInputError> {
        let left = self
            .items
            .get(&index)
            .and_then(|instance| instance.session.as_ref())
            .is_some_and(|session| session.state() == ItemState::Suspended);
        if !left {
            return self.apply_to_item(content, index, input);
        }
        let stands_still = self.clock.is_none();
        self.apply_to_item(content, index, |session, item| {
            let mut answered = session.clone();
            answered.resume(item, at)?;
            input(&mut answered, item)?;
            if answered.state() == ItemState::Interacting {
                answered.suspend(item, at)?;
                if stands_still {
                    answered.set_stopped_interacting(session.stopped_interacting());
                }
            }
            *session = answered;
            Ok(())
        })?;
        self.note_unreported(content, index);
        Ok(())
    }
}
