//! The re-evaluation of a closed item session against another version of
//! its item.

use std::collections::BTreeMap;

use provatia_qti::{BaseType, Cardinality, Identifier, VariableValue};

use super::{Feedback, ItemContent, ItemInput, ItemInputError, ItemSession, ItemState};

impl ItemSession {
    /// Re-evaluates the closed session against `version`, another version of
    /// the item of `content` whose response variables have the identifiers,
    /// cardinalities, and base types of the session's: the session becomes one
    /// of `version`, with the values that [`ItemSession::check_version`]
    /// finds its template processing gives a candidate shown `delivered`,
    /// the version the session was created with, which is `content` unless it
    /// was re-evaluated before. The template defaults and context values the
    /// session was set up with that `version` declares alike, the choice
    /// orders, the recorded responses, the attempts, and `duration` carry
    /// over, and `version`'s response processing runs on the responses, with
    /// the `duration` and the random numbers of the last attempt. An
    /// externally scored outcome keeps the value supplied for it when
    /// `version` declares it externally scored alike, which the rules then
    /// read as [`ItemSession::score_externally`] says, unless `version` gives
    /// it another range than `content`
    /// ([`provatia_qti::OutcomeDeclaration::score_range`]), when the outcome
    /// awaits another. An outcome a CAT engine set keeps its value when
    /// `version` lets an engine set it alike, and awaits a score where that
    /// value lies outside the range.
    ///
    /// # Errors
    ///
    /// Rejects the input with content other than the session's, unless the
    /// session is closed, and when `version` declares a response variable
    /// the session's content does not declare alike, or lacks one it
    /// declares; and as [`ItemSession::check_version`] does.
    pub fn reevaluate(
        &mut self,
        content: &ItemContent,
        delivered: &ItemContent,
        version: &ItemContent,
    ) -> Result<(), ItemInputError> {
        self.require_content(content)?;
        self.require_state(ItemState::Closed, ItemInput::Reevaluate)?;
        if let Some(differing) = content.differing_response(version) {
            return Err(ItemInputError::DifferentResponse(differing.clone()));
        }
        let mut session = self.recreated(delivered, version)?;
        session.state = ItemState::Closed;
        session.given.clone_from(&self.given);
        session.stopped_interacting = self.stopped_interacting;
        session.validate_responses = self.validate_responses;
        session.max_attempts = self.max_attempts;
        session.comment.clone_from(&self.comment);
        session.engine_outcomes = self
            .engine_outcomes
            .iter()
            .filter(|(identifier, value)| {
                version.set_by_engines(identifier) && version.fits_declaration(identifier, value)
            })
            .map(|(identifier, value)| (identifier.clone(), value.clone()))
            .collect();
        session.process_again(version);
        let scores = self.externally_scored.iter().filter_map(|scored| {
            let value = self.outcomes.get(scored)?;
            let range = content.outcome_declaration(scored)?.score_range();
            let declared = version
                .outcome_declaration(scored)
                .filter(|declaration| declaration.external_scored.is_some())
                .filter(|declaration| declaration.score_range() == range)
                .map(|declaration| (declaration.cardinality, declaration.base_type));
            alike(scored, value, declared)
        });
        session.take_scores(version, scores);
        *self = session;
        Ok(())
    }

    /// Checks that `version` can score the answers this session holds, given
    /// to `delivered`, the version the session was created with: that its
    /// response processing gives the outcomes from the responses kept, those
    /// of the last attempt, and its template processing the values the
    /// candidate was shown.
    ///
    /// Template processing runs from the session's seed. Where a template
    /// variable that `version` only draws then holds another value than the
    /// candidate received, as when it draws from a wider range or one value
    /// more, it runs again with the values received in the place of those
    /// drawn, and computes the others from them. A version the session was
    /// re-evaluated against before loses none of them, whatever it declares.
    /// A session no attempt began in showed nothing and holds no answer.
    ///
    /// # Errors
    ///
    /// Rejects any version but an annulled one where the responses are lost
    /// ([`ItemSession::responses_lost`]); an adaptive version, but an annulled
    /// one, once the candidate made several attempts, counted or not, each of
    /// which it would evaluate from the outcomes of the one before; and a
    /// version that shows the candidate other values nonetheless.
    pub fn check_version(
        &self,
        delivered: &ItemContent,
        version: &ItemContent,
    ) -> Result<(), ItemInputError> {
        self.recreated(delivered, version).map(drop)
    }

    /// The session `version` creates for the candidate of this one, as
    /// [`ItemSession::check_version`] says, with the choice orders, the
    /// responses, and the attempts of this one, before the response
    /// processing of the last.
    fn recreated(
        &self,
        delivered: &ItemContent,
        version: &ItemContent,
    ) -> Result<Self, ItemInputError> {
        if self.responses_lost && !version.is_annulled() {
            return Err(ItemInputError::LostResponses);
        }
        if version.item().is_adaptive() && !version.is_annulled() && self.further_attempts > 0 {
            return Err(ItemInputError::EarlierAttempts);
        }
        let template_defaults: BTreeMap<_, _> = self
            .templates
            .keys()
            .filter_map(|identifier| {
                let value = self.defaults.get(identifier)?;
                let declared = version
                    .template_declaration(identifier)
                    .map(|declaration| (declaration.cardinality, declaration.base_type));
                alike(identifier, value, declared)
            })
            .collect();
        // The value first received of a variable holds, whatever a version
        // since has made of it.
        let mut received = self.templates.clone();
        received.extend(self.contexts.clone());
        received.extend(self.received.clone().unwrap_or_default());
        let created = |drawn: &BTreeMap<Identifier, VariableValue>| {
            let mut session = Self::created(
                version,
                self.seed,
                drawn,
                template_defaults.clone(),
                self.qti_context.clone(),
                version.context_values(&received),
            );
            session.choice_orders.clone_from(&self.choice_orders);
            session.responses.clone_from(&self.responses);
            session.responses_lost = self.responses_lost;
            session.num_attempts = self.num_attempts;
            session.completion_status = session.starting_status();
            session.further_attempts = self.further_attempts;
            session.random = self.random;
            session.duration = self.duration;
            session.since_attempt = self.since_attempt;
            session
        };
        let mut session = created(&BTreeMap::new());
        let is_moved = version.drawn().iter().any(|variable| {
            received
                .get(variable)
                .is_some_and(|value| session.templates.get(variable) != Some(value))
        });
        if is_moved {
            session = created(&received);
        }
        session.received = Some(received);
        if self.num_attempts == 0 || self.shows_alike(&session, delivered) {
            Ok(session)
        } else {
            Err(ItemInputError::OtherValues)
        }
    }

    /// Whether `other` shows a candidate `delivered` as this session does
    /// before any feedback: the item presented, the template and context
    /// variables its portable custom interactions are given, and the default
    /// responses, those declared where template processing set none. Feedback
    /// is left out, since it answers what the candidate gave, so that what it
    /// prints, such as the right answer, is what a new version may correct.
    fn shows_alike(&self, other: &Self, delivered: &ItemContent) -> bool {
        let interactions = delivered.item().portable_custom_interactions();
        delivered.response_identifiers().all(|response| {
            self.default_value(delivered, response) == other.default_value(delivered, response)
        }) && interactions.into_iter().all(|interaction| {
            let templates = interaction.template_variables.iter();
            let contexts = interaction.context_variables.iter();
            templates
                .map(|variable| &variable.template_identifier)
                .chain(contexts.map(|variable| &variable.identifier))
                .all(|variable| self.value_of(variable) == other.value_of(variable))
        }) && self.presented(delivered, Feedback::Withheld)
            == other.presented(delivered, Feedback::Withheld)
    }
}

/// `value` of the variable `identifier`, where it fits the cardinality and
/// base type `declared` gives, those of a version that declares the variable.
fn alike(
    identifier: &Identifier,
    value: &VariableValue,
    declared: Option<(Cardinality, Option<BaseType>)>,
) -> Option<(Identifier, VariableValue)> {
    declared
        .is_some_and(|(cardinality, base_type)| value.fits(cardinality, base_type))
        .then(|| (identifier.clone(), value.clone()))
}

#[cfg(test)]
mod tests {
    use provatia_qti::{AssessmentItem, Single};

    use super::*;
    use crate::time::Timestamp;

    /// The rules read what goes on once they have run: `completionStatus`,
    /// which they set themselves, the time counted until the session closes,
    /// the random numbers, and the score a person gives, which those of an
    /// adaptive item read as it was.
    ///
    /// qti/item-processing#Version that scored the session
    ///
    /// The test of interpretation INT-044 of the conformance suite.
    #[test]
    fn re_evaluation_against_the_version_that_scored_a_session_keeps_its_variables() {
        for (adaptive, attempts) in [("false", 2), ("true", 1)] {
            let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" adaptive="ADAPTIVE" time-dependent="true">
                 <qti-outcome-declaration identifier="STATUS" cardinality="single" base-type="identifier"/>
                 <qti-outcome-declaration identifier="SPENT" cardinality="single" base-type="duration"/>
                 <qti-outcome-declaration identifier="DRAWN" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="integer" external-scored="human"/>
                 <qti-outcome-declaration identifier="SUM" cardinality="single" base-type="integer"/>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="SUM"><qti-sum><qti-variable identifier="ESSAY"/><qti-base-value base-type="integer">1</qti-base-value></qti-sum></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="STATUS"><qti-variable identifier="completionStatus"/></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="SPENT"><qti-variable identifier="duration"/></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="DRAWN"><qti-random-integer min="1" max="1000000"/></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
                .replace("ADAPTIVE", adaptive);
            let content = ItemContent::new(AssessmentItem::read(&item).expect("the item reads"))
                .expect("the runtime runs the item");
            let at = Timestamp::from_unix_milliseconds;
            let mut session = ItemSession::new(&content, 1);
            session.max_attempts = 3;
            session.begin(&content, at(0)).expect("an attempt begins");
            for attempt in 1..=attempts {
                session
                    .submit(&content, at(attempt * 1_000))
                    .expect("the attempt ends");
            }
            session.close(&content, at(9_000));
            assert_eq!(
                session.variable(&Identifier::from_static("STATUS")),
                Some(VariableValue::Single(Single::Identifier(
                    Identifier::from_static("unknown")
                ))),
                "the last attempt starts anew"
            );
            let essay = Identifier::from_static("ESSAY");
            let integer = |value| VariableValue::Single(Single::Integer(value));
            let mut scored = session.clone();
            let sum = if adaptive == "true" { 1 } else { 5 };
            scored.outcomes.extend([
                (essay.clone(), integer(4)),
                (Identifier::from_static("SUM"), integer(sum)),
            ]);
            scored.externally_scored.insert(essay.clone());
            session
                .score_externally(&content, &essay, integer(4))
                .expect("a person scores the essay");
            assert_eq!(session, scored, "adaptive: {adaptive}");
            scored.received = Some(BTreeMap::new());
            for _ in 0..2 {
                session
                    .reevaluate(&content, &content, &content)
                    .expect("the version scored the session");
                assert_eq!(session, scored, "adaptive: {adaptive}");
            }
            assert_eq!(
                ItemSession::restore(&content, &session.save()).expect("the session restores"),
                scored
            );
        }
    }
}
