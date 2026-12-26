//! The content an item session runs: an item this runtime runs, in the form
//! it runs it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, ContextDeclaration, DefaultValue, ExternalScored,
    Identifier, OutcomeDeclaration, ResponseDeclaration, Single, TemplateDeclaration,
    VariableValue,
};
use thiserror::Error;

use provatia_qti::content::BodyPart;

use super::graphic;
use super::interaction::{self, Constraint, EndAttempt, Interaction};
use super::labels::LabelledChoice;
use super::processing;
use super::shuffle::{self, Shufflable};
use super::template;
use super::variables::{BuiltIn, QTI_CONTEXT};
use super::visibility;
use crate::expression::{ItemScope, Patterns, Tables};
use crate::image::ItemImages;
use crate::processing::Rule;
use crate::unsupported::ItemSupportError;

/// An item this runtime runs, with what the runtime found in it when the
/// content was built: its interactions, the rules of its template and
/// response processing, the interactions that may shuffle their choices,
/// and where each variable is declared, so that no input repeats the work.
#[derive(Debug, Clone)]
pub struct ItemContent {
    item: AssessmentItem,
    /// The item's `candidate` view with its feedback, which every
    /// presentation of it starts from.
    view: AssessmentItem,
    /// The item's interactions, by the response variable each is bound to.
    interactions: BTreeMap<Identifier, Interaction>,
    /// The constraints of the item's interactions on a valid response, by
    /// the response variable each is bound to.
    constraints: BTreeMap<Identifier, Vec<Constraint>>,
    /// The rules of its template processing, in order.
    template_rules: Vec<template::Rule>,
    /// The template variables that nothing but a draw sets.
    drawn: BTreeSet<Identifier>,
    /// The rules of its response processing, in order.
    rules: Vec<Rule>,
    /// The bytes that the automata of its patterns take at most.
    pattern_bytes: usize,
    /// The template variables that hold the pattern of a
    /// `qti-pattern-match`.
    pattern_variables: BTreeSet<Identifier>,
    /// Its interactions that may shuffle their choices, in document order.
    shufflables: Vec<Shufflable>,
    /// Whether its body holds a part that a variable shows or hides.
    varies: bool,
    /// The item's only interaction, where it is a choice interaction whose
    /// choices have labels.
    labelled_choice: Option<LabelledChoice>,
    /// The response of the item's choice interaction of one choice, where
    /// every other interaction is a media interaction.
    single_choice: Option<Identifier>,
    /// Each text interaction bound to a number that captures the string
    /// typed: the variable it is bound to, and the one capturing the string.
    typed_strings: Vec<(Identifier, Identifier)>,
    declarations: Declarations,
    annulled: Option<Annulled>,
}

/// What an annulled item has besides what it holds as any item does.
#[derive(Debug, Clone)]
struct Annulled {
    /// The item as it scores a candidate it was not given to.
    item: Arc<ItemContent>,
    /// The value of each numeric outcome that response processing sets.
    scores: BTreeMap<Identifier, VariableValue>,
}

/// Why an item cannot be annulled ([`ItemContent::annulled`]).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AnnulmentError {
    /// This outcome has its score from outside the item's processing.
    #[error("the outcome {0} is scored externally")]
    ScoredExternally(Identifier),
    /// Response processing sets this outcome to a number, and the item
    /// declares no `normal-maximum` for it.
    #[error("the outcome {0} declares no normal-maximum")]
    NoHighestScore(Identifier),
    /// The item gives no points: its response processing sets no number.
    #[error("the item's response processing sets no outcome that is a number")]
    NoScore,
}

impl ItemContent {
    /// The content of `item`. Where its response processing names a template
    /// that is not standard, the document of the template, read as a
    /// [`ResponseProcessing`](provatia_qti::ResponseProcessing), takes the
    /// place of the item's `response_processing` first.
    ///
    /// # Errors
    ///
    /// Returns what the item uses that this runtime does not run.
    pub fn new(item: AssessmentItem) -> Result<Self, ItemSupportError> {
        Self::with_images(item, &ItemImages::new())
    }

    /// The content of `item`, with `images`, the files of the URLs
    /// [`image_files`](crate::image_files) lists for it, each by the URL
    /// the item writes: the coordinate space of the image of a graphic
    /// interaction that does not declare its width and height takes the
    /// size of its file, so that the percentages of the areas of the
    /// variable it is bound to resolve; and a drawing may be of the format
    /// of the file of its canvas. A file `images` does not give leaves an
    /// area in percentages of an image of undeclared size, and a canvas
    /// whose format no element states, unresolved.
    ///
    /// # Errors
    ///
    /// Returns what the item uses that this runtime does not run.
    pub fn with_images(
        item: AssessmentItem,
        images: &ItemImages,
    ) -> Result<Self, ItemSupportError> {
        // Every field is named, so that one a later model adds is weighed
        // here.
        let AssessmentItem {
            // Metadata and presentation, which no input reads.
            identifier: _,
            title: _,
            label: _,
            xml_lang: _,
            tool_name: _,
            tool_version: _,
            extensions: _,
            stimulus_refs: _,
            companion_materials_info: _,
            stylesheets: _,
            catalog_info: _,
            // Read below, by the builders of the interactions, the rules,
            // and the declarations, and by the expressions.
            time_dependent: _,
            response_declarations: _,
            outcome_declarations: _,
            template_declarations: _,
            context_declarations: _,
            item_body: _,
            template_processing: _,
            response_processing: _,
            adaptive: _,
            // Presented by the session, from the candidate view and the item.
            modal_feedbacks: _,
        } = &item;
        let interactions = interaction::interactions(&item, images)?;
        let patterns = Patterns::new();
        let constraints = interaction::constraints(&item, &patterns)?;
        let declarations = Declarations::of(&item);
        let (template_rules, rules) = rules(&item, images, &declarations, &patterns)?;
        Ok(Self {
            view: item.candidate_view_with_feedback(),
            labelled_choice: LabelledChoice::of(&item, &interactions),
            single_choice: single_choice(&item, &interactions),
            interactions,
            constraints,
            drawn: template::drawn(&template_rules),
            template_rules,
            rules,
            pattern_bytes: patterns.cost(),
            pattern_variables: patterns.into_variables(),
            shufflables: shuffle::shufflables(&item),
            varies: visibility::varies(&item),
            typed_strings: interaction::typed_strings(&item),
            declarations,
            item,
            annulled: None,
        })
    }

    /// The item annulled, as a question found without a right answer is: its
    /// response processing gives each numeric outcome that the rules of
    /// `version`, the item or another version of it, set the `normal-maximum`
    /// declared there, whatever the candidate answered, and every other its
    /// default, such as a difficulty that no rule sets. A test session
    /// scores an instance that it did not give the candidate, which a
    /// pre-condition or a branch rule passed over, by the item itself.
    ///
    /// # Errors
    ///
    /// Returns the first outcome of `version`, in document order, that keeps
    /// it from being annulled, or that its rules set no number.
    pub fn annulled(self: &Arc<Self>, version: &Self) -> Result<Self, AnnulmentError> {
        let declared = &version.item.outcome_declarations;
        if let Some(external) = declared.iter().find(|it| it.external_scored.is_some()) {
            return Err(AnnulmentError::ScoredExternally(
                external.identifier.clone(),
            ));
        }
        let set = Rule::outcomes(&version.rules);
        let is_scored = |it: &&OutcomeDeclaration| is_number(it) && set.contains(&it.identifier);
        let mut scores = BTreeMap::new();
        for outcome in declared.iter().filter(is_scored) {
            let identifier = &outcome.identifier;
            let Some(highest) = &outcome.normal_maximum else {
                return Err(AnnulmentError::NoHighestScore(identifier.clone()));
            };
            scores.insert(identifier.clone(), number(outcome, *highest.value()));
        }
        if scores.is_empty() {
            return Err(AnnulmentError::NoScore);
        }
        scores.retain(|identifier, _| self.outcome_declaration(identifier).is_some());
        Ok(Self {
            annulled: Some(Annulled {
                item: Arc::clone(self),
                scores,
            }),
            ..Self::clone(self)
        })
    }

    /// Whether the item is annulled ([`ItemContent::annulled`]).
    #[must_use]
    pub fn is_annulled(&self) -> bool {
        self.annulled.is_some()
    }

    /// The value of each numeric outcome that response processing sets, where
    /// the item is annulled.
    pub(super) fn annulled_scores(&self) -> Option<&BTreeMap<Identifier, VariableValue>> {
        self.annulled.as_ref().map(|annulled| &annulled.scores)
    }

    /// The item as it scores a candidate it was given to, or not, as `given`
    /// says.
    pub(crate) fn scoring(&self, given: bool) -> &Self {
        match &self.annulled {
            Some(annulled) if !given => &annulled.item,
            _ => self,
        }
    }

    /// What keeps this runtime from running `item` for the files `images`
    /// gives or lacks, as [`ItemContent::with_images`] finds it:
    /// [`ItemSupportError::Coordinates`] or [`ItemSupportError::CanvasFormat`],
    /// or `None` when there is neither, or something else of the item is met
    /// first that this runtime does not run. It compiles no pattern, which
    /// may take a second for one item, so whoever stores items may ask it of
    /// each.
    #[must_use]
    pub fn image_error(item: &AssessmentItem, images: &ItemImages) -> Option<ItemSupportError> {
        let error = interaction::interactions(item, images)
            .and_then(|_| {
                let declarations = Declarations::of(item);
                rules(item, images, &declarations, &Patterns::uncompiled()).map(drop)
            })
            .err()?;
        matches!(
            error,
            ItemSupportError::Coordinates(_) | ItemSupportError::CanvasFormat(_)
        )
        .then_some(error)
    }

    /// The item the content was built from, as read.
    #[must_use]
    pub fn item(&self) -> &AssessmentItem {
        &self.item
    }

    /// The heap memory that the automata of the item's patterns take at most,
    /// in bytes, of which the length of its document tells nothing: a pattern
    /// of eleven characters can take 300 kB. The pattern that a template
    /// variable holds is each session's own.
    #[must_use]
    pub fn pattern_bytes(&self) -> usize {
        self.pattern_bytes
    }

    /// The first response variable, in the order of identifiers, that the
    /// item and `version`, another version of it, do not both declare with
    /// one cardinality and base type, which makes [`ItemSession::reevaluate`]
    /// reject `version`; `None` when a closed session of the item can be
    /// re-evaluated against it.
    ///
    /// [`ItemSession::reevaluate`]: crate::ItemSession::reevaluate
    #[must_use]
    pub fn differing_response<'c>(&'c self, version: &'c ItemContent) -> Option<&'c Identifier> {
        let declared = |content: &ItemContent, identifier: &Identifier| {
            content
                .response_declaration(identifier)
                .map(|declaration| (declaration.cardinality, declaration.base_type))
        };
        self.response_identifiers()
            .chain(version.response_identifiers())
            .filter(|identifier| declared(self, identifier) != declared(version, identifier))
            .min()
    }

    /// Whether the item holds an interaction: one that holds none, such as
    /// a page of instructions, asks the candidate for no answer.
    #[must_use]
    pub fn holds_interaction(&self) -> bool {
        !self.interactions.is_empty()
    }

    /// Whether the item asks the candidate for an answer: it holds an
    /// interaction, and stands for a question (interpretation INT-124).
    #[must_use]
    pub fn asks_for_answer(&self) -> bool {
        self.holds_interaction() && self.item.questions() > 0
    }

    /// The response of the item's choice interaction whose `max-choices` is
    /// 1, where every other interaction of the item is a media interaction,
    /// whose response counts plays and is no answer (interpretations INT-100
    /// and INT-101).
    #[must_use]
    pub fn single_choice(&self) -> Option<&Identifier> {
        self.single_choice.as_ref()
    }

    /// Whether the item holds a media interaction.
    #[must_use]
    pub fn holds_media(&self) -> bool {
        self.interactions
            .values()
            .any(|interaction| matches!(interaction, Interaction::Media(_)))
    }

    /// The interaction bound to the response variable `response`, if any.
    pub(crate) fn interaction(&self, response: &Identifier) -> Option<&Interaction> {
        self.interactions.get(response)
    }

    /// The response variables of the item's end-attempt interactions, each
    /// with its interaction.
    pub(crate) fn end_attempts(&self) -> impl Iterator<Item = (&Identifier, &EndAttempt)> {
        self.interactions
            .iter()
            .filter_map(|(response, interaction)| match interaction {
                Interaction::EndAttempt(end) => Some((response, end)),
                _ => None,
            })
    }

    /// Whether `response` is the variable of an end-attempt interaction, whose
    /// default value "is always ignored" (QTI 3.0.1 information model,
    /// section 5.45).
    pub(crate) fn ends_attempt(&self, response: &Identifier) -> bool {
        matches!(self.interaction(response), Some(Interaction::EndAttempt(_)))
    }

    /// Whether `response` is the variable of a media interaction, its count
    /// of plays, in an item that holds an interaction of another kind, where
    /// a play is no answer of the candidate (interpretation INT-100).
    pub(crate) fn counts_plays_beside_a_question(&self, response: &Identifier) -> bool {
        let is_media = |interaction: &Interaction| matches!(interaction, Interaction::Media(_));
        self.interaction(response).is_some_and(is_media)
            && !self.interactions.values().all(is_media)
    }

    /// The constraints of the item's interactions, by response variable.
    pub(crate) fn constraints(&self) -> &BTreeMap<Identifier, Vec<Constraint>> {
        &self.constraints
    }

    /// The rules of the item's template processing, in order.
    pub(crate) fn template_rules(&self) -> &[template::Rule] {
        &self.template_rules
    }

    /// The template variables that nothing but a draw sets
    /// ([`template::drawn`]).
    pub(crate) fn drawn(&self) -> &BTreeSet<Identifier> {
        &self.drawn
    }

    /// The rules of the item's response processing, in order.
    pub(crate) fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The item's interactions that may shuffle their choices.
    pub(crate) fn shufflables(&self) -> &[Shufflable] {
        &self.shufflables
    }

    /// The item's only interaction, where it is a choice interaction whose
    /// choices have labels.
    pub(crate) fn labelled_choice(&self) -> Option<&LabelledChoice> {
        self.labelled_choice.as_ref()
    }

    /// The item's `candidate` view with its feedback.
    pub(crate) fn view(&self) -> &AssessmentItem {
        &self.view
    }

    /// Whether the item's body holds a part that a variable shows or hides.
    pub(super) fn varies(&self) -> bool {
        self.varies
    }

    /// Each text interaction of the item bound to a number that captures the
    /// string typed: the variable it is bound to, and the one capturing the
    /// string.
    pub(crate) fn typed_strings(&self) -> &[(Identifier, Identifier)] {
        &self.typed_strings
    }

    /// Where each variable of the item is declared.
    pub(crate) fn declarations(&self) -> &Declarations {
        &self.declarations
    }

    /// The declaration of the response variable `identifier`.
    pub(crate) fn response_declaration(
        &self,
        identifier: &Identifier,
    ) -> Option<&ResponseDeclaration> {
        self.declarations.response(&self.item, identifier)
    }

    /// The declaration of the outcome variable `identifier`.
    pub(crate) fn outcome_declaration(
        &self,
        identifier: &Identifier,
    ) -> Option<&OutcomeDeclaration> {
        self.declarations.outcome(&self.item, identifier)
    }

    /// Whether the item declares the outcome `identifier` as one that is
    /// scored externally.
    pub(super) fn is_externally_scored(&self, identifier: &Identifier) -> bool {
        self.outcome_declaration(identifier)
            .is_some_and(|declaration| declaration.external_scored.is_some())
    }

    /// Whether a CAT engine may set the item's variable `identifier`: an
    /// outcome declared `externalMachine`, or a name the item gives no
    /// variable (CAT 1.0 implementation guide, section 4.3.2).
    pub(crate) fn set_by_engines(&self, identifier: &Identifier) -> bool {
        match self.outcome_declaration(identifier) {
            Some(declaration) => {
                declaration.external_scored == Some(ExternalScored::ExternalMachine)
            }
            None => {
                self.declared(identifier).is_none()
                    && *identifier != *QTI_CONTEXT
                    && BuiltIn::from_token(identifier.as_str()).is_none()
            }
        }
    }

    /// Whether `value` fits the declaration of the outcome `identifier`, as
    /// any does where there is none.
    pub(crate) fn fits_declaration(&self, identifier: &Identifier, value: &VariableValue) -> bool {
        self.outcome_declaration(identifier)
            .is_none_or(|declaration| value.fits(declaration.cardinality, declaration.base_type))
    }

    /// The declaration of the template variable `identifier`.
    pub(crate) fn template_declaration(
        &self,
        identifier: &Identifier,
    ) -> Option<&TemplateDeclaration> {
        self.declarations.template(&self.item, identifier)
    }

    /// The declaration of the context variable `identifier`.
    pub(crate) fn context_declaration(
        &self,
        identifier: &Identifier,
    ) -> Option<&ContextDeclaration> {
        self.declarations.context(&self.item, identifier)
    }

    /// The identifiers of the item's context variables, in order.
    pub(crate) fn context_identifiers(&self) -> impl Iterator<Item = &Identifier> {
        self.declarations.contexts.keys()
    }

    /// The declaration of the response, outcome, template, or context
    /// variable `identifier`.
    pub(crate) fn declared(&self, identifier: &Identifier) -> Option<Declared<'_>> {
        macro_rules! declared {
            ($kind:ident, $declaration:expr) => {
                $declaration.map(|declaration| Declared {
                    kind: Kind::$kind,
                    cardinality: declaration.cardinality,
                    base_type: declaration.base_type,
                    default: declaration.default_value.as_ref(),
                })
            };
        }
        declared!(Response, self.response_declaration(identifier))
            .or_else(|| declared!(Outcome, self.outcome_declaration(identifier)))
            .or_else(|| declared!(Template, self.template_declaration(identifier)))
            .or_else(|| declared!(Context, self.context_declaration(identifier)))
    }

    /// Each variable of the item that `kind` declares, with its cardinality
    /// and base type.
    pub(crate) fn variables(
        &self,
        kind: Kind,
    ) -> impl Iterator<Item = (&Identifier, Cardinality, Option<BaseType>)> {
        match kind {
            Kind::Response => &self.declarations.responses,
            Kind::Outcome => &self.declarations.outcomes,
            Kind::Template => &self.declarations.templates,
            Kind::Context => &self.declarations.contexts,
        }
        .keys()
        .filter_map(|identifier| {
            let declared = self.declared(identifier)?;
            Some((identifier, declared.cardinality, declared.base_type))
        })
    }

    /// The default value the response, outcome, template, or context
    /// variable `identifier` declares, or NULL.
    pub(crate) fn declared_default(&self, identifier: &Identifier) -> VariableValue {
        self.declared(identifier)
            .and_then(|declared| {
                let default = declared.default?;
                Some(VariableValue::from_declared(
                    declared.cardinality,
                    &default.values,
                ))
            })
            .unwrap_or(VariableValue::Null)
    }

    /// The values of `supplied` for context variables the item declares with
    /// their cardinality and base type.
    pub(crate) fn context_values(
        &self,
        supplied: &BTreeMap<Identifier, VariableValue>,
    ) -> BTreeMap<Identifier, VariableValue> {
        supplied
            .iter()
            .filter(|(identifier, value)| {
                self.context_declaration(identifier)
                    .is_some_and(|declared| value.fits(declared.cardinality, declared.base_type))
            })
            .map(|(identifier, value)| (identifier.clone(), value.clone()))
            .collect()
    }

    /// The default value of each context variable the item declares, by
    /// identifier.
    pub(crate) fn context_defaults(&self) -> BTreeMap<Identifier, VariableValue> {
        self.context_identifiers()
            .map(|identifier| (identifier.clone(), self.declared_default(identifier)))
            .collect()
    }

    /// The identifiers of the item's template variables, in order.
    pub(crate) fn template_identifiers(&self) -> impl Iterator<Item = &Identifier> {
        self.declarations.templates.keys()
    }

    /// The template variables that hold the pattern of a
    /// `qti-pattern-match`, which a session compiles when it sets them.
    pub(crate) fn pattern_variables(&self) -> &BTreeSet<Identifier> {
        &self.pattern_variables
    }

    /// The identifiers of the item's response variables, in order.
    pub(crate) fn response_identifiers(&self) -> impl Iterator<Item = &Identifier> {
        self.declarations.responses.keys()
    }

    /// The identifiers of the item's outcome variables, in order.
    pub(crate) fn outcome_identifiers(&self) -> impl Iterator<Item = &Identifier> {
        self.declarations.outcomes.keys()
    }
}

/// What declares a variable of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Response,
    Outcome,
    Template,
    Context,
}

/// The rules of the template and of the response processing of `item`, whose
/// variables `declarations` finds, each area in the space that `images` gives
/// it and each pattern compiled into `patterns`.
fn rules(
    item: &AssessmentItem,
    images: &ItemImages,
    declarations: &Declarations,
    patterns: &Patterns,
) -> Result<(Vec<template::Rule>, Vec<Rule>), ItemSupportError> {
    let scope = ItemScope {
        item,
        declarations,
        spaces: &graphic::spaces(item, images),
        tables: &Tables::default(),
    };
    let template_rules = template::rules(&scope, patterns)?;
    Ok((template_rules, processing::rules(&scope, patterns)?))
}

/// A variable as its declaration declares it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Declared<'c> {
    pub(crate) kind: Kind,
    pub(crate) cardinality: Cardinality,
    pub(crate) base_type: Option<BaseType>,
    /// Its declared default value, if any.
    pub(crate) default: Option<&'c DefaultValue>,
}

/// Where each variable of an item is declared: the index of its
/// declaration among those of its kind, by identifier, so that finding one
/// takes the logarithm of their number.
#[derive(Debug, Clone)]
pub(crate) struct Declarations {
    responses: BTreeMap<Identifier, usize>,
    outcomes: BTreeMap<Identifier, usize>,
    templates: BTreeMap<Identifier, usize>,
    /// All but the built-in `QTI_CONTEXT`, whose value the caller gives.
    contexts: BTreeMap<Identifier, usize>,
}

impl Declarations {
    /// Where each variable of `item` is declared.
    pub(crate) fn of(item: &AssessmentItem) -> Self {
        macro_rules! indexes {
            ($declarations:expr) => {
                $declarations
                    .iter()
                    .enumerate()
                    .map(|(index, declaration)| (declaration.identifier.clone(), index))
                    .collect()
            };
        }
        let mut contexts: BTreeMap<_, _> = indexes!(item.context_declarations);
        contexts.remove(&*QTI_CONTEXT);
        Self {
            responses: indexes!(item.response_declarations),
            outcomes: indexes!(item.outcome_declarations),
            templates: indexes!(item.template_declarations),
            contexts,
        }
    }

    /// The declaration of the response variable `identifier` of `item`,
    /// the item these declarations are of.
    pub(crate) fn response<'i>(
        &self,
        item: &'i AssessmentItem,
        identifier: &Identifier,
    ) -> Option<&'i ResponseDeclaration> {
        item.response_declarations
            .get(*self.responses.get(identifier)?)
    }

    /// The declaration of the outcome variable `identifier` of `item`.
    pub(crate) fn outcome<'i>(
        &self,
        item: &'i AssessmentItem,
        identifier: &Identifier,
    ) -> Option<&'i OutcomeDeclaration> {
        item.outcome_declarations
            .get(*self.outcomes.get(identifier)?)
    }

    /// The declaration of the template variable `identifier` of `item`.
    pub(crate) fn template<'i>(
        &self,
        item: &'i AssessmentItem,
        identifier: &Identifier,
    ) -> Option<&'i TemplateDeclaration> {
        item.template_declarations
            .get(*self.templates.get(identifier)?)
    }

    /// The declaration of the context variable `identifier` of `item`,
    /// but the built-in `QTI_CONTEXT`.
    pub(crate) fn context<'i>(
        &self,
        item: &'i AssessmentItem,
        identifier: &Identifier,
    ) -> Option<&'i ContextDeclaration> {
        item.context_declarations
            .get(*self.contexts.get(identifier)?)
    }
}

/// The response of the choice interaction of `item`, whose `interactions`
/// are given, where its `max-choices` is 1 and every other interaction is a
/// media interaction.
fn single_choice(
    item: &AssessmentItem,
    interactions: &BTreeMap<Identifier, Interaction>,
) -> Option<Identifier> {
    let mut answers = interactions
        .iter()
        .filter(|(_, interaction)| !matches!(interaction, Interaction::Media(_)));
    let (response, _) = answers.next()?;
    let mut found = None;
    if answers.next().is_none()
        && let Some(body) = &item.item_body
    {
        body.visit(|part| {
            if let BodyPart::ChoiceInteraction(interaction) = part {
                found = Some(found.unwrap_or(true) && interaction.max_choices() == 1);
            }
        });
    }
    (found == Some(true)).then(|| response.clone())
}

/// Whether the outcome `declaration` declares is a single number.
fn is_number(declaration: &OutcomeDeclaration) -> bool {
    declaration.cardinality == Cardinality::Single
        && matches!(
            declaration.base_type,
            Some(BaseType::Integer | BaseType::Float)
        )
}

/// `value` as a value of the outcome `declaration` declares, a single number.
fn number(declaration: &OutcomeDeclaration, value: f64) -> VariableValue {
    VariableValue::Single(if declaration.base_type == Some(BaseType::Integer) {
        #[expect(clippy::cast_possible_truncation, reason = "a score is far below 2^53")]
        Single::Integer(value as i64)
    } else {
        Single::Float(value)
    })
}

#[cfg(test)]
mod tests {
    use provatia_qti::ResponseProcessing;

    use super::*;
    use crate::expression::Expression;
    use crate::unsupported::ItemSupportError;

    /// An item with a `RESPONSE` of base type `identifier` and a `SCORE`,
    /// declared as `declarations` add, scored by `processing`.
    fn scored_item(declarations: &str, processing: &str) -> AssessmentItem {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 {declarations}
                 {processing}
               </qti-assessment-item>"#
        ))
        .expect("the item reads")
    }

    /// The test of interpretation INT-101 of the conformance suite.
    #[test]
    fn a_choice_of_one_option_beside_media_interactions_alone_is_a_single_choice() {
        let content = |body: &str| {
            let cardinality = if body.contains(r#"max-choices="1""#) {
                "single"
            } else {
                "multiple"
            };
            let item = AssessmentItem::read(&format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                     <qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="identifier"/>
                     <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
                     <qti-response-declaration identifier="TEXT" cardinality="single" base-type="string"/>
                     <qti-item-body>{body}</qti-item-body>
                   </qti-assessment-item>"#
            ))
            .expect("the item reads");
            ItemContent::new(item).expect("the item is supported")
        };
        let choice = |max: u32| {
            format!(
                r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="{max}"><qti-simple-choice identifier="A">A</qti-simple-choice><qti-simple-choice identifier="B">B</qti-simple-choice></qti-choice-interaction>"#
            )
        };
        let media = r#"<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="2"><audio src="a.wav"/></qti-media-interaction>"#;
        let text = r#"<p><qti-text-entry-interaction response-identifier="TEXT"/></p>"#;
        let response = Identifier::from_static("RESPONSE");
        let cases = [
            (choice(1), Some(&response), false),
            (format!("{media}{}", choice(1)), Some(&response), true),
            (choice(2), None, false),
            (format!("{}{text}", choice(1)), None, false),
            (media.to_owned(), None, true),
        ];
        for (body, single, plays) in cases {
            let content = content(&body);
            assert_eq!(
                (content.single_choice(), content.holds_media()),
                (single, plays),
                "{body}"
            );
        }
    }

    #[test]
    fn an_item_scored_by_a_template_whose_document_is_not_given_is_not_run() {
        let own = "https://example.org/rptemplates/own.xml";
        let item = scored_item(
            "",
            &format!(r#"<qti-response-processing template="{own}"/>"#),
        );
        assert_eq!(
            ItemContent::new(item).map(drop),
            Err(ItemSupportError::ResponseProcessingTemplate(own.to_owned()))
        );
    }

    #[test]
    fn a_template_that_names_what_the_item_lacks_or_the_runtime_does_not_run_is_not_run() {
        let scored_by = |rules: &str| {
            let template = ResponseProcessing::read(&format!(
                r#"<qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">{rules}</qti-response-processing>"#
            ));
            let mut item = scored_item("", "");
            item.response_processing = Some(template.expect("the template reads"));
            item
        };
        let cases = [
            (
                r#"<qti-set-outcome-value identifier="SCORE"><qti-map-response identifier="RESPONSE"/></qti-set-outcome-value>"#,
                ItemSupportError::NoMapping(Identifier::from_static("RESPONSE")),
            ),
            (
                r#"<qti-set-outcome-value identifier="BONUS"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>"#,
                ItemSupportError::UndeclaredVariable(Identifier::from_static("BONUS")),
            ),
            (
                r#"<qti-set-outcome-value identifier="SCORE"><qti-variable identifier="TIME"/></qti-set-outcome-value>"#,
                ItemSupportError::UndeclaredVariable(Identifier::from_static("TIME")),
            ),
            (
                r#"<qti-set-outcome-value identifier="SCORE"><qti-custom-operator class="mean"><qti-base-value base-type="float">1</qti-base-value></qti-custom-operator></qti-set-outcome-value>"#,
                ItemSupportError::Expression("qti-custom-operator"),
            ),
            (
                r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="rules.xml"/>"#,
                ItemSupportError::ResponseRule("xi:include"),
            ),
        ];
        for (rules, failure) in cases {
            assert_eq!(
                ItemContent::new(scored_by(rules)).map(drop),
                Err(failure),
                "{rules}"
            );
        }
    }

    #[test]
    fn an_area_mapping_whose_coordinates_need_an_image_file_not_given_is_not_run() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
                   <qti-area-mapping>
                     <qti-area-map-entry shape="circle" coords="50%,50%,10" mapped-value="1"/>
                   </qti-area-mapping>
                 </qti-response-declaration>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 <qti-item-body>
                   <qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                     <img src="mars.png" alt="Mars"/>
                   </qti-select-point-interaction>
                 </qti-item-body>
                 <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response_point.xml"/>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        assert_eq!(
            ItemContent::new(item).map(drop),
            Err(ItemSupportError::Coordinates("50%,50%,10".to_owned()))
        );
    }

    /// kernel/content-repository#Image whose size no file gives
    #[test]
    fn what_is_wrong_with_the_images_of_an_item_is_found_without_compiling_its_patterns() {
        let too_long = "a".repeat(1_025);
        // Each of five variables that hold a pattern reserves a quarter of what
        // the patterns of an item may cost.
        let five = |write: fn(&str) -> String| ["A", "B", "C", "D", "E"].map(write).concat();
        let variables = five(|name| {
            format!(
                r#"<qti-template-declaration identifier="{name}" cardinality="single" base-type="string"/>"#
            )
        });
        let held = five(|name| {
            format!(
                r#"<qti-pattern-match pattern="{{{name}}}"><qti-variable identifier="NAME"/></qti-pattern-match>"#
            )
        });
        let item = |image: &str| {
            AssessmentItem::read(&format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                     <qti-response-declaration identifier="MOON" cardinality="single" base-type="point"/>
                     <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"/>
                     <qti-outcome-declaration identifier="NEAR" cardinality="single" base-type="boolean"/>
                     {variables}
                     <qti-item-body>
                       <p><qti-text-entry-interaction response-identifier="NAME" pattern-mask="{too_long}"/></p>
                       <qti-select-point-interaction response-identifier="MOON" max-choices="1"><img src="mars.png" alt="Mars"{image}/></qti-select-point-interaction>
                     </qti-item-body>
                     <qti-response-processing>
                       <qti-set-outcome-value identifier="NEAR"><qti-and>
                         {held}
                         <qti-pattern-match pattern="{too_long}"><qti-variable identifier="NAME"/></qti-pattern-match>
                         <qti-inside shape="circle" coords="50%,50%,10"><qti-variable identifier="MOON"/></qti-inside>
                       </qti-and></qti-set-outcome-value>
                     </qti-response-processing>
                   </qti-assessment-item>"#
            ))
            .expect("the item reads")
        };
        let images = ItemImages::new();
        let unsized_image = item("");
        assert_eq!(
            ItemContent::image_error(&unsized_image, &images),
            Some(ItemSupportError::Coordinates("50%,50%,10".to_owned()))
        );
        assert_eq!(
            ItemContent::image_error(&item(r#" width="400" height="200""#), &images),
            None
        );
        assert!(
            matches!(
                ItemContent::new(unsized_image),
                Err(ItemSupportError::Pattern { .. })
            ),
            "content is not built of a pattern of 1,025 characters"
        );
    }

    #[test]
    fn the_expressions_that_name_a_variable_share_what_its_declaration_holds() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"><qti-mapping><qti-map-entry map-key="Mars" mapped-value="1"/></qti-mapping></qti-response-declaration>
                 <qti-response-declaration identifier="MOON" cardinality="single" base-type="point"><qti-area-mapping><qti-area-map-entry shape="circle" coords="5,5,2" mapped-value="1"/></qti-area-mapping></qti-response-declaration>
                 <qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="float"><qti-interpolation-table><qti-interpolation-table-entry source-value="1" target-value="2"/></qti-interpolation-table></qti-outcome-declaration>
                 <qti-response-processing>
                   <qti-lookup-outcome-value identifier="GRADE"><qti-map-response identifier="NAME"/></qti-lookup-outcome-value>
                   <qti-lookup-outcome-value identifier="GRADE"><qti-map-response identifier="NAME"/></qti-lookup-outcome-value>
                   <qti-lookup-outcome-value identifier="GRADE"><qti-map-response-point identifier="MOON"/></qti-lookup-outcome-value>
                   <qti-lookup-outcome-value identifier="GRADE"><qti-map-response-point identifier="MOON"/></qti-lookup-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let content = ItemContent::new(item).expect("the runtime runs the item");
        let applied: Vec<_> = content
            .rules
            .iter()
            .map(|rule| match rule {
                Rule::LookupOutcomeValue {
                    table, expression, ..
                } => (table, expression),
                _ => panic!("not a lookup: {rule:?}"),
            })
            .collect();
        for pair in applied.chunks(2) {
            let [(first_table, first), (second_table, second)] = pair else {
                panic!("the rules are in pairs")
            };
            assert!(Arc::ptr_eq(first_table, second_table));
            assert!(match (first, second) {
                (Expression::MapResponse(_, first), Expression::MapResponse(_, second)) =>
                    Arc::ptr_eq(first, second),
                (
                    Expression::MapResponsePoint(_, first),
                    Expression::MapResponsePoint(_, second),
                ) => Arc::ptr_eq(first, second),
                _ => false,
            });
        }
    }

    #[test]
    fn template_processing_that_sets_what_the_item_does_not_declare_is_not_run() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 <qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
                 <qti-template-processing>
                   <qti-set-template-value identifier="A"><qti-base-value base-type="integer">1</qti-base-value></qti-set-template-value>
                   <qti-set-correct-response identifier="RESPONSE"><qti-variable identifier="A"/></qti-set-correct-response>
                   <qti-set-default-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-default-value>
                 </qti-template-processing>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        // A caller can build an item whose rules name variables it does
        // not declare, which reading would reject.
        let without = |remove: fn(&mut AssessmentItem)| {
            let mut item = item.clone();
            remove(&mut item);
            ItemContent::new(item).map(drop)
        };
        let undeclared = |variable| {
            Err(ItemSupportError::UndeclaredVariable(
                Identifier::from_static(variable),
            ))
        };
        assert_eq!(
            without(|item| item.template_declarations.clear()),
            undeclared("A")
        );
        assert_eq!(
            without(|item| item.response_declarations.clear()),
            undeclared("RESPONSE")
        );
        assert_eq!(
            without(|item| item.outcome_declarations.clear()),
            undeclared("SCORE")
        );
    }

    #[test]
    fn an_item_with_a_custom_interaction_is_not_run() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
                 <qti-response-declaration identifier="ORBIT" cardinality="single" base-type="string"/>
                 <qti-item-body>
                   <qti-choice-interaction response-identifier="RESPONSE">
                     <qti-simple-choice identifier="A">Mars</qti-simple-choice>
                   </qti-choice-interaction>
                   <qti-custom-interaction response-identifier="ORBIT"/>
                 </qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        assert_eq!(
            ItemContent::new(item).map(drop),
            Err(ItemSupportError::Construct("qti-custom-interaction"))
        );
    }

    #[test]
    fn the_candidate_view_keeps_the_rubric_blocks_for_candidates_alone() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-item-body>
                   <qti-rubric-block use="instructions" view="candidate"><qti-content-body><p>Name one moon.</p></qti-content-body></qti-rubric-block>
                   <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Accept either moon.</p></qti-content-body></qti-rubric-block>
                 </qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let content = ItemContent::new(item).expect("the runtime runs the item");
        let markup = content.view().to_xml();
        assert!(markup.contains("Name one moon."), "{markup}");
        assert!(!markup.contains("Accept either moon."), "{markup}");
    }
}
