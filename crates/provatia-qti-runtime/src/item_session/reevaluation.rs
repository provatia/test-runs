//! The re-evaluation of a closed item session against another version of
//! its item.

use std::collections::BTreeMap;

use provatia_qti::{BaseType, Cardinality, Identifier, VariableValue};

use super::{Feedback, ItemContent, ItemInput, ItemInputError, ItemSession, ItemState, processing};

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
    /// over, and `version`'s response processing runs on the responses. An
    /// externally scored outcome keeps the value supplied for it when
    /// `version` declares it externally scored alike, and an outcome a CAT
    /// engine set keeps its value when `version` lets an engine set it alike.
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
        session.reevaluated = true;
        session.given.clone_from(&self.given);
        session.completion_status = self.completion_status;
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
        processing::run(version, &mut session);
        for scored in &self.externally_scored {
            let declared = version
                .outcome_declaration(scored)
                .filter(|declaration| declaration.external_scored.is_some())
                .map(|declaration| (declaration.cardinality, declaration.base_type));
            if let Some((identifier, value)) = self
                .outcomes
                .get(scored)
                .and_then(|value| alike(scored, value, declared))
            {
                session.outcomes.insert(identifier, value);
                session.externally_scored.insert(scored.clone());
            }
        }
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
    /// variable that `version` only draws then holds another value than in
    /// this session, as when it draws from a wider range or one value more,
    /// it runs again with the values this session holds in the place of those
    /// drawn, and computes the others from them. A session no attempt began
    /// in showed nothing and holds no answer.
    ///
    /// # Errors
    ///
    /// Rejects an adaptive version once the candidate made several attempts,
    /// each of which it would evaluate from the outcomes of the one before,
    /// and a version that shows the candidate other values nonetheless.
    pub fn check_version(
        &self,
        delivered: &ItemContent,
        version: &ItemContent,
    ) -> Result<(), ItemInputError> {
        self.recreated(delivered, version).map(drop)
    }

    /// The session `version` creates for the candidate of this one, as
    /// [`ItemSession::check_version`] says, with the choice orders, the
    /// responses, the attempts, and the duration of this one.
    fn recreated(
        &self,
        delivered: &ItemContent,
        version: &ItemContent,
    ) -> Result<Self, ItemInputError> {
        if version.item().is_adaptive() && self.num_attempts > 1 {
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
        let contexts: BTreeMap<_, _> = version
            .context_identifiers()
            .map(|identifier| {
                let declared = version
                    .context_declaration(identifier)
                    .map(|declaration| (declaration.cardinality, declaration.base_type));
                self.contexts
                    .get(identifier)
                    .and_then(|value| alike(identifier, value, declared))
                    .unwrap_or_else(|| (identifier.clone(), version.declared_default(identifier)))
            })
            .collect();
        let created = |received: &BTreeMap<Identifier, VariableValue>| {
            let mut session = Self::created(
                version,
                self.seed,
                received,
                template_defaults.clone(),
                self.qti_context.clone(),
                contexts.clone(),
            );
            session.choice_orders.clone_from(&self.choice_orders);
            session.responses.clone_from(&self.responses);
            session.num_attempts = self.num_attempts;
            session.duration = self.duration;
            session
        };
        let mut session = created(&BTreeMap::new());
        let is_moved = version.drawn().iter().any(|variable| {
            self.templates
                .get(variable)
                .is_some_and(|received| session.templates.get(variable) != Some(received))
        });
        if is_moved {
            session = created(&self.templates);
        }
        if self.num_attempts == 0 || self.shows_alike(&session, delivered) {
            Ok(session)
        } else {
            Err(ItemInputError::OtherValues)
        }
    }

    /// Whether `other` shows a candidate `delivered` as this session does
    /// before any feedback: the item presented, the template variables its
    /// portable custom interactions are given, and the default responses
    /// that template processing set. Feedback is left out, since it answers
    /// what the candidate gave, so that what it prints, such as the right
    /// answer, is what a new version may correct.
    fn shows_alike(&self, other: &Self, delivered: &ItemContent) -> bool {
        let item = delivered.item();
        if item.template_declarations.is_empty() && delivered.template_rules().is_empty() {
            return true;
        }
        delivered
            .response_identifiers()
            .all(|response| self.defaults.get(response) == other.defaults.get(response))
            && item
                .portable_custom_interactions()
                .into_iter()
                .flat_map(|interaction| &interaction.template_variables)
                .all(|variable| {
                    self.value_of(&variable.template_identifier)
                        == other.value_of(&variable.template_identifier)
                })
            && self.presented(delivered, Feedback::Withheld)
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
