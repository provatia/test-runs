//! Item sessions: an item session's inputs and state, the content it runs,
//! and the interactions it validates responses against.

mod content;
mod error;
mod graphic;
mod inputs;
mod interaction;
mod labels;
mod lookup;
mod presentation;
mod processing;
mod reevaluation;
mod saving;
mod setup;
mod shuffle;
mod template;
mod variables;
mod visibility;

pub use content::{AnnulmentError, ItemContent};
pub use error::{BrokenConstraint, ItemInput, ItemInputError, RefusedResponse};
pub use graphic::image_files;
pub use interaction::{InvalidResponse, RECORDING_INTERACTION, Violation};
pub use presentation::Feedback;
pub use setup::{Context, ItemSetup};

pub(crate) use content::Declarations;
pub(crate) use lookup::LookupTable;
pub(crate) use presentation::Printer;
pub(crate) use saving::is_qti_context;
pub(crate) use variables::{BuiltIn, QTI_CONTEXT};
pub(crate) use visibility::{Visibility, rests_on};

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use interaction::Interaction;
use labels::LabelledChoice;
use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, ExternalScored, Identifier, Single, VariableValue, View,
    enumeration,
};
use variables::CompletionStatus;

use crate::expression::Pattern;
use crate::processing::{Rule, is_scored_by_engine};
use crate::random::Random;
use crate::time::Timestamp;

enumeration! {
    /// The state of an item session, whose token is its name in the QTI
    /// 3.0.1 information model, section 2.2.1.
    pub ItemState {
        /// The item will be delivered, and no attempt has begun.
        Initial = "initial",
        /// An attempt is in progress.
        Interacting = "interacting",
        /// An attempt is in progress, and the candidate session that ran it
        /// has ended; the responses are kept until it resumes.
        Suspended = "suspended",
        /// No more attempts are allowed; the responses are fixed.
        Closed = "closed",
    }
}

enumeration! {
    /// How the last attempt of an interacting or suspended session ended
    /// when a further attempt is allowed, which begins with the next input
    /// that interacts with the item; whose token is its name in the saved
    /// form.
    pub(crate) AttemptEnd {
        /// The attempt counts: `numAttempts` goes up when the next begins.
        Counted = "counted",
        /// The attempt ended through an end-attempt interaction declared
        /// with `count-attempt="false"`: the next begins with `numAttempts`
        /// as it is (interpretation INT-046).
        Uncounted = "uncounted",
    }
}

enumeration! {
    /// The processing of an item a run of which would have taken more work
    /// than one may, so that it stopped and set nothing (interpretation
    /// INT-054), whose token is its name in the saved form.
    pub StoppedProcessing {
        /// Template processing: the candidate is given the item with its
        /// template variables at their defaults.
        Template = "templateProcessing",
        /// Response processing: the outcomes are not what the responses
        /// give.
        Response = "responseProcessing",
    }
}

/// One session of one item: its state, variables, and presentation.
///
/// A session holds no reference to its item, so that it can be stored and
/// restored on its own: every input and query takes the [`ItemContent`] it
/// was created or restored with, and an input with the content of an item
/// of another identifier, or that declares other variables, is rejected
/// ([`ItemInputError::OtherContent`]). An input that starts or stops the
/// session's time takes the moment it happened at, so that the session reads
/// no clock.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSession {
    /// The identifier of the item of the content the session was created or
    /// restored with.
    item: Identifier,
    state: ItemState,
    responses: BTreeMap<Identifier, VariableValue>,
    /// The response variables that hold a value the candidate gave, which
    /// tells a default they chose from one left as it was.
    given: BTreeSet<Identifier>,
    /// The responses of the last submission while those given since are not
    /// submitted, in whose place the expressions of a test read them
    /// (interpretation INT-095).
    last_submission: BTreeMap<Identifier, VariableValue>,
    outcomes: BTreeMap<Identifier, VariableValue>,
    num_attempts: i64,
    completion_status: CompletionStatus,
    interacting_since: Option<Timestamp>,
    /// When the session last left the interacting state: its candidate
    /// session suspended, its attempt ended, or the session closed.
    stopped_interacting: Option<Timestamp>,
    duration: Duration,
    /// The part of `duration` since the last attempt ended, which its
    /// response processing did not read.
    since_attempt: Duration,
    /// The attempts that followed another, counted in `num_attempts` or not.
    further_attempts: u32,
    /// The order of the choices of each interaction that may shuffle them, as
    /// the version the session was created with was presented.
    choice_orders: BTreeMap<Identifier, Vec<Identifier>>,
    /// The outcomes scored externally whose value has been supplied.
    externally_scored: BTreeSet<Identifier>,
    /// The outcomes the CAT engine of the item's adaptive section has set,
    /// which stand in the place of the values of `outcomes`: those the item
    /// declares `externalMachine`, and those it does not declare.
    engine_outcomes: BTreeMap<Identifier, VariableValue>,
    /// The processing that stopped before its end, if any.
    stopped_processing: Option<StoppedProcessing>,
    /// Whether nobody knows the responses, as those stored could not be read.
    /// `responses` then holds none.
    responses_lost: bool,
    /// The template variables, as template processing left them.
    templates: BTreeMap<Identifier, VariableValue>,
    /// The correct responses template processing set, which replace those
    /// the response variables declare.
    correct_responses: BTreeMap<Identifier, VariableValue>,
    /// The default values the session was created with for template
    /// variables, and template processing set for response and outcome
    /// variables, which replace those they declare.
    defaults: BTreeMap<Identifier, VariableValue>,
    /// The state template processing left the random source in, from which
    /// response processing draws.
    random: u64,
    /// The built-in context variable `QTI_CONTEXT`: a record of the fields
    /// the caller supplied.
    qti_context: VariableValue,
    /// The values the caller supplied for context variables the item declares.
    contexts: BTreeMap<Identifier, VariableValue>,
    /// The defaults of the context variables that the item of the content the
    /// session runs with declares, for those `contexts` gives no value; not
    /// saved.
    context_defaults: BTreeMap<Identifier, VariableValue>,
    /// Whether an attempt ends only with responses that meet the
    /// constraints of their interactions.
    validate_responses: bool,
    /// The attempts allowed at an item that is not adaptive, 0 for no limit.
    max_attempts: u32,
    /// The comment the candidate last attached to the item, which no
    /// processing reads.
    comment: Option<String>,
    /// How the last attempt ended, while the session awaits a further one.
    ended_attempt: Option<AttemptEnd>,
    /// The seed the session was created with, from which re-evaluation
    /// runs the template processing of another version.
    seed: u64,
    /// The values the candidate received, by template or context variable,
    /// from the version delivered and from those the session was re-evaluated
    /// against before the one it runs with, the first where two differ;
    /// `None` until the session is re-evaluated.
    received: Option<BTreeMap<Identifier, VariableValue>>,
    /// The values of the template variables that hold the pattern of a
    /// `qti-pattern-match`, compiled when they are set, so that no
    /// evaluation compiles one; a variable whose value is no pattern the
    /// runtime compiles has none.
    patterns: BTreeMap<Identifier, Pattern>,
}

impl ItemSession {
    /// Creates a session of `content` in the initial state, its template
    /// processing run. Every random choice the item calls for, such as the
    /// order of shuffled choices and the values of template variables, is
    /// drawn now from `seed`. The session counts one attempt at an item
    /// that is not adaptive, and allows attempts at an adaptive item until
    /// response processing sets `completionStatus` to `completed`.
    #[must_use]
    pub fn new(content: &ItemContent, seed: u64) -> Self {
        Self::created(
            content,
            seed,
            &BTreeMap::new(),
            BTreeMap::new(),
            VariableValue::Null,
            BTreeMap::new(),
        )
    }

    /// Creates a session of `content` as [`ItemSession::new`] does, with what
    /// `setup` supplies: the seed, the context, and template defaults, such
    /// as those of the item's reference in a test (QTI 3.0.1 information
    /// model, section 3.3.1), which replace the declared defaults of those
    /// variables.
    ///
    /// # Errors
    ///
    /// Rejects a template default of a variable the item does not declare as
    /// a template variable, a context value of a variable it does not
    /// declare as a context variable, and a value that does not have its
    /// variable's declared cardinality and base type.
    pub fn with_setup(content: &ItemContent, setup: ItemSetup) -> Result<Self, ItemInputError> {
        let mut defaults = BTreeMap::new();
        for (identifier, value) in setup.template_defaults {
            let declaration = content
                .template_declaration(&identifier)
                .ok_or_else(|| ItemInputError::NotATemplate(identifier.clone()))?;
            let value = supplied(
                identifier.clone(),
                value,
                declaration.cardinality,
                declaration.base_type,
            )?;
            defaults.insert(identifier, value);
        }
        let qti_context = setup.context.qti_context();
        let mut contexts = BTreeMap::new();
        for (identifier, value) in setup.context.variables {
            let declaration = content
                .context_declaration(&identifier)
                .ok_or_else(|| ItemInputError::NotAContextVariable(identifier.clone()))?;
            let value = supplied(
                identifier.clone(),
                value,
                declaration.cardinality,
                declaration.base_type,
            )?;
            contexts.insert(identifier, value);
        }
        let mut session = Self::created(
            content,
            setup.seed,
            &BTreeMap::new(),
            defaults,
            qti_context,
            contexts,
        );
        session.validate_responses = setup.validate_responses;
        session.max_attempts = setup.max_attempts;
        Ok(session)
    }

    /// A session of `content` as an item of a test creates it, with `seed`;
    /// `template_defaults`, values by template variable that replace their
    /// declared defaults, which the caller has checked are values of
    /// template variables the item declares, with their cardinality and base
    /// type; the `validate_responses` and `max_attempts` of the item's
    /// session control, as [`ItemSetup`] gives them; and the context
    /// `qti_context` and `contexts`, the values supplied for context
    /// variables the item declares, give.
    pub(crate) fn in_test(
        content: &ItemContent,
        seed: u64,
        template_defaults: BTreeMap<Identifier, VariableValue>,
        validate_responses: bool,
        max_attempts: u32,
        qti_context: VariableValue,
        contexts: BTreeMap<Identifier, VariableValue>,
    ) -> Self {
        let mut session = Self::created(
            content,
            seed,
            &BTreeMap::new(),
            template_defaults,
            qti_context,
            contexts,
        );
        session.validate_responses = validate_responses;
        session.max_attempts = max_attempts;
        session
    }

    /// A session of `content` created with `seed`, `received`, the values
    /// that take the place of those template processing draws, as
    /// [`template::run`] says, `defaults`, values by template variable that
    /// replace their declared defaults, and the context `qti_context` and
    /// `contexts` give.
    fn created(
        content: &ItemContent,
        seed: u64,
        received: &BTreeMap<Identifier, VariableValue>,
        defaults: BTreeMap<Identifier, VariableValue>,
        qti_context: VariableValue,
        contexts: BTreeMap<Identifier, VariableValue>,
    ) -> Self {
        let item = content.item();
        let random = Random::new(seed);
        let mut session = Self {
            item: item.identifier.clone(),
            state: ItemState::Initial,
            responses: item
                .response_declarations
                .iter()
                .map(|declaration| (declaration.identifier.clone(), VariableValue::Null))
                .collect(),
            given: BTreeSet::new(),
            last_submission: BTreeMap::new(),
            outcomes: BTreeMap::new(),
            num_attempts: 0,
            completion_status: CompletionStatus::NotAttempted,
            interacting_since: None,
            stopped_interacting: None,
            duration: Duration::ZERO,
            since_attempt: Duration::ZERO,
            further_attempts: 0,
            choice_orders: shuffle::orders(content.shufflables(), &random),
            externally_scored: BTreeSet::new(),
            engine_outcomes: BTreeMap::new(),
            stopped_processing: None,
            responses_lost: false,
            templates: BTreeMap::new(),
            correct_responses: BTreeMap::new(),
            defaults,
            random: random.state(),
            qti_context,
            contexts,
            context_defaults: content.context_defaults(),
            validate_responses: false,
            max_attempts: 1,
            comment: None,
            ended_attempt: None,
            seed,
            received: None,
            patterns: BTreeMap::new(),
        };
        session.templates = content
            .template_identifiers()
            .map(|identifier| {
                (
                    identifier.clone(),
                    session.default_value(content, identifier),
                )
            })
            .collect();
        session.compile_patterns(content);
        template::run(content, &mut session, received);
        session.outcomes = session.outcome_defaults(content);
        session
    }

    /// The session's state, which decides the inputs it accepts.
    #[must_use]
    pub fn state(&self) -> ItemState {
        self.state
    }

    /// The built-in variable `numAttempts`: the attempts begun.
    #[must_use]
    pub fn num_attempts(&self) -> i64 {
        self.num_attempts
    }

    /// How many more submissions of the item count, 0 once the session is
    /// closed. `None` where nothing limits them: at an adaptive item, whose
    /// response processing ends it, and where the session allows any number of
    /// attempts.
    #[must_use]
    pub fn submissions_left(&self, content: &ItemContent) -> Option<u32> {
        if content.item().is_adaptive() || self.max_attempts == 0 {
            return None;
        }
        if self.state == ItemState::Closed {
            return Some(0);
        }
        let under_way = self.num_attempts > 0 && self.ended_attempt != Some(AttemptEnd::Counted);
        let submitted = self.num_attempts - i64::from(under_way);
        Some(
            self.max_attempts
                .saturating_sub(u32::try_from(submitted).unwrap_or(u32::MAX)),
        )
    }

    /// Whether the candidate is at an item whose responses are not
    /// submitted: at an attempt that has not ended, or after one that did
    /// not count (interpretation INT-028).
    #[must_use]
    pub fn awaits_submission(&self) -> bool {
        self.state == ItemState::Interacting && self.ended_attempt != Some(AttemptEnd::Counted)
    }

    /// The built-in variable `duration`: the time spent interacting with
    /// the item, up to the last time the session stopped interacting, the
    /// intervals in which it was suspended left out.
    #[must_use]
    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// When the session last left the interacting state, or `None` before
    /// it has.
    pub(crate) fn stopped_interacting(&self) -> Option<Timestamp> {
        self.stopped_interacting
    }

    /// Sets what [`ItemSession::stopped_interacting`] gives.
    pub(crate) fn set_stopped_interacting(&mut self, at: Option<Timestamp>) {
        self.stopped_interacting = at;
    }

    /// The time the open attempt began interacting, or `None` while no
    /// attempt is interacting.
    pub(crate) fn interacting_since(&self) -> Option<Timestamp> {
        self.interacting_since
    }

    /// The duration by `at`: that of the candidate sessions ended, and the
    /// time since the one interacting began.
    pub(crate) fn elapsed(&self, at: Timestamp) -> Duration {
        self.interacting_since.map_or(self.duration, |since| {
            self.duration.saturating_add(at.since(since))
        })
    }

    /// The response variables of the session in the solution state, by
    /// identifier: the correct response of each, as template processing set it
    /// or `content` declares it, or NULL where it has none (QTI 3.0.1
    /// information model, section 2.2.1). A session that is not closed has no
    /// solution state.
    #[must_use]
    pub fn solution(&self, content: &ItemContent) -> Option<BTreeMap<Identifier, VariableValue>> {
        (self.state == ItemState::Closed).then(|| {
            content
                .item()
                .response_declarations
                .iter()
                .map(|declaration| {
                    let identifier = &declaration.identifier;
                    (
                        identifier.clone(),
                        self.correct_response(content, identifier),
                    )
                })
                .collect()
        })
    }

    /// Each outcome of the session that awaits an external score, with who
    /// scores it: once the session is closed, each outcome `content`
    /// declares `external-scored` and to which neither an external scorer nor
    /// a CAT engine has given a score. Response processing does not set such
    /// an outcome: until then it keeps the value it started with, or the one
    /// that an engine reported and that is no score of it (interpretation
    /// INT-155).
    #[must_use]
    pub fn awaiting_external_scores<'c>(
        &self,
        content: &'c ItemContent,
    ) -> Vec<(&'c Identifier, ExternalScored)> {
        if self.state != ItemState::Closed {
            return Vec::new();
        }
        self.unscored(content).collect()
    }

    /// Each outcome that `content` declares `external-scored` and to which
    /// neither an external scorer nor a CAT engine has given a score, with who
    /// scores it.
    fn unscored<'c>(
        &self,
        content: &'c ItemContent,
    ) -> impl Iterator<Item = (&'c Identifier, ExternalScored)> {
        content
            .item()
            .outcome_declarations
            .iter()
            .filter(|declaration| {
                !self.externally_scored.contains(&declaration.identifier)
                    && !is_scored_by_engine(declaration, &self.engine_outcomes)
            })
            .filter_map(|declaration| Some((&declaration.identifier, declaration.external_scored?)))
    }

    /// The outcomes of the session whose value rests on a score that nobody
    /// has given, once an attempt has been processed, whether or not the item
    /// allows a further one: each that is scored externally, and each that a
    /// rule of the item sets from one, or sets only where one lets it, unless
    /// the item is adaptive, whose rules do not run again with the score
    /// (interpretation INT-044). Where the item's processing stopped, every
    /// outcome that is not scored externally awaits a run that ends. None of
    /// an item never attempted does.
    #[must_use]
    pub fn unsettled_outcomes<'c>(&self, content: &'c ItemContent) -> BTreeSet<&'c Identifier> {
        let mut unsettled = BTreeSet::new();
        if self.num_attempts == 0 {
            return unsettled;
        }
        if self.state == ItemState::Closed
            || self.ended_attempt.is_some()
            || self.further_attempts > 0
        {
            unsettled.extend(self.unscored(content).map(|(outcome, _)| outcome));
        }
        if self.stopped_processing().is_some() {
            let processed = content.item().outcome_declarations.iter();
            let processed = processed.filter(|outcome| outcome.external_scored.is_none());
            unsettled.extend(processed.map(|outcome| &outcome.identifier));
        } else if !unsettled.is_empty() && !content.item().is_adaptive() {
            Rule::follow(content.rules(), &mut unsettled, false);
        }
        unsettled
    }

    /// The processing of the item that stopped before its end, so that the
    /// outcomes are no score of the responses: template processing, or the
    /// response processing of the last submission, or of any submission of an
    /// adaptive item, whose outcomes build on each. `None` when every run
    /// they rest on ended.
    #[must_use]
    pub fn stopped_processing(&self) -> Option<StoppedProcessing> {
        self.stopped_processing
    }

    /// Whether nobody knows the responses, since those stored could not be
    /// read ([`TestSession::restore_ended`](crate::TestSession::restore_ended)):
    /// the session holds none, which says nothing of the candidate, and takes
    /// no version of the item but an annulled one.
    #[must_use]
    pub fn responses_lost(&self) -> bool {
        self.responses_lost
    }

    /// Whether the responses are lost and nothing has scored the item without
    /// them, as its annulment does, or a person whose mark is all it counts.
    /// Only its annulment does so for an item that takes a response and
    /// declares no external score: where its own rules score none, the test's
    /// may.
    pub(crate) fn lacks_responses(&self, content: &ItemContent) -> bool {
        let item = content.item();
        let mut outcomes = item.outcome_declarations.iter();
        let awaits_annulment = !content.is_annulled()
            && !item.response_declarations.is_empty()
            && outcomes.all(|outcome| outcome.external_scored.is_none());
        self.responses_lost && (self.stopped_processing.is_some() || awaits_annulment)
    }

    /// Whether what an expression of a test reads of `variable` rests on a
    /// score that nobody has given, as [`ItemSession::unsettled_outcomes`]
    /// says, or is a response that is lost, or a built-in variable, which was
    /// lost with it, or, where the item is `in_adaptive`, a section whose CAT
    /// engine may have set it, a variable that nothing declares.
    pub(crate) fn is_unsettled(
        &self,
        content: &ItemContent,
        in_adaptive: bool,
        variable: &Identifier,
    ) -> bool {
        let is_lost = || {
            self.responses.contains_key(variable)
                || BuiltIn::from_token(variable.as_str()).is_some()
                || in_adaptive && self.variable_type(content, variable).is_none()
        };
        self.lacks_responses(content) && is_lost()
            || self.unsettled_outcomes(content).contains(variable)
    }

    /// The presented order of the choices of each interaction that may
    /// shuffle them, the associate, choice, gap match, inline choice, match,
    /// and order interactions, by the response variable it is bound to; for
    /// a match interaction, its first set's choices and then its second's.
    pub fn choice_orders(&self) -> impl Iterator<Item = (&Identifier, &[Identifier])> {
        self.choice_orders
            .iter()
            .map(|(response, order)| (response, order.as_slice()))
    }

    /// The labels of the choices the candidate chose, in the order the
    /// session presents its choices, where the only interaction of
    /// `presented`, the version of the item the candidate was given, is a
    /// choice interaction of the class `qti-labels-decimal`,
    /// `qti-labels-lower-alpha`, or `qti-labels-upper-alpha`: each the
    /// numeral of its place among the choices the session's variables show,
    /// without the suffix the vocabulary adds; `None` for any other item.
    #[must_use]
    pub fn chosen_labels(&self, presented: &ItemContent) -> Option<Vec<String>> {
        let labelled = presented.labelled_choice()?;
        self.labels(presented, labelled, self.responses.get(&labelled.response))
    }

    /// The labels of the choices of the correct response to `content`, the
    /// session's content, as [`ItemSession::chosen_labels`] gives those chosen
    /// of `presented`, which is another version once the session was
    /// re-evaluated; `None` also for an item without a correct response, and
    /// before the session is closed.
    #[must_use]
    pub fn correct_labels(
        &self,
        content: &ItemContent,
        presented: &ItemContent,
    ) -> Option<Vec<String>> {
        let labelled = presented.labelled_choice()?;
        let correct = self.solution(content)?.remove(&labelled.response)?;
        (!correct.is_null())
            .then(|| self.labels(presented, labelled, Some(&correct)))
            .flatten()
    }

    /// The labels of the choices `value` holds, of the choice interaction
    /// `labelled` of `presented`, in the order the session presents them.
    fn labels(
        &self,
        presented: &ItemContent,
        labelled: &LabelledChoice,
        value: Option<&VariableValue>,
    ) -> Option<Vec<String>> {
        let order = self.choice_orders.get(&labelled.response)?;
        let hidden = self.hidden(presented);
        let hidden = hidden.choices.get(&labelled.response);
        let held: BTreeSet<&Identifier> = value
            .into_iter()
            .flat_map(VariableValue::singles)
            .filter_map(|single| match single {
                Single::Identifier(choice) => Some(choice),
                _ => None,
            })
            .collect();
        Some(
            order
                .iter()
                .filter(|choice| hidden.is_none_or(|hidden| !hidden.contains(*choice)))
                .enumerate()
                .filter(|(_, choice)| held.contains(choice))
                .map(|(place, _)| labelled.label(place))
                .collect(),
        )
    }

    /// The item as it is presented in this session, with or without
    /// `feedback`: the `candidate` view of the item of `content`, the
    /// session's content, computed when the content was built, with the
    /// choices of each interaction in the session's order; without the
    /// template blocks, template inlines, choices, and feedback the
    /// session's variables hide; with each printed variable replaced by the
    /// text of its value, and each template variable declared with
    /// `math-variable` or `param-variable` substituted into the MathML
    /// identifiers and object parameters that name it; and, once response
    /// processing has run, with the modal feedback the outcome values make
    /// visible. Each feedback block and inline feedback shown stays where
    /// the item places it.
    #[must_use]
    pub fn presented(&self, content: &ItemContent, feedback: Feedback) -> AssessmentItem {
        presentation::present(self, content, feedback)
    }

    /// The item as a role other than the candidate's reads it of the
    /// session, in `view`: with the choices, the template content, and the
    /// values that [`ItemSession::presented`] shows the candidate, and with
    /// what [`AssessmentItem::view`] holds for the role beside: its rubric
    /// blocks, the declarations, the processing, and all feedback.
    #[must_use]
    pub fn presented_to(&self, content: &ItemContent, view: View) -> AssessmentItem {
        presentation::present_to(self, content, view)
    }

    /// The comment the candidate last attached to the item, which no
    /// processing reads.
    #[must_use]
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Whether the session was re-evaluated against another version of its
    /// item.
    pub(crate) fn reevaluated(&self) -> bool {
        self.received.is_some()
    }

    /// Whether the candidate has given a response: a response variable holds
    /// a value other than NULL that does not match its default (QTI 3.0.1
    /// information model, section 7.19.6), a container in any order. The
    /// `false` an attempt's end gives the variable of an end attempt
    /// interaction the candidate did not choose is no response, nor is the
    /// `true` of one that does not count the attempt (interpretation
    /// INT-083).
    #[must_use]
    pub fn responded(&self, content: &ItemContent) -> bool {
        self.responds(content, &self.responses)
    }

    /// Whether `responses`, given in this session, hold a response, as
    /// [`ItemSession::responded`] says.
    pub(crate) fn responds(
        &self,
        content: &ItemContent,
        responses: &BTreeMap<Identifier, VariableValue>,
    ) -> bool {
        held(content, responses).any(|(identifier, value)| {
            content.ends_attempt(identifier)
                || value.matches(&self.default_value(content, identifier)) != Some(true)
        })
    }

    /// Whether the candidate has given an answer that the session still
    /// holds: a response that [`ItemSession::responded`] counts, or the
    /// default of a response variable that the candidate chose, but for the
    /// count of plays of a media interaction and the choice of an end-attempt
    /// interaction in an item that holds an interaction of another kind
    /// (interpretation INT-100).
    #[must_use]
    pub fn answered(&self, content: &ItemContent) -> bool {
        held(content, &self.responses)
            .filter(|(identifier, _)| !content.stands_beside_a_question(identifier))
            .any(|(identifier, value)| {
                self.given.contains(identifier)
                    || content.ends_attempt(identifier)
                    || value.matches(&self.default_value(content, identifier)) != Some(true)
            })
    }

    /// How many of the questions `content`, the session's content, stands for
    /// are answered (interpretation INT-124): none until the candidate has
    /// answered the item, and then as many as the values its interactions
    /// hold, the plays of media interactions left out, and no more than it
    /// stands for.
    #[must_use]
    pub fn questions_answered(&self, content: &ItemContent) -> usize {
        if !self.answered(content) {
            return 0;
        }
        let mut values = 0;
        if let Some(body) = &content.item().item_body {
            body.visit(|part| {
                let response = part.response_asked_for();
                values += match response.and_then(|response| self.responses.get(response)) {
                    // The fields say one string typed.
                    Some(VariableValue::Record(_)) => 1,
                    Some(value) => value.singles().count(),
                    None => 0,
                };
            });
        }
        values.min(content.item().questions())
    }
}

/// Those of `responses`, given to `content`, that hold a value other than
/// NULL, but for that of an end attempt interaction that the candidate did
/// not choose, or that ended an attempt which does not count.
fn held<'r>(
    content: &'r ItemContent,
    responses: &'r BTreeMap<Identifier, VariableValue>,
) -> impl Iterator<Item = (&'r Identifier, &'r VariableValue)> {
    responses.iter().filter(
        |(identifier, value)| match content.interaction(identifier) {
            Some(Interaction::EndAttempt(end)) => {
                end.counts() && **value == VariableValue::Single(Single::Boolean(true))
            }
            _ => !value.is_null(),
        },
    )
}

/// `value`, normalized, a value supplied for the variable `identifier`
/// declared with `cardinality` and `base_type`, or the rejection of a value
/// of another cardinality or base type.
fn supplied(
    identifier: Identifier,
    value: VariableValue,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
) -> Result<VariableValue, ItemInputError> {
    let value = value.normalized();
    if value.fits(cardinality, base_type) {
        Ok(value)
    } else {
        Err(ItemInputError::WrongType {
            variable: identifier,
            cardinality,
            base_type,
        })
    }
}
