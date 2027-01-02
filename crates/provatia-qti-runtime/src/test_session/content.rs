//! The content a test session runs: a test this runtime runs, the section
//! documents its references include, and the items its references resolve
//! to, in the form the runtime runs them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, BaseType, ExternalScored, Identifier,
    ItemControl, NavigationMode, OutcomeDeclaration, SubmissionMode, TestFeedbackAccess, TestPart,
};
use thiserror::Error;

use super::ItemKey;
use super::plan::{self, Member, PartPlan};
use super::processing;
use super::scope::{self, TestScope};
use super::timing::Limits;
use super::walk::Walked;
use crate::expression::{Expression, Extent, Patterns, Tables};
use crate::image::ItemImages;
use crate::item_session::{ItemContent, ItemSession, QTI_CONTEXT};
use crate::processing::Rule;
use crate::random::Random;
use crate::unsupported::{ItemSupportError, TestSupportError};

/// A test this runtime runs, the section documents its section references
/// include, and the items its references resolve to, with what the runtime
/// found when the content was built: its test parts with the selection and
/// ordering rules of their sections, the rules of outcome processing, and
/// the place of each item reference in the test, so that restoring a
/// session with some of its items does not walk the whole test.
#[derive(Debug, Clone)]
pub struct TestContent {
    test: Arc<AssessmentTest>,
    /// The section document each section reference includes, by reference
    /// identifier.
    documents: Arc<BTreeMap<Identifier, AssessmentSection>>,
    /// The index of each of the test's outcome declarations, by identifier.
    outcomes: BTreeMap<Identifier, usize>,
    /// The identifier of the test part of the first item.
    first_test_part: Identifier,
    /// The rules of the test's outcome processing, in order.
    outcome_rules: Vec<Rule>,
    /// Whether outcome processing may wait for the end of the test part, as
    /// [`TestContent::outcomes_wait`] says.
    outcomes_wait: bool,
    /// The test parts, as their selection and ordering rules see them.
    parts: Vec<PartPlan>,
    /// Whether every session presents the items in document order: no
    /// section selects or shuffles its members.
    fixes_plan: bool,
    /// The item references inside a section that selects with replacement,
    /// whose instances a session numbers.
    numbered: BTreeSet<Identifier>,
    /// The pre-conditions of each test part, section, and item reference
    /// that declares any, by its identifier.
    pre_conditions: BTreeMap<Identifier, Vec<Expression>>,
    /// The branch rules of each test part, section, and item reference
    /// that declares any, by its identifier, each with its target.
    branch_rules: BTreeMap<Identifier, Vec<(BranchTarget, Expression)>>,
    /// The template defaults of each item reference that declares any, by
    /// its identifier: each template variable of its item with the
    /// expression that computes its default.
    template_defaults: BTreeMap<Identifier, Vec<(Identifier, Expression)>>,
    /// The CAT engine of each section that selects adaptively, the `href` of
    /// its `qti-adaptive-engine-ref`, by the section's identifier.
    adaptive: BTreeMap<Identifier, String>,
    /// The adaptive sections, each a member of a test part, in document
    /// order, each with the identifier of its test part.
    adaptive_sections: Vec<(Identifier, Identifier)>,
    test_time_limits: Option<Limits>,
    /// The time limits of each test part, section, and item reference that
    /// declares them, by its identifier.
    time_limits: BTreeMap<Identifier, Limits>,
    /// The place of each item reference, in document order, the references
    /// of a section document at the place of the section reference that
    /// includes it.
    places: Vec<Place>,
    /// The index in `places` of each item reference.
    positions: BTreeMap<Identifier, usize>,
    /// The identifier of each section, by its own and by that of the
    /// reference that includes its section document.
    sections: BTreeMap<Identifier, Identifier>,
    /// The title and visibility of each section, by its identifier.
    headings: BTreeMap<Identifier, Heading>,
    /// What stood in the place of each item reference whose item is another
    /// version, against which sessions were re-evaluated: the item the
    /// content was built with, then each version put in its place before.
    earlier: BTreeMap<Identifier, Vec<Arc<ItemContent>>>,
}

impl TestContent {
    /// The test with the section document each of its section references
    /// includes, by reference identifier, and the item each of its item
    /// references names, by reference identifier, those of the section
    /// documents included; a section document or an item no reference names
    /// is left out. The section of a section document stands in the place of
    /// the reference, whose identifier names it too.
    ///
    /// # Errors
    ///
    /// Returns the first section reference, in document order, that has no
    /// section document or whose section document includes itself, or the
    /// first item reference that has no item; what the test, one of its
    /// section documents, or one of its items uses that this runtime does not
    /// run; a template default that names no template variable of its item; or
    /// that the test presents no item.
    pub fn new(
        test: AssessmentTest,
        sections: &BTreeMap<Identifier, AssessmentSection>,
        items: BTreeMap<Identifier, AssessmentItem>,
    ) -> Result<Self, TestContentError> {
        let items = items
            .into_iter()
            .map(|(reference, item)| (reference, (item, ItemImages::new())))
            .collect();
        Self::with_images(test, sections, items)
    }

    /// [`TestContent::new`], each item given with the image files it
    /// names, as [`ItemContent::with_images`] takes them.
    ///
    /// # Errors
    ///
    /// Returns what [`TestContent::new`] returns.
    pub fn with_images(
        test: AssessmentTest,
        sections: &BTreeMap<Identifier, AssessmentSection>,
        items: BTreeMap<Identifier, (AssessmentItem, ItemImages)>,
    ) -> Result<Self, TestContentError> {
        let items = items
            .into_iter()
            .map(
                |(reference, (item, images))| match ItemContent::with_images(item, &images) {
                    Ok(item) => Ok((reference, Arc::new(item))),
                    Err(error) => Err(TestContentError::Unsupported(TestSupportError::Item {
                        reference,
                        error,
                    })),
                },
            )
            .collect::<Result<_, _>>()?;
        Self::with_items(test, sections, items)
    }

    /// [`TestContent::new`], each item given as its content, which tests
    /// that hold the same item version share.
    ///
    /// ```
    /// # use std::collections::BTreeMap;
    /// # use std::sync::Arc;
    /// # use provatia_qti::{AssessmentItem, AssessmentTest, Identifier};
    /// # use provatia_qti_runtime::{ItemContent, TestContent};
    /// # let item = AssessmentItem::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/red-planet-item.xml")))?;
    /// # let test = AssessmentTest::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored-planets-test.xml")))?;
    /// let item = Arc::new(ItemContent::new(item)?);
    /// let items = BTreeMap::from([
    ///     (Identifier::from_static("I1"), Arc::clone(&item)),
    ///     (Identifier::from_static("I2"), item),
    /// ]);
    /// let content = TestContent::with_items(test, &BTreeMap::new(), items)?;
    /// assert!(content.item(&Identifier::from_static("I2")).is_some());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns what [`TestContent::new`] returns, but for an item the
    /// runtime does not run.
    pub fn with_items(
        test: AssessmentTest,
        sections: &BTreeMap<Identifier, AssessmentSection>,
        items: BTreeMap<Identifier, Arc<ItemContent>>,
    ) -> Result<Self, TestContentError> {
        Self::of(Arc::new(test), Arc::new(sections.clone()), items)
    }

    /// The content of `test` with its section documents `documents` and its
    /// items `items`, each by the identifier of its references.
    fn of(
        test: Arc<AssessmentTest>,
        documents: Arc<BTreeMap<Identifier, AssessmentSection>>,
        items: BTreeMap<Identifier, Arc<ItemContent>>,
    ) -> Result<Self, TestContentError> {
        let patterns = Patterns::new();
        let (walked, parts) = Walked::of(&test, &documents, items)?;
        let Walked {
            places,
            sections: section_names,
            headings,
            numbered,
            fixes_plan,
            pre_conditions,
            branch_rules,
            template_defaults,
            time_limits,
            blocks_read_outcomes,
            adaptive,
            ..
        } = walked;
        let by_reference: BTreeMap<Identifier, &Place> = places
            .iter()
            .map(|place| (place.key.reference.clone(), place))
            .collect();
        let outcomes = outcome_indexes(&test);
        let scope = TestScope {
            test: &test,
            outcomes: &outcomes,
            places: Some(&by_reference),
            groups: None,
            tables: &Tables::default(),
        };
        let parts_named = test.test_parts.iter().map(|part| &part.identifier);
        let groups = section_names.keys().chain(parts_named).cloned().collect();
        let outcome_scope = TestScope {
            groups: Some(&groups),
            ..scope
        };
        let outcome_rules =
            processing::rules(&outcome_scope, &patterns).map_err(TestContentError::Unsupported)?;
        let read_by_rules = !pre_conditions.is_empty()
            || !branch_rules.is_empty()
            || !template_defaults.is_empty()
            || !adaptive.is_empty();
        let outcomes_wait = !read_by_rules
            && !blocks_read_outcomes
            && !read_during(&test)
            && !submitted_late(&test, &time_limits)
            && repeatable(&outcome_rules, &outcome_scope, plan::max_items(&parts));
        let mut compiled: BTreeMap<Identifier, Vec<Expression>> = BTreeMap::new();
        for (holder, condition) in &pre_conditions {
            let expression = Expression::of(condition, &scope, &patterns)
                .map_err(|failure| unsupported_expression(holder, failure))?;
            compiled.entry(holder.clone()).or_default().push(expression);
        }
        let rules = by_holder(
            branch_rules
                .iter()
                .map(|(holder, target, condition)| (holder, BranchTarget::of(target), condition)),
            &scope,
            &patterns,
        )?;
        let defaults = by_holder(
            template_defaults
                .iter()
                .map(|(reference, template, expression)| (reference, template.clone(), expression)),
            &scope,
            &patterns,
        )?;
        let first_test_part = places
            .first()
            .map(|first| first.test_part.clone())
            .ok_or(TestContentError::NoItems)?;
        let positions = places
            .iter()
            .enumerate()
            .map(|(position, place)| (place.key.reference.clone(), position))
            .collect();
        let test_time_limits = test.time_limits.as_ref().map(Limits::of);
        Ok(Self {
            test,
            documents,
            outcomes,
            first_test_part,
            outcome_rules,
            outcomes_wait,
            adaptive_sections: adaptive_sections(&parts),
            parts,
            fixes_plan,
            numbered,
            pre_conditions: compiled,
            branch_rules: rules,
            template_defaults: defaults,
            adaptive,
            test_time_limits,
            time_limits,
            places,
            positions,
            sections: section_names,
            headings,
            earlier: BTreeMap::new(),
        })
    }

    /// The content with `version`, another version of the item of the item
    /// reference `reference`, in its place, as for sessions re-evaluated
    /// against it ([`crate::TestSession::reevaluate`]): a session whose item
    /// was re-evaluated runs, and restores, only with content that carries
    /// the version, and one whose item was not only with content that does
    /// not. Of the instances of a reference in a section that selects with
    /// replacement, one re-evaluated decides for all.
    ///
    /// # Errors
    ///
    /// Returns that the test has no item reference `reference`, the first
    /// outcome variable of the item in its place, or template variable that
    /// the test gives a default, that `version` does not declare with the same
    /// cardinality and base type, or why the test does not run with `version`,
    /// as a rule of the test that reads what only the item in its place
    /// declares. An outcome that holds an identifier, as the one that shows a
    /// feedback does, may be gone with what it showed.
    pub fn with_item_version(
        &self,
        reference: &Identifier,
        version: impl Into<Arc<ItemContent>>,
    ) -> Result<Self, ItemVersionError> {
        let version = version.into();
        let mut items: BTreeMap<Identifier, Arc<ItemContent>> = self
            .places
            .iter()
            .map(|place| (place.key.reference.clone(), Arc::clone(&place.item)))
            .collect();
        let before = items
            .insert(reference.clone(), Arc::clone(&version))
            .ok_or_else(|| ItemVersionError::UnknownReference(reference.clone()))?;
        let is_retyped = |variable: &&Identifier| {
            let declared = |item: &ItemContent| {
                item.declared(variable)
                    .map(|declared| (declared.kind, declared.cardinality, declared.base_type))
            };
            declared(&before) != declared(&version)
        };
        let outcomes = before.item().outcome_declarations.iter();
        let mut outcomes = outcomes
            .filter(|outcome| {
                outcome.base_type != Some(BaseType::Identifier)
                    || version.declared(&outcome.identifier).is_some()
            })
            .map(|declaration| &declaration.identifier);
        if let Some(outcome) = outcomes.find(is_retyped) {
            return Err(ItemVersionError::Outcome {
                reference: reference.clone(),
                outcome: outcome.clone(),
            });
        }
        let defaults = self.template_defaults(reference).iter();
        if let Some(template) = defaults.map(|(template, _)| template).find(is_retyped) {
            return Err(ItemVersionError::TemplateDefault {
                reference: reference.clone(),
                template: template.clone(),
            });
        }
        let test = (Arc::clone(&self.test), Arc::clone(&self.documents));
        let mut content = Self::of(test.0, test.1, items)?;
        content.earlier.clone_from(&self.earlier);
        let earlier = content.earlier.entry(reference.clone());
        earlier.or_default().push(before);
        Ok(content)
    }

    /// The test whose item references the content resolves.
    #[must_use]
    pub fn test(&self) -> &AssessmentTest {
        &self.test
    }

    /// The declaration of the test's outcome variable `identifier`.
    pub(crate) fn outcome_declaration(
        &self,
        identifier: &Identifier,
    ) -> Option<&OutcomeDeclaration> {
        let index = *self.outcomes.get(identifier)?;
        self.test.outcome_declarations.get(index)
    }

    /// The content of the item a reference names, or `None` for a
    /// reference the test does not have.
    #[must_use]
    pub fn item(&self, reference: &Identifier) -> Option<&ItemContent> {
        self.place(reference).map(|(_, place)| &*place.item)
    }

    /// [`TestContent::item`], as another content can share it.
    #[must_use]
    pub fn shared_item(&self, reference: &Identifier) -> Option<&Arc<ItemContent>> {
        self.place(reference).map(|(_, place)| &place.item)
    }

    /// The content of the item a reference names as the content was built,
    /// which candidates were shown, whatever version
    /// [`TestContent::with_item_version`] put in its place; `None` for a
    /// reference the test does not have.
    #[must_use]
    pub fn delivered_item(&self, reference: &Identifier) -> Option<&ItemContent> {
        let earlier = self.earlier.get(reference);
        match earlier.and_then(|earlier| earlier.first()) {
            Some(delivered) => Some(delivered),
            None => self.item(reference),
        }
    }

    /// The item of the item reference `reference` that `session` is a session
    /// of: the one in its place or, for an instance not yet re-evaluated
    /// against that version, one that stood there before.
    pub(crate) fn item_of(
        &self,
        reference: &Identifier,
        session: &ItemSession,
    ) -> Option<&ItemContent> {
        let earlier = self.earlier.get(reference).into_iter().flatten();
        self.item(reference)
            .into_iter()
            .chain(earlier.rev().map(|item| &**item))
            .find(|item| session.require_content(item).is_ok())
    }

    /// The position of an item reference in document order, counted from 0,
    /// which is its position in a session where no section selects or
    /// shuffles its members.
    #[must_use]
    pub fn position(&self, reference: &Identifier) -> Option<usize> {
        self.positions.get(reference).copied()
    }

    /// Whether the test is `unit`, or holds a test part, a section, a
    /// section reference, or an item reference of that identifier, those
    /// of its section documents included: a unit a time limit, or time
    /// added to it, may name.
    #[must_use]
    pub fn holds_unit(&self, unit: &Identifier) -> bool {
        self.test.identifier == *unit || self.unit(unit).is_some()
    }

    /// The identifier of the section `name` names: its own, where `name` is
    /// that of the reference that includes its section document.
    pub(crate) fn section(&self, name: &Identifier) -> Option<&Identifier> {
        self.sections.get(name)
    }

    /// The identifier of the test part or section `name` names.
    pub(crate) fn group(&self, name: &Identifier) -> Option<&Identifier> {
        self.section(name)
            .or_else(|| Some(&self.test_part(name)?.identifier))
    }

    /// The identifier of the test part, section, or item reference `name`
    /// names.
    pub(crate) fn unit(&self, name: &Identifier) -> Option<&Identifier> {
        self.group(name)
            .or_else(|| Some(&self.place(name)?.1.key.reference))
    }

    /// The identifier of the test part of the first item.
    pub(crate) fn first_test_part(&self) -> &Identifier {
        &self.first_test_part
    }

    /// The pre-conditions of the test part, section, or item reference
    /// `holder`, in document order.
    pub(crate) fn pre_conditions(&self, holder: &Identifier) -> &[Expression] {
        self.pre_conditions.get(holder).map_or(&[], Vec::as_slice)
    }

    /// The branch rules of the test part, section, or item reference
    /// `holder`, in document order, each with its target.
    pub(crate) fn branch_rules(&self, holder: &Identifier) -> &[(BranchTarget, Expression)] {
        self.branch_rules.get(holder).map_or(&[], Vec::as_slice)
    }

    /// Whether any test part, section, or item reference declares a
    /// pre-condition or a branch rule.
    pub(crate) fn has_conditions(&self) -> bool {
        !self.pre_conditions.is_empty() || !self.branch_rules.is_empty()
    }

    /// The template defaults of the item reference `reference`, in document
    /// order, each with the template variable it gives the default of.
    pub(crate) fn template_defaults(&self, reference: &Identifier) -> &[(Identifier, Expression)] {
        self.template_defaults
            .get(reference)
            .map_or(&[], Vec::as_slice)
    }

    /// Whether any item reference declares a template default.
    pub(crate) fn has_template_defaults(&self) -> bool {
        !self.template_defaults.is_empty()
    }

    /// Whether outcome processing after a submission may wait until the test
    /// part ends, so that a session restored with only some of its items
    /// takes the submission and the outcomes of the ended test stay the
    /// same. It may where nothing reads the outcomes before: no test
    /// feedback with access `during`, rubric block that prints one or holds
    /// feedback that one shows, pre-condition, branch rule, template default,
    /// adaptive section, or time limit that allows late submission.
    /// And each run must depend on the item sessions alone, as it does
    /// unless a rule draws a random number, or may take more than the work
    /// of one run, which leaves the outcomes of the run before
    /// (interpretation INT-054).
    #[must_use]
    pub fn outcomes_wait(&self) -> bool {
        self.outcomes_wait
    }

    /// Whether the test has an adaptive section, whose items a CAT engine
    /// selects.
    ///
    /// ```
    /// # let (content, start, section, q1, q2) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/adaptive_planets.rs"));
    /// assert!(content.has_adaptive_sections());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn has_adaptive_sections(&self) -> bool {
        !self.adaptive_sections.is_empty()
    }

    /// The adaptive sections, each a member of a test part, in document
    /// order, each with the identifier of its test part.
    pub(crate) fn adaptive_sections(&self) -> &[(Identifier, Identifier)] {
        &self.adaptive_sections
    }

    /// Whether the section `section` selects adaptively.
    pub(crate) fn is_adaptive(&self, section: &Identifier) -> bool {
        self.adaptive.contains_key(section)
    }

    /// The CAT engine of the adaptive section `section`.
    pub(crate) fn engine(&self, section: &Identifier) -> Option<&str> {
        self.adaptive.get(section).map(String::as_str)
    }

    /// Whether a CAT engine may set the test's variable `identifier`: an
    /// outcome declared `externalMachine`, or a name that the rules of the
    /// test give no variable (CAT 1.0 implementation guide, section 4.3.2).
    pub(crate) fn set_by_engines(&self, identifier: &Identifier) -> bool {
        match self.outcome_declaration(identifier) {
            Some(declaration) => {
                declaration.external_scored == Some(ExternalScored::ExternalMachine)
            }
            None => {
                self.test.context_declaration(identifier).is_none()
                    && *identifier != *QTI_CONTEXT
                    && !scope::names_a_unit(self, identifier)
            }
        }
    }

    /// Whether `place` is that of an item reference of an adaptive section.
    pub(crate) fn in_adaptive(&self, place: &Place) -> bool {
        place
            .sections
            .iter()
            .any(|section| self.is_adaptive(section))
    }

    pub(crate) fn test_time_limits(&self) -> Option<Limits> {
        self.test_time_limits
    }

    /// The time limits of the test part, section, or item reference
    /// `holder`.
    pub(crate) fn time_limits(&self, holder: &Identifier) -> Option<Limits> {
        self.time_limits.get(holder).copied()
    }

    pub(crate) fn has_test_part(&self, identifier: &Identifier) -> bool {
        self.test_part(identifier).is_some()
    }

    /// Whether the test part `test_part` is navigated in linear mode.
    pub(crate) fn linear(&self, test_part: &Identifier) -> bool {
        self.test_part(test_part)
            .is_some_and(|part| part.navigation_mode == NavigationMode::Linear)
    }

    /// Whether the test part `test_part` submits its items together, when
    /// it ends.
    pub(crate) fn simultaneous(&self, test_part: &Identifier) -> bool {
        self.test_part(test_part)
            .is_some_and(|part| part.submission_mode == SubmissionMode::Simultaneous)
    }

    /// The index of the test part `test_part` among the test's parts, in
    /// document order.
    pub(crate) fn part_index(&self, test_part: &Identifier) -> Option<usize> {
        self.test
            .test_parts
            .iter()
            .position(|part| part.identifier == *test_part)
    }

    fn test_part(&self, test_part: &Identifier) -> Option<&TestPart> {
        self.test
            .test_parts
            .iter()
            .find(|part| part.identifier == *test_part)
    }

    /// The items of a session, in the order presented, as the selection and
    /// ordering rules of the test's sections decide with draws from
    /// `random`.
    pub(crate) fn assemble(&self, random: &Random) -> plan::Assembled {
        plan::assemble(
            &self.parts,
            |reference| self.numbered.contains(reference),
            random,
        )
    }

    /// Whether every session presents the items in document order, so that
    /// the content gives the item at each position of a session.
    pub(crate) fn fixes_plan(&self) -> bool {
        self.fixes_plan
    }

    /// Whether the item of the item reference `reference` is another version
    /// of the one the content was built with.
    pub(crate) fn carries_version(&self, reference: &Identifier) -> bool {
        self.earlier.contains_key(reference)
    }

    /// The item references the content carries another version of.
    pub(crate) fn versioned(&self) -> impl Iterator<Item = &Identifier> {
        self.earlier.keys()
    }

    /// Whether a session numbers the instances of the item reference
    /// `reference`, as it does inside a section that selects with
    /// replacement.
    pub(crate) fn numbered(&self, reference: &Identifier) -> bool {
        self.numbered.contains(reference)
    }

    /// The rules of the test's outcome processing, in order.
    pub(crate) fn outcome_rules(&self) -> &[Rule] {
        &self.outcome_rules
    }

    /// The places of the test's item references, in document order.
    pub(crate) fn places(&self) -> &[Place] {
        &self.places
    }

    /// The position in document order and the place of an item reference.
    pub(crate) fn place(&self, reference: &Identifier) -> Option<(usize, &Place)> {
        let position = self.position(reference)?;
        Some((position, self.places.get(position)?))
    }

    /// The title and visibility of the section `identifier`.
    pub(crate) fn heading(&self, identifier: &Identifier) -> Option<&Heading> {
        self.headings.get(identifier)
    }
}

/// Why this runtime builds no content of a test: a section document or an
/// item is missing, the runtime does not run the test, or the test presents
/// no item (`specs/qti/test-processing` "Test that presents no item").
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TestContentError {
    /// No section document is given for this section reference, the first
    /// in document order that has none.
    #[error("no section document is given for the section reference {0}")]
    MissingSection(Identifier),
    /// The section document given for this section reference includes itself,
    /// directly or through other section documents.
    #[error("the section document of the section reference {0} includes itself")]
    NestedInItself(Identifier),
    /// No item is given for this item reference, the first in document
    /// order that has none.
    #[error("no item is given for the item reference {0}")]
    MissingItem(Identifier),
    /// The test, one of its section documents, or one of its items uses
    /// what this runtime does not run.
    #[error("the test is not run by this runtime")]
    Unsupported(#[source] TestSupportError),
    /// The test presents no item: its sections hold no item reference.
    #[error("the test presents no item")]
    NoItems,
    /// A template default of an item reference names a variable its item
    /// does not declare as a template variable.
    #[error(
        "a template default of the item reference {reference} names {template}, which its item does not declare as a template variable"
    )]
    TemplateDefault {
        /// The identifier of the item reference.
        reference: Identifier,
        /// The variable the template default names.
        template: Identifier,
    },
}

/// Why content does not take another version of an item.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemVersionError {
    /// The test has no item reference of this identifier.
    #[error("the test has no item reference {0}")]
    UnknownReference(Identifier),
    /// The version declares this outcome variable otherwise than the item in
    /// its place, or not at all, so that a rule of the test that reads it, of
    /// this item alone or of several together, would lose its value.
    #[error(
        "the version declares the outcome variable {outcome} of the item reference {reference} otherwise than the item in its place, or not at all"
    )]
    Outcome {
        /// The identifier of the item reference.
        reference: Identifier,
        /// The outcome variable.
        outcome: Identifier,
    },
    /// The version declares this template variable, to which the test gives a
    /// default, otherwise than the item in its place, or not at all, so that
    /// the default would override nothing (interpretation INT-082).
    #[error(
        "the version declares the template variable {template}, to which the item reference {reference} gives a default, otherwise than the item in its place, or not at all"
    )]
    TemplateDefault {
        /// The identifier of the item reference.
        reference: Identifier,
        /// The template variable.
        template: Identifier,
    },
    /// The test does not run with the version.
    #[error("the test does not run with the version")]
    Test(#[from] TestContentError),
}

/// Where a branch rule jumps to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BranchTarget {
    /// `EXIT_SECTION`: past the section that holds what the rule belongs
    /// to.
    ExitSection,
    /// `EXIT_TESTPART`: out of the test part.
    ExitTestPart,
    /// `EXIT_TEST`: out of the test.
    ExitTest,
    /// The test part, section, or item reference of this identifier.
    To(Identifier),
}

impl BranchTarget {
    /// The target `target` names, one of the reserved targets or an
    /// identifier.
    pub(super) fn of(target: &Identifier) -> Self {
        match target.as_str() {
            "EXIT_SECTION" => BranchTarget::ExitSection,
            "EXIT_TESTPART" => BranchTarget::ExitTestPart,
            "EXIT_TEST" => BranchTarget::ExitTest,
            _ => BranchTarget::To(target.clone()),
        }
    }
}

/// Where an item reference sits in its test, and the content of its item.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// The key of the reference's item where the content fixes the plan:
    /// the reference, with no number.
    pub(crate) key: ItemKey,
    /// The identifier of the test part that holds the reference.
    pub(crate) test_part: Identifier,
    /// The sections that hold the reference, outermost first.
    pub(crate) sections: Vec<Identifier>,
    pub(crate) categories: Vec<Identifier>,
    /// The item session control in force for the reference's item.
    pub(crate) control: ItemControl,
    pub(crate) weights: BTreeMap<Identifier, f64>,
    /// The variable mappings of the reference: each outcome variable of its
    /// item by the name outcome processing knows it by.
    pub(crate) mappings: BTreeMap<Identifier, Identifier>,
    pub(crate) item: Arc<ItemContent>,
}

/// How a section is shown to the candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    /// The section's title.
    pub(crate) title: String,
    /// Whether the candidate sees the section as a section.
    pub(crate) visible: bool,
}

/// The adaptive sections of `parts`, in document order, each with the
/// identifier of its test part.
fn adaptive_sections(parts: &[PartPlan]) -> Vec<(Identifier, Identifier)> {
    parts
        .iter()
        .flat_map(|part| {
            part.members.iter().filter_map(|member| match member {
                Member::Section(plan::SectionMember {
                    adaptive: Some(section),
                    ..
                }) => Some((section.clone(), part.identifier.clone())),
                Member::Section(_) | Member::Item(_) => None,
            })
        })
        .collect()
}

/// The index of each of the outcome declarations of `test`, by identifier.
fn outcome_indexes(test: &AssessmentTest) -> BTreeMap<Identifier, usize> {
    test.outcome_declarations
        .iter()
        .enumerate()
        .map(|(index, declaration)| (declaration.identifier.clone(), index))
        .collect()
}

/// Whether `test` or a part of it declares test feedback with access
/// `during`, which its outcomes show after each outcome processing.
fn read_during(test: &AssessmentTest) -> bool {
    test.test_feedbacks
        .iter()
        .chain(test.test_parts.iter().flat_map(|part| &part.test_feedbacks))
        .any(|feedback| feedback.access == TestFeedbackAccess::During)
}

/// Whether a time limit of `test`, or one of `time_limits`, those of its
/// parts, sections, and item references, allows late submission, so that a
/// submission may end its unit.
fn submitted_late(test: &AssessmentTest, time_limits: &BTreeMap<Identifier, Limits>) -> bool {
    test.time_limits
        .as_ref()
        .map(Limits::of)
        .iter()
        .chain(time_limits.values())
        .any(|limits| limits.late_submission)
}

/// Whether `rules`, the outcome rules of a test whose variables `scope`
/// gives and that presents at most `items` items, give the same outcomes
/// however often they ran before: none draws from the random source, and
/// one run stays within its work.
fn repeatable(rules: &[Rule], scope: &TestScope<'_>, items: u64) -> bool {
    let bounded = |identifier: &Identifier| scope.bounded(identifier);
    Rule::extent(rules, &|expression| Extent::of(expression, items, &bounded))
        .is_some_and(Extent::fits)
}

/// The expressions `expressions` gives, each with the identifier of what
/// declares it and what it is attached to, built in `scope` with their
/// patterns compiled into `patterns`, in lists by that identifier, in the
/// order given.
fn by_holder<'e, T>(
    expressions: impl Iterator<Item = (&'e Identifier, T, &'e provatia_qti::expression::Expression)>,
    scope: &TestScope<'_>,
    patterns: &Patterns,
) -> Result<BTreeMap<Identifier, Vec<(T, Expression)>>, TestContentError> {
    let mut built: BTreeMap<Identifier, Vec<(T, Expression)>> = BTreeMap::new();
    for (holder, attached, expression) in expressions {
        let expression = Expression::of(expression, scope, patterns)
            .map_err(|failure| unsupported_expression(holder, failure))?;
        built
            .entry(holder.clone())
            .or_default()
            .push((attached, expression));
    }
    Ok(built)
}

/// The failure of content whose expression, of the test part, section, or
/// item reference `holder`, this runtime does not build, for `failure`.
fn unsupported_expression(holder: &Identifier, failure: ItemSupportError) -> TestContentError {
    TestContentError::Unsupported(TestSupportError::TestExpression {
        holder: holder.clone(),
        error: failure,
    })
}
