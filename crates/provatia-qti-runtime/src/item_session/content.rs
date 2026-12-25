//! The content an item session runs: an item this runtime runs, in the form
//! it runs it.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, ContextDeclaration, DefaultValue, ExternalScored,
    Identifier, OutcomeDeclaration, ResponseDeclaration, ResponseProcessing, TemplateDeclaration,
    VariableValue,
};

use provatia_qti::content::BodyPart;

use super::graphic;
use super::interaction::{self, Constraint, EndAttempt, Interaction};
use super::labels::LabelledChoice;
use super::processing;
use super::shuffle::{self, Shufflable};
use super::template;
use super::variables::{BuiltIn, QTI_CONTEXT};
use super::visibility::Visibilities;
use crate::expression::{ItemScope, Patterns};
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
    /// The template variables that hold the pattern of a
    /// `qti-pattern-match`.
    pattern_variables: BTreeSet<Identifier>,
    /// Its interactions that may shuffle their choices, in document order.
    shufflables: Vec<Shufflable>,
    /// What decides whether the candidate can operate each interaction.
    visibilities: Visibilities,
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
}

impl ItemContent {
    /// The content of `item`.
    ///
    /// # Errors
    ///
    /// Returns what the item uses that this runtime does not run.
    pub fn new(item: AssessmentItem) -> Result<Self, ItemSupportError> {
        Self::checked(item, None, &ItemImages::new())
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
    /// ```
    /// use provatia_qti::{AssessmentItem, Identifier, Point, Single, VariableValue};
    /// use provatia_qti_runtime::{
    ///     ImageFile, ImageSize, ItemContent, ItemImages, ItemSession, Timestamp,
    /// };
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="olympus" title="Olympus Mons" time-dependent="false">
    ///       <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
    ///         <qti-area-mapping default-value="0">
    ///           <qti-area-map-entry shape="circle" coords="25%,50%,10%" mapped-value="1"/>
    ///         </qti-area-mapping>
    ///       </qti-response-declaration>
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///       <qti-item-body>
    ///         <qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
    ///           <img src="mars.png" alt="Mars"/>
    ///         </qti-select-point-interaction>
    ///       </qti-item-body>
    ///       <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response_point.xml"/>
    ///     </qti-assessment-item>"#)?;
    /// assert!(ItemContent::new(item.clone()).is_err(), "the size of mars.png is not known");
    /// let size = Some(ImageSize { width: 400, height: 200 });
    /// let images = ItemImages::from([(
    ///     "mars.png".to_owned(),
    ///     ImageFile { media_type: "image/png", size },
    /// )]);
    /// // A circle about (100, 100) of radius 20.
    /// let content = ItemContent::with_images(item, &images)?;
    /// let mut session = ItemSession::new(&content, 1);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// let point = VariableValue::Single(Single::Point(Point { x: 115, y: 110 }));
    /// let response = Identifier::from_static("RESPONSE");
    /// session.respond(&content, [(response, point)].into())?;
    /// session.submit(&content, Timestamp::from_unix_milliseconds(1_000))?;
    /// let score = session.variable(&Identifier::from_static("SCORE"));
    /// assert_eq!(score, Some(VariableValue::Single(Single::Float(1.0))));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns what the item uses that this runtime does not run.
    pub fn with_images(
        item: AssessmentItem,
        images: &ItemImages,
    ) -> Result<Self, ItemSupportError> {
        Self::checked(item, None, images)
    }

    /// The content of `item`, whose response processing names a template
    /// this runtime does not provide, with `template`, that template's
    /// document, such as a content package supplies at the item's
    /// `template-location`. The template's rules score the item as its own
    /// rules would; an item naming a standard template is scored by it, and
    /// `template` is not read.
    ///
    /// ```
    /// use provatia_qti::{
    ///     AssessmentItem, Identifier, ResponseProcessing, Single, VariableValue,
    /// };
    /// use provatia_qti_runtime::{ItemContent, ItemSession, Timestamp};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="attempted" title="Red planet" time-dependent="false">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///       <qti-response-processing template="https://example.org/rptemplates/attempted.xml"/>
    ///     </qti-assessment-item>"#)?;
    /// let attempted = ResponseProcessing::read(r#"
    ///     <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
    ///       <qti-set-outcome-value identifier="SCORE">
    ///         <qti-base-value base-type="float">0.5</qti-base-value>
    ///       </qti-set-outcome-value>
    ///     </qti-response-processing>"#)?;
    /// let content = ItemContent::with_template(item.clone(), &attempted)?;
    /// let mut session = ItemSession::new(&content, 1);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// session.submit(&content, Timestamp::from_unix_milliseconds(1_000))?;
    /// let score = session.variable(&Identifier::from_static("SCORE"));
    /// assert_eq!(score, Some(VariableValue::Single(Single::Float(0.5))));
    /// assert!(ItemContent::new(item).is_err());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns what the item, or the template, uses that this runtime does
    /// not run.
    pub fn with_template(
        item: AssessmentItem,
        template: &ResponseProcessing,
    ) -> Result<Self, ItemSupportError> {
        Self::checked(item, Some(template), &ItemImages::new())
    }

    /// The item the content was built from, as read.
    #[must_use]
    pub fn item(&self) -> &AssessmentItem {
        &self.item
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

    /// What decides whether the candidate can operate each interaction of
    /// the item.
    pub(crate) fn visibilities(&self) -> &Visibilities {
        &self.visibilities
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
        let declared = |kind, cardinality, base_type, default| Declared {
            kind,
            cardinality,
            base_type,
            default,
        };
        self.response_declaration(identifier)
            .map(|declaration| {
                declared(
                    Kind::Response,
                    declaration.cardinality,
                    declaration.base_type,
                    declaration.default_value.as_ref(),
                )
            })
            .or_else(|| {
                self.outcome_declaration(identifier).map(|declaration| {
                    declared(
                        Kind::Outcome,
                        declaration.cardinality,
                        declaration.base_type,
                        declaration.default_value.as_ref(),
                    )
                })
            })
            .or_else(|| {
                self.template_declaration(identifier).map(|declaration| {
                    declared(
                        Kind::Template,
                        declaration.cardinality,
                        declaration.base_type,
                        declaration.default_value.as_ref(),
                    )
                })
            })
            .or_else(|| {
                self.context_declaration(identifier).map(|declaration| {
                    declared(
                        Kind::Context,
                        declaration.cardinality,
                        declaration.base_type,
                        declaration.default_value.as_ref(),
                    )
                })
            })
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

    /// The content of `item`, `template` the document supplied for a
    /// response processing template the runtime does not provide: the item
    /// holds no construct
    /// [`ItemSupportError::Construct`](crate::ItemSupportError::Construct)
    /// lists, and the runtime runs its template and response processing,
    /// with the image files `images` gives. Its `candidate` view is
    /// computed once, here.
    fn checked(
        item: AssessmentItem,
        template: Option<&ResponseProcessing>,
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
        let spaces = graphic::spaces(&item, images);
        let declarations = Declarations::of(&item);
        let scope = ItemScope {
            item: &item,
            declarations: &declarations,
            spaces: &spaces,
        };
        let template_rules = template::rules(&scope, &patterns)?;
        let rules = processing::rules(&scope, template, &patterns)?;
        Ok(Self {
            view: item.candidate_view_with_feedback(),
            labelled_choice: LabelledChoice::of(&item, &interactions),
            single_choice: single_choice(&item, &interactions),
            interactions,
            constraints,
            drawn: template::drawn(&template_rules),
            template_rules,
            rules,
            pattern_variables: patterns.into_variables(),
            shufflables: shuffle::shufflables(&item),
            visibilities: Visibilities::of(&item),
            typed_strings: interaction::typed_strings(&item),
            declarations,
            item,
        })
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
        fn indexes<'i>(
            identifiers: impl Iterator<Item = &'i Identifier>,
        ) -> BTreeMap<Identifier, usize> {
            identifiers
                .enumerate()
                .map(|(index, identifier)| (identifier.clone(), index))
                .collect()
        }
        Self {
            responses: indexes(
                item.response_declarations
                    .iter()
                    .map(|declaration| &declaration.identifier),
            ),
            outcomes: indexes(
                item.outcome_declarations
                    .iter()
                    .map(|declaration| &declaration.identifier),
            ),
            templates: indexes(
                item.template_declarations
                    .iter()
                    .map(|declaration| &declaration.identifier),
            ),
            contexts: indexes(
                item.context_declarations
                    .iter()
                    .map(|declaration| &declaration.identifier)
                    .filter(|identifier| **identifier != *QTI_CONTEXT),
            ),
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let own =
            r#"<qti-response-processing template="https://example.org/rptemplates/own.xml"/>"#;
        let template = |rules: &str| {
            ResponseProcessing::read(&format!(
                r#"<qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">{rules}</qti-response-processing>"#
            ))
            .expect("the template reads")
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
                ItemContent::with_template(scored_item("", own), &template(rules)).map(drop),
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
