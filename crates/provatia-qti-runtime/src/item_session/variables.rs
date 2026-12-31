//! The variables of an item session: the built-in ones, the value, type,
//! default, and correct response of each, and all of them as the session's
//! expressions read them.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use provatia_qti::{BaseType, Cardinality, Identifier, Single, VariableValue, enumeration};

use super::{AttemptEnd, ItemContent, ItemSession, ItemState};
use crate::expression::{Pattern, Variables, Work};
use crate::random::Random;

/// The built-in variable `numAttempts`.
pub(super) static NUM_ATTEMPTS: LazyLock<Identifier> =
    LazyLock::new(|| Identifier::from_static("numAttempts"));
/// The built-in variable `duration`.
pub(super) static DURATION: LazyLock<Identifier> =
    LazyLock::new(|| Identifier::from_static("duration"));
/// The built-in variable `completionStatus`.
pub(super) static COMPLETION_STATUS: LazyLock<Identifier> =
    LazyLock::new(|| Identifier::from_static("completionStatus"));
/// The outcome variable of the performance on an item, a float where the item
/// declares it (QTI 3.0.1 information model, section 2.2.2.3).
pub(super) static SCORE: LazyLock<Identifier> = LazyLock::new(|| Identifier::from_static("SCORE"));
/// The built-in context variable `QTI_CONTEXT`.
pub(crate) static QTI_CONTEXT: LazyLock<Identifier> =
    LazyLock::new(|| Identifier::from_static("QTI_CONTEXT"));

enumeration! {
    /// The values of `completionStatus`, whose tokens are their QTI
    /// identifiers (QTI 3.0.1 information model, section 2.2.2.3).
    pub(crate) CompletionStatus {
        /// The candidate has experienced enough of the item to consider it
        /// completed; response processing setting it closes the session of
        /// an adaptive item.
        Completed = "completed",
        /// The candidate has not experienced enough of the item to consider
        /// it completed.
        Incomplete = "incomplete",
        /// The value before an attempt begins: the candidate is considered
        /// not to have used the item.
        NotAttempted = "not_attempted",
        /// The value once an attempt begins: no assertion on completion can
        /// be made.
        Unknown = "unknown",
    }
}

enumeration! {
    /// A variable every item session has, which the item does not declare,
    /// whose token is its identifier.
    pub(crate) BuiltIn {
        NumAttempts = "numAttempts",
        Duration = "duration",
        CompletionStatus = "completionStatus",
    }
}

impl BuiltIn {
    /// The identifier expressions name the variable by.
    pub(crate) fn identifier(self) -> &'static Identifier {
        match self {
            BuiltIn::NumAttempts => &NUM_ATTEMPTS,
            BuiltIn::Duration => &DURATION,
            BuiltIn::CompletionStatus => &COMPLETION_STATUS,
        }
    }

    /// The variable's base type, `duration` for `duration` (interpretation
    /// INT-040); every built-in variable has single cardinality.
    const fn base_type(self) -> BaseType {
        match self {
            BuiltIn::NumAttempts => BaseType::Integer,
            BuiltIn::Duration => BaseType::Duration,
            BuiltIn::CompletionStatus => BaseType::Identifier,
        }
    }
}

impl ItemSession {
    /// The value of a variable: a response, an outcome, a template variable,
    /// a context variable, or one of the built-in `numAttempts`, `duration`,
    /// `completionStatus`, and `QTI_CONTEXT`.
    #[must_use]
    pub fn variable(&self, identifier: &Identifier) -> Option<VariableValue> {
        self.value_of(identifier).map(Cow::into_owned)
    }

    /// The value of a variable as the expressions of a test read it: as
    /// [`ItemSession::variable`] gives it, but for a response, whose value is
    /// that of the last submission, and NULL before the first.
    pub(crate) fn submitted(&self, identifier: &Identifier) -> VariableValue {
        let value = if self.responses.contains_key(identifier) {
            self.submission()
                .and_then(|responses| responses.get(identifier).cloned())
        } else {
            self.variable(identifier)
        };
        value.unwrap_or(VariableValue::Null)
    }

    /// The responses of the last submission, which the end of an attempt that
    /// counts makes, and that of the session; `None` before the first
    /// (interpretation INT-095).
    pub(crate) fn submission(&self) -> Option<&BTreeMap<Identifier, VariableValue>> {
        if self.state == ItemState::Closed || self.ended_attempt == Some(AttemptEnd::Counted) {
            return Some(&self.responses);
        }
        (!self.last_submission.is_empty()).then_some(&self.last_submission)
    }

    /// The value of a variable, as [`ItemSession::variable`] gives it, not
    /// copied where the session holds it.
    pub(super) fn value_of(&self, identifier: &Identifier) -> Option<Cow<'_, VariableValue>> {
        let Some(built_in) = BuiltIn::from_token(identifier.as_str()) else {
            return self
                .responses
                .get(identifier)
                .or_else(|| self.engine_outcomes.get(identifier))
                .or_else(|| self.outcomes.get(identifier))
                .or_else(|| self.templates.get(identifier))
                .or_else(|| self.contexts.get(identifier))
                .or_else(|| self.context_defaults.get(identifier))
                .or_else(|| (*identifier == *QTI_CONTEXT).then_some(&self.qti_context))
                .map(Cow::Borrowed);
        };
        Some(Cow::Owned(VariableValue::Single(match built_in {
            BuiltIn::NumAttempts => Single::Integer(self.num_attempts),
            BuiltIn::Duration => Single::Duration(self.duration.as_secs_f64()),
            BuiltIn::CompletionStatus => {
                Single::Identifier(Identifier::from_static(self.completion_status.token()))
            }
        })))
    }

    /// The outcomes that response processing, or a scorer, gave the session.
    pub(crate) fn processed_outcomes(&self) -> &BTreeMap<Identifier, VariableValue> {
        &self.outcomes
    }

    /// The outcomes the CAT engine of the item's adaptive section has set,
    /// those the item does not declare included.
    pub fn engine_outcomes(&self) -> impl Iterator<Item = (&Identifier, &VariableValue)> {
        self.engine_outcomes.iter()
    }

    /// The identifiers of every variable of the session, built-in ones
    /// first.
    pub fn variable_identifiers(&self) -> impl Iterator<Item = &Identifier> {
        BuiltIn::ALL
            .iter()
            .map(|built_in| -> &Identifier { built_in.identifier() })
            .chain(std::iter::once(&*QTI_CONTEXT))
            .chain(self.responses.keys())
            .chain(self.outcomes.keys())
            .chain(
                self.engine_outcomes
                    .keys()
                    .filter(|identifier| !self.outcomes.contains_key(*identifier)),
            )
            .chain(self.templates.keys())
            .chain(self.context_defaults.keys())
    }

    /// The cardinality and base type of a variable of `content`, the
    /// session's content, built-in ones included, or of an outcome a CAT
    /// engine has set that `content` does not declare: then those of its
    /// value, and single cardinality for NULL.
    #[must_use]
    pub fn variable_type(
        &self,
        content: &ItemContent,
        identifier: &Identifier,
    ) -> Option<(Cardinality, Option<BaseType>)> {
        if let Some(built_in) = BuiltIn::from_token(identifier.as_str()) {
            return Some((Cardinality::Single, Some(built_in.base_type())));
        }
        if *identifier == *QTI_CONTEXT {
            return Some((Cardinality::Record, None));
        }
        content
            .declared(identifier)
            .map(|declared| (declared.cardinality, declared.base_type))
            .or_else(|| {
                let value = self.engine_outcomes.get(identifier)?;
                let cardinality = value.cardinality().unwrap_or(Cardinality::Single);
                Some((cardinality, value.base_type()))
            })
    }

    /// The correct response of the response variable `identifier` of
    /// `content`: as template processing set it, or else as declared, or NULL.
    pub(crate) fn correct_response(
        &self,
        content: &ItemContent,
        identifier: &Identifier,
    ) -> VariableValue {
        if let Some(correct) = self.correct_responses.get(identifier) {
            return correct.clone();
        }
        content
            .response_declaration(identifier)
            .and_then(|declaration| {
                let correct = declaration.correct_response.as_ref()?;
                Some(VariableValue::from_declared(
                    declaration.cardinality,
                    &correct.values,
                ))
            })
            .unwrap_or(VariableValue::Null)
    }

    /// The default value of the variable `identifier` of `content`, the
    /// session's content: as template processing set it, or else as
    /// declared, or NULL.
    pub(crate) fn default_value(
        &self,
        content: &ItemContent,
        identifier: &Identifier,
    ) -> VariableValue {
        if let Some(default) = self.defaults.get(identifier) {
            return default.clone();
        }
        content.declared_default(identifier)
    }

    /// The value `completionStatus` starts an attempt with, unless the item
    /// is adaptive and has carried another to it (QTI 3.0.1 information
    /// model, section 2.2.2.3).
    pub(super) fn starting_status(&self) -> CompletionStatus {
        if self.num_attempts == 0 {
            CompletionStatus::NotAttempted
        } else {
            CompletionStatus::Unknown
        }
    }

    /// The values the outcomes of `content` start each response processing
    /// with: each default value, or else NULL, or 0 for a numeric outcome of
    /// single cardinality.
    pub(super) fn outcome_defaults(
        &self,
        content: &ItemContent,
    ) -> BTreeMap<Identifier, VariableValue> {
        content
            .item()
            .outcome_declarations
            .iter()
            .map(|declaration| {
                let identifier = &declaration.identifier;
                let initial = provatia_qti::initial_value(
                    declaration.cardinality,
                    declaration.base_type,
                    self.default_value(content, identifier),
                );
                (identifier.clone(), initial)
            })
            .collect()
    }

    /// Compiles the value of each template variable of `content` that holds
    /// the pattern of a `qti-pattern-match`. Their automata take at most the
    /// bytes an item's patterns may, which one run's work covers.
    pub(super) fn compile_patterns(&mut self, content: &ItemContent) {
        let work = Work::new();
        for identifier in content.pattern_variables() {
            self.compile_pattern(identifier, &work);
        }
    }

    /// Compiles the value of the template variable `identifier`, which
    /// holds the pattern of a `qti-pattern-match`, with the work left in
    /// `work`.
    pub(super) fn compile_pattern(&mut self, identifier: &Identifier, work: &Work) {
        let pattern = match self.templates.get(identifier) {
            Some(VariableValue::Single(Single::String(source))) => Pattern::of_value(source, work),
            _ => None,
        };
        match pattern {
            Some(pattern) => self.patterns.insert(identifier.clone(), pattern),
            None => self.patterns.remove(identifier),
        };
    }
}

/// The variables of `session`, a session of `content`, the random source
/// its expressions draw from, and the work left to the run of processing
/// that evaluates them.
pub(super) struct SessionVariables<'s> {
    pub(super) session: &'s ItemSession,
    pub(super) content: &'s ItemContent,
    pub(super) random: &'s Random,
    pub(super) work: &'s Work,
}

impl Variables for SessionVariables<'_> {
    fn value(&self, identifier: &Identifier) -> VariableValue {
        self.session
            .variable(identifier)
            .unwrap_or(VariableValue::Null)
    }

    fn correct(&self, identifier: &Identifier) -> VariableValue {
        self.session.correct_response(self.content, identifier)
    }

    fn default(&self, identifier: &Identifier) -> VariableValue {
        self.session.default_value(self.content, identifier)
    }

    fn random(&self) -> &Random {
        self.random
    }

    fn pattern(&self, identifier: &Identifier) -> Option<&Pattern> {
        self.session.patterns.get(identifier)
    }

    fn work(&self) -> &Work {
        self.work
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::AssessmentItem;

    use super::*;
    use crate::time::Timestamp;

    /// The content of an item whose template processing sets `MASK` to
    /// `mask`, and whose response processing sets `FOUND` to whether
    /// `RESPONSE` matches the pattern `MASK` holds.
    fn masked(mask: &str) -> ItemContent {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="FOUND" cardinality="single" base-type="boolean"/>
                 <qti-template-declaration identifier="MASK" cardinality="single" base-type="string"/>
                 <qti-template-processing>
                   <qti-set-template-value identifier="MASK"><qti-base-value base-type="string">{mask}</qti-base-value></qti-set-template-value>
                 </qti-template-processing>
                 <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="FOUND"><qti-pattern-match pattern="{{MASK}}"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        ItemContent::new(item).expect("the runtime runs the item")
    }

    #[test]
    fn each_variable_is_named_once_with_its_type() {
        let content = masked("A");
        let session = ItemSession::new(&content, 1);
        let named: Vec<_> = session
            .variable_identifiers()
            .map(|identifier| {
                let (cardinality, base_type) = session.variable_type(&content, identifier)?;
                Some((identifier.as_str(), cardinality, base_type))
            })
            .collect();
        let single =
            |identifier, base_type| Some((identifier, Cardinality::Single, Some(base_type)));
        assert_eq!(
            named,
            [
                single("numAttempts", BaseType::Integer),
                single("duration", BaseType::Duration),
                single("completionStatus", BaseType::Identifier),
                Some(("QTI_CONTEXT", Cardinality::Record, None)),
                single("RESPONSE", BaseType::String),
                single("FOUND", BaseType::Boolean),
                single("MASK", BaseType::String),
            ]
        );
    }

    /// `FOUND` once `response` is submitted to a session of `content`.
    fn found(content: &ItemContent, response: &str) -> Option<VariableValue> {
        let mut session = ItemSession::new(content, 1);
        let at = Timestamp::from_unix_milliseconds;
        session.begin(content, at(0)).expect("the attempt begins");
        let text = VariableValue::Single(Single::String(response.to_owned()));
        let responses = BTreeMap::from([(Identifier::from_static("RESPONSE"), text)]);
        session
            .respond(content, responses)
            .expect("the response is recorded");
        session
            .submit(content, at(2_000))
            .expect("the attempt ends");
        session.variable(&Identifier::from_static("FOUND"))
    }

    /// The test of interpretation INT-053 of the conformance suite.
    #[test]
    fn a_template_variable_holds_its_pattern_compiled_from_when_it_is_set() {
        let content = masked("[A-Z][a-z]+");
        let session = ItemSession::new(&content, 1);
        let mask = Identifier::from_static("MASK");
        let variables = SessionVariables {
            session: &session,
            content: &content,
            random: &Random::new(1),
            work: &Work::new(),
        };
        let compiled = variables.pattern(&mask).expect("MASK holds a pattern");
        assert_eq!(compiled.matches("Mars", variables.work), Some(true));
        let restored = ItemSession::restore(&content, &session.save()).expect("it restores");
        assert_eq!(restored.patterns.get(&mask), Some(compiled));

        let boolean = |value| Some(VariableValue::Single(Single::Boolean(value)));
        assert_eq!(found(&content, "Mars"), boolean(true));
        assert_eq!(found(&content, "mars"), boolean(false));
        assert_eq!(found(&masked("[a-"), "Mars"), Some(VariableValue::Null));
    }
}
