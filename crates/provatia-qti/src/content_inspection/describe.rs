//! Descriptions of documents: what a document declares and uses, read
//! without executing it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::{self, Display, Formatter};
use std::hash::Hash;
use std::slice::Iter;

use super::answer_scores::Penalty;
use crate::content::interaction::InteractionKind;
use crate::content::{BodyPart, Walk};
use crate::expression::{BinaryOperator, Expression, UnaryOperator, VariadicOperator};
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::simple_types::{Identifier, Views};
use crate::test::{
    AssessmentItemRef, AssessmentSection, AssessmentTest, ItemControl, NavigationMode,
    SectionAssembly, SectionMember, SubmissionMode, TestPart, TestPartSection, TimeLimits,
};
use crate::variable_value::{Single, VariableValue};
use crate::variables::{
    BaseType, Cardinality, ContextDeclaration, ExternalScored, LookupTable, OutcomeDeclaration,
};

/// The kind of a described document, with what only that kind holds.
#[derive(Debug, Clone, PartialEq)]
pub enum DocumentKind {
    /// A `qti-assessment-item`, described by [`AssessmentItem::describe`],
    /// with what a test that refers to it tells of it.
    Item(ItemInTest),
    /// A `qti-assessment-stimulus`, described by
    /// [`AssessmentStimulus::describe`]: it declares no outcome and its
    /// body admits no interaction.
    Stimulus,
    /// A section document, described by [`AssessmentSection::describe`]:
    /// it declares no outcome.
    Section(SectionsDescription),
    /// A `qti-assessment-test`, described by [`AssessmentTest::describe`],
    /// with its test parts and sections.
    Test(SectionsDescription, TestStructure),
}

/// What the description of a test takes from that of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInTest {
    /// How many questions it stands for ([`AssessmentItem::questions`]).
    pub questions: usize,
    /// What a wrong answer to it costs ([`AssessmentItem::penalty`]).
    pub penalty: Option<Penalty>,
    /// The outcomes beside `SCORE` that its response processing may leave below
    /// 0, and the responses that a mapping may give less than 0, which cost
    /// points where the test counts them.
    pub below_0: Vec<Identifier>,
}

/// The time limits of a test, a test part, or a section, in seconds, as its
/// `qti-time-limits` declares them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TimeLimitsDescription {
    /// Its `min-time`, when declared.
    pub minimum_seconds: Option<f64>,
    /// Its `max-time`, when declared.
    pub maximum_seconds: Option<f64>,
}

impl TimeLimitsDescription {
    /// The time limits `limits` declare, if any.
    fn of(limits: Option<&TimeLimits>) -> Self {
        limits.map_or_else(Self::default, |limits| Self {
            minimum_seconds: limits.min_time.as_ref().map(|time| *time.value()),
            maximum_seconds: limits.max_time.as_ref().map(|time| *time.value()),
        })
    }
}

/// The test parts and sections of a test, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct TestStructure {
    /// The test's own time limits.
    pub time_limits: TimeLimitsDescription,
    /// Whether the [`ItemControl`] in force for any of its item references
    /// allows a review and shows the solution.
    pub shows_solutions: bool,
    /// What its own outcome processing may take for a wrong answer, beside what
    /// its items do.
    pub penalty: Option<Penalty>,
    /// Its test parts.
    pub parts: Vec<PartStructure>,
}

/// A test part, with its sections in order.
#[derive(Debug, Clone, PartialEq)]
pub struct PartStructure {
    /// Its identifier.
    pub identifier: Identifier,
    /// Its title, when it has one.
    pub title: Option<String>,
    /// How a candidate moves through its items.
    pub navigation_mode: NavigationMode,
    /// When its responses are processed.
    pub submission_mode: SubmissionMode,
    /// Its own time limits.
    pub time_limits: TimeLimitsDescription,
    /// What chooses it for a candidate, when a context variable does.
    pub chosen_by: Option<PartChoice>,
    /// Its sections, inline or by the first reference to a section document
    /// that was given, in document order, each section a section holds
    /// after it.
    pub sections: Vec<SectionStructure>,
}

/// What chooses a test part for a candidate: that the part has one
/// pre-condition, which asks whether a context variable holds its identifier,
/// and besides at most whether that holds any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartChoice {
    /// The variable, of several identifiers.
    pub variable: Identifier,
    /// Whether an attempt that is given no value of the variable is presented
    /// the part: where the variable's default holds the part's identifier.
    pub presented_unchosen: bool,
}

/// A section of a test part, whose place among the sections it is nested
/// in its depth gives: the list is flat, so that no section document
/// chain, however long, is followed or dropped further than the stack
/// reaches.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionStructure {
    /// How many sections hold it: 0 for one its test part holds, and one
    /// more than the section before it of one less for a section that
    /// section holds.
    pub depth: usize,
    /// Its identifier: a section document's own for one met by reference.
    pub identifier: Identifier,
    /// Its title.
    pub title: String,
    /// Whether candidates are to see that it is there.
    pub visible: bool,
    /// Its own time limits.
    pub time_limits: TimeLimitsDescription,
    /// The identifiers of the item references it holds itself, in document
    /// order.
    pub item_references: Vec<Identifier>,
    /// How many of its members its `qti-selection` presents, when it has
    /// one.
    pub presented: Option<i32>,
    /// What a wrong answer to an item it holds itself takes, and no answer.
    pub penalty: Option<Penalty>,
}

/// What a document declares and uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Description {
    /// The kind of document.
    pub kind: DocumentKind,
    /// Its QTI identifier.
    pub identifier: Identifier,
    /// The title the document declares.
    pub title: String,
    /// Its outcome variables, in the order declared.
    pub outcomes: Vec<Outcome>,
    /// Each interaction it uses, once, in order of first use; for a test or
    /// a section document, those of the items its sections refer to.
    pub interactions: Vec<UsedInteraction>,
    /// Its context variables, in order of first declaration; for a test or
    /// a section document, those of the items its sections refer to as
    /// well, after a test's own. A variable declared with another
    /// cardinality or base type elsewhere is listed with each.
    pub context_variables: Vec<ContextVariable>,
    /// Whether its content plays a sound: an `audio`, a `video`, or an
    /// `object` whose media type is of either; for a test or a section
    /// document, whether that of an item its sections refer to does as well.
    /// The shared stimuli of an item are left to their own descriptions, and
    /// what a portable custom interaction plays, its document does not say.
    pub plays_sound: bool,
}

/// Whether the content of `document` plays a sound.
fn plays_sound(document: &impl Walk) -> bool {
    let mut plays = false;
    document.walk(&mut |part| {
        plays |= match part {
            BodyPart::Audio(_) | BodyPart::Video(_) => true,
            BodyPart::Object(object) => ["audio/", "video/"]
                .iter()
                .any(|media| object.mime_type.as_str().starts_with(media)),
            _ => false,
        };
    });
    plays
}

/// What the sections of a test or a section document hold, those of the
/// section documents its section references name included, met in document
/// order with each section document in the place of the first reference to
/// it.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionsDescription {
    /// The sections whose items a CAT engine chooses.
    pub adaptive_sections: Vec<AdaptiveSection>,
    /// The `href` of each item reference whose item was not given, as
    /// written, once for each document that holds it.
    pub unresolved_items: Vec<String>,
    /// The `href` of each section reference whose section document was not
    /// given, as written, once for each document that holds it.
    pub unresolved_sections: Vec<String>,
    /// How many questions the item of each item reference stands for that
    /// does not stand for one, by the identifier of the reference.
    pub questions: BTreeMap<Identifier, usize>,
}

/// An interaction that a document uses, by what tells it from another. It is
/// written as the name of its element, followed for a portable custom
/// interaction by a colon and its type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsedInteraction {
    /// Its kind.
    pub kind: InteractionKind,
    /// The `custom-interaction-type-identifier` of a portable custom
    /// interaction; absent for one of another kind.
    pub custom_type: Option<String>,
}

impl UsedInteraction {
    /// The interaction that `part` is, or `None` for a part that is none.
    fn of(part: BodyPart<'_>) -> Option<Self> {
        let custom_type = match part {
            BodyPart::PortableCustomInteraction(custom) => {
                Some(custom.custom_interaction_type_identifier.clone())
            }
            _ => None,
        };
        part.interaction_kind()
            .map(|kind| Self { kind, custom_type })
    }
}

impl Display for UsedInteraction {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind.token())?;
        match &self.custom_type {
            Some(custom_type) => write!(f, ":{custom_type}"),
            None => Ok(()),
        }
    }
}

/// An outcome variable as declared.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The identifier processing and feedback name the variable by.
    pub identifier: Identifier,
    /// How many values it holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// The least value it normally takes, declared as `normal-minimum`.
    pub minimum: Option<f64>,
    /// The greatest value it normally takes, declared as `normal-maximum`.
    pub maximum: Option<f64>,
    /// The least value that counts as mastered, declared as `mastery-value`
    /// (INT-157).
    pub mastery: Option<f64>,
    /// Who, other than response processing, gives it its value, declared
    /// as `external-scored`.
    pub external_scored: Option<ExternalScored>,
    /// The audiences it is declared for, as `view`.
    pub view: Option<Views>,
    /// What its value means, declared as `interpretation`.
    pub interpretation: Option<String>,
    /// The source value, as written, of each entry of its lookup table that no
    /// number reaches, since an entry before it matches every number that it
    /// matches, and gives another value.
    pub unreached_entries: Vec<String>,
}

impl From<&OutcomeDeclaration> for Outcome {
    fn from(declaration: &OutcomeDeclaration) -> Self {
        Self {
            identifier: declaration.identifier.clone(),
            cardinality: declaration.cardinality,
            base_type: declaration.base_type,
            minimum: declaration
                .normal_minimum
                .as_ref()
                .map(|minimum| *minimum.value()),
            maximum: declaration
                .normal_maximum
                .as_ref()
                .map(|maximum| *maximum.value()),
            mastery: declaration
                .mastery_value
                .as_ref()
                .map(|mastery| *mastery.value()),
            external_scored: declaration.external_scored,
            view: declaration.view.clone(),
            interpretation: declaration.interpretation.clone(),
            unreached_entries: declaration
                .lookup_table
                .as_ref()
                .map_or_default(LookupTable::unreached_entries),
        }
    }
}

/// A context variable as declared.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContextVariable {
    /// Its identifier.
    pub identifier: Identifier,
    /// How many values it holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
}

/// A section whose items a CAT engine chooses.
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveSection {
    /// The identifier branch rules and outcome processing name it by.
    pub identifier: Identifier,
    /// The `href` of its `qti-adaptive-engine-ref`, which names the CAT
    /// engine.
    pub engine: String,
}

impl AssessmentItem {
    /// What the item declares and uses.
    #[must_use]
    pub fn describe(&self) -> Description {
        let mut interactions = Listed::default();
        if let Some(body) = &self.item_body {
            body.visit(|part| interactions.add(UsedInteraction::of(part)));
        }
        let mut context_variables = Listed::default();
        context_variables.add(self.context_declarations.iter().map(variable));
        Description {
            kind: DocumentKind::Item(ItemInTest {
                questions: self.questions(),
                penalty: self.penalty(),
                below_0: self.others_below_0(),
            }),
            identifier: self.identifier.clone(),
            title: self.title.clone(),
            outcomes: outcomes(&self.outcome_declarations),
            interactions: interactions.things,
            context_variables: context_variables.things,
            plays_sound: plays_sound(self),
        }
    }
}

/// What chooses `part` among the variables `declared`, those of its test.
fn chosen_by(part: &TestPart, declared: &[ContextDeclaration]) -> Option<PartChoice> {
    let [condition] = part.controls.pre_conditions.as_slice() else {
        return None;
    };
    let (held, member) = match &condition.expression {
        Expression::Variadic(VariadicOperator::And, asked) => {
            let [Expression::Unary(UnaryOperator::Not, null), member] = asked.as_slice() else {
                return None;
            };
            let Expression::Unary(UnaryOperator::IsNull, held) = &**null else {
                return None;
            };
            let Expression::Variable(held) = &**held else {
                return None;
            };
            (Some(held), member)
        }
        member => (None, member),
    };
    let Expression::Binary(BinaryOperator::Member, asked, _) = member else {
        return None;
    };
    let [Expression::BaseValue(value), Expression::Variable(chosen)] = &**asked else {
        return None;
    };
    let own = Single::Identifier(part.identifier.clone());
    if *value.value() != own || held.is_some_and(|held| held.identifier != chosen.identifier) {
        return None;
    }
    let variable = declared
        .iter()
        .find(|declared| declared.identifier == chosen.identifier)?;
    let default = (variable.default_value.as_ref()).map_or(VariableValue::Null, |default| {
        VariableValue::from_declared(variable.cardinality, &default.values)
    });
    Some(PartChoice {
        variable: variable.identifier.clone(),
        presented_unchosen: default.singles().any(|value| *value == own),
    })
}

impl AssessmentStimulus {
    /// What the shared stimulus declares, its identifier and title, and
    /// whether its content plays a sound.
    #[must_use]
    pub fn describe(&self) -> Description {
        Description {
            kind: DocumentKind::Stimulus,
            identifier: self.identifier.clone(),
            title: self.title.clone(),
            outcomes: Vec::new(),
            interactions: Vec::new(),
            context_variables: Vec::new(),
            plays_sound: plays_sound(self),
        }
    }
}

impl AssessmentSection {
    /// What the section document uses: the interactions and the context
    /// variables of the items whose descriptions `items` gives, the sounds of
    /// these and of its sections, and the sections whose items a CAT engine
    /// chooses, its own included, through the section documents `sections`
    /// gives, as [`AssessmentTest::describe`] describes those of a test,
    /// `None` naming the section document itself.
    #[must_use]
    pub fn describe<'i, 's>(
        &self,
        items: impl Fn(Option<&str>, &str) -> Option<&'i Description>,
        sections: impl Fn(Option<&str>, &str) -> Option<(&'s str, &'s AssessmentSection)>,
    ) -> Description {
        let mut walk = SectionWalk::new(items, sections);
        // A section document's own structure is not described.
        let _ = walk.section(None, self, ItemControl::default());
        Description {
            kind: DocumentKind::Section(walk.described),
            identifier: self.identifier.clone(),
            title: self.title.clone(),
            outcomes: Vec::new(),
            interactions: walk.interactions.things,
            context_variables: walk.context_variables.things,
            plays_sound: walk.plays_sound,
        }
    }
}

impl AssessmentTest {
    /// What the test declares and uses: its outcomes, and through its
    /// sections the interactions and the context variables of the items
    /// whose descriptions `items` gives, the sounds of these and of its own
    /// rubric blocks and feedback, and the sections whose items a CAT engine
    /// chooses. As [`AssessmentTest::read_tree_with_sections`] takes them,
    /// since the library resolves no file, `items` gives the
    /// [`AssessmentItem::describe`] of an item from the name of the section
    /// document that holds its reference, or `None` for the test, and the
    /// `href` of the reference as written, so that a caller holds no item
    /// longer than describing it takes; and `sections` gives a section
    /// document likewise from a `qti-assessment-section-ref`, with a name
    /// that identifies it among those it gives, which the references it
    /// holds are given with. Each document is described once.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, AssessmentSection, AssessmentTest, DocumentKind};
    /// use provatia_qti::InteractionKind;
    ///
    /// let mars = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-response-declaration identifier="RESPONSE" cardinality="single"
    ///           base-type="string"/>
    ///       <qti-item-body>
    ///         <p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p>
    ///       </qti-item-body>
    ///     </qti-assessment-item>"#)?
    /// .describe();
    /// let further = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="CAT" title="Further planets" visible="true">
    ///       <qti-adaptive-selection>
    ///         <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
    ///       </qti-adaptive-selection>
    ///       <qti-assessment-item-ref identifier="I2" href="items/venus.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let test = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"
    ///           normal-maximum="3"/>
    ///       <qti-test-part identifier="P" navigation-mode="nonlinear"
    ///           submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///         </qti-assessment-section>
    ///         <qti-assessment-section-ref identifier="CAT" href="further.xml"/>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#)?;
    /// let description = test.describe(
    ///     |_, href| (href == "items/mars.xml").then_some(&mars),
    ///     |_, href| (href == "further.xml").then_some(("further.xml", &further)),
    /// );
    /// assert_eq!(description.outcomes[0].maximum, Some(3.0));
    /// assert_eq!(description.interactions[0].kind, InteractionKind::TextEntry);
    /// let DocumentKind::Test(sections, structure) = &description.kind else {
    ///     panic!("a test is described")
    /// };
    /// assert_eq!(structure.parts[0].sections.len(), 2);
    /// assert_eq!(sections.adaptive_sections[0].engine, "https://cat.example.org/engine");
    /// assert_eq!(sections.unresolved_items, ["items/venus.xml"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn describe<'i, 's>(
        &self,
        items: impl Fn(Option<&str>, &str) -> Option<&'i Description>,
        sections: impl Fn(Option<&str>, &str) -> Option<(&'s str, &'s AssessmentSection)>,
    ) -> Description {
        let mut walk = SectionWalk::new(items, sections);
        walk.context_variables
            .add(self.context_declarations.iter().map(variable));
        let control = |part: &TestPart| ItemControl::default().within(&part.controls);
        let parts = self
            .test_parts
            .iter()
            .map(|part| PartStructure {
                identifier: part.identifier.clone(),
                title: part.title.clone(),
                navigation_mode: part.navigation_mode,
                submission_mode: part.submission_mode,
                time_limits: TimeLimitsDescription::of(part.controls.time_limits.as_ref()),
                chosen_by: chosen_by(part, &self.context_declarations),
                sections: part
                    .sections
                    .iter()
                    .flat_map(|section| match section {
                        TestPartSection::Section(section) => {
                            walk.section(None, section, control(part))
                        }
                        TestPartSection::SectionRef(section_ref) => walk
                            .section_ref(None, &section_ref.href)
                            .map_or_else(Vec::new, |(name, section)| {
                                walk.section(Some(name), section, control(part))
                            }),
                    })
                    .collect(),
            })
            .collect();
        let structure = TestStructure {
            time_limits: TimeLimitsDescription::of(self.time_limits.as_ref()),
            shows_solutions: walk.shows_solutions,
            penalty: self.penalty(walk.weighs_below_0, &walk.below_0),
            parts,
        };
        let plays_itself = plays_sound(&self.rubric_blocks)
            || plays_sound(&self.test_feedbacks)
            || self
                .test_parts
                .iter()
                .any(|part| plays_sound(&part.rubric_blocks) || plays_sound(&part.test_feedbacks));
        Description {
            kind: DocumentKind::Test(walk.described, structure),
            identifier: self.identifier.clone(),
            title: self.title.clone(),
            outcomes: outcomes(&self.outcome_declarations),
            interactions: walk.interactions.things,
            context_variables: walk.context_variables.things,
            plays_sound: walk.plays_sound || plays_itself,
        }
    }
}

/// The context variable `declaration` declares.
fn variable(declaration: &ContextDeclaration) -> ContextVariable {
    ContextVariable {
        identifier: declaration.identifier.clone(),
        cardinality: declaration.cardinality,
        base_type: declaration.base_type,
    }
}

/// What a description lists, each thing once, in the order first met.
struct Listed<T> {
    things: Vec<T>,
    met: HashSet<T>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Self {
            things: Vec::new(),
            met: HashSet::new(),
        }
    }
}

impl<T: Clone + Eq + Hash> Listed<T> {
    /// Lists each of `things` that is not listed.
    fn add(&mut self, things: impl IntoIterator<Item = T>) {
        for thing in things {
            if self.met.insert(thing.clone()) {
                self.things.push(thing);
            }
        }
    }
}

/// The outcomes `declarations` declare, in order.
fn outcomes(declarations: &[OutcomeDeclaration]) -> Vec<Outcome> {
    declarations.iter().map(Outcome::from).collect()
}

/// The walk of the sections of a document, which follows each item and
/// section reference to the document the caller gives for it.
struct SectionWalk<'s, I, S> {
    items: I,
    sections: S,
    /// Each item reference met, by the name of the section document that
    /// holds it, or `None` for the document described, and its `href`.
    met_items: HashSet<(Option<&'s str>, String)>,
    /// Each section reference met, likewise.
    met_section_refs: HashSet<(Option<&'s str>, String)>,
    /// The name of each section document described: each is described
    /// once, so a section document that refers to itself ends the walk of
    /// that reference.
    met_sections: HashSet<&'s str>,
    interactions: Listed<UsedInteraction>,
    context_variables: Listed<ContextVariable>,
    /// Whether a section or an item met plays a sound.
    plays_sound: bool,
    /// Whether a review shows the solution at an item reference met.
    shows_solutions: bool,
    /// Whether a weight of an item reference met is below 0.
    weighs_below_0: bool,
    /// The names by which outcome processing knows the outcomes beside `SCORE`,
    /// and the responses, that an item met may leave, or give, below 0, by the
    /// identifier of its reference.
    below_0: BTreeMap<String, BTreeSet<String>>,
    described: SectionsDescription,
}

/// The structure of `section`, at `depth`, without the sections it holds.
fn structure_of(section: &AssessmentSection, depth: usize) -> SectionStructure {
    SectionStructure {
        depth,
        identifier: section.identifier.clone(),
        title: section.title.clone(),
        visible: *section.visible.value(),
        time_limits: TimeLimitsDescription::of(section.controls.time_limits.as_ref()),
        item_references: section
            .members
            .iter()
            .filter_map(|member| match member {
                SectionMember::ItemRef(item_ref) => Some(item_ref.identifier.clone()),
                SectionMember::Section(_) | SectionMember::SectionRef(_) => None,
            })
            .collect(),
        presented: match &section.assembly {
            SectionAssembly::Rules {
                selection: Some(selection),
                ..
            } => Some(*selection.select.value()),
            SectionAssembly::Rules { .. } | SectionAssembly::Adaptive(_) => None,
        },
        penalty: None,
    }
}

impl<'i, 's, I, S> SectionWalk<'s, I, S>
where
    I: Fn(Option<&str>, &str) -> Option<&'i Description>,
    S: Fn(Option<&str>, &str) -> Option<(&'s str, &'s AssessmentSection)>,
{
    fn new(items: I, sections: S) -> Self {
        Self {
            items,
            sections,
            met_items: HashSet::new(),
            met_section_refs: HashSet::new(),
            met_sections: HashSet::new(),
            interactions: Listed::default(),
            context_variables: Listed::default(),
            plays_sound: false,
            shows_solutions: false,
            weighs_below_0: false,
            below_0: BTreeMap::new(),
            described: SectionsDescription {
                adaptive_sections: Vec::new(),
                unresolved_items: Vec::new(),
                unresolved_sections: Vec::new(),
                questions: BTreeMap::new(),
            },
        }
    }

    /// Describes `section`, held by the section document named `document`,
    /// or by the document described for `None`, and what its members hold,
    /// returning its structure and that of the sections it holds, in
    /// document order; `control` is in force around it. The sections entered
    /// are kept in a list, since section documents may lead from one to the
    /// next further than the stack reaches.
    fn section<'m>(
        &mut self,
        document: Option<&'s str>,
        section: &'m AssessmentSection,
        control: ItemControl,
    ) -> Vec<SectionStructure>
    where
        's: 'm,
    {
        let mut structure = Vec::new();
        let members = self.enter(section, 0, &mut structure);
        let mut open = vec![(document, control.within(&section.controls), 0, members)];
        loop {
            let depth = open.len();
            // The place of the section among those of `structure`.
            let Some((document, control, place, members)) = open.last_mut() else {
                break;
            };
            let (document, control, place) = (*document, *control, *place);
            let next = structure.len();
            match members.next() {
                None => {
                    open.pop();
                }
                Some(SectionMember::ItemRef(item_ref)) => {
                    let control = control.within(&item_ref.controls);
                    self.shows_solutions |= control.allow_review && control.show_solution;
                    let mut weights = item_ref.weights.iter();
                    self.weighs_below_0 |= weights.any(|weight| *weight.value.value() < 0.0);
                    let penalty = self.item_ref(document, item_ref);
                    let section = &mut structure[place];
                    section.penalty = Penalty::of_either(section.penalty, penalty);
                }
                Some(SectionMember::Section(section)) => {
                    let members = self.enter(section, depth, &mut structure);
                    open.push((document, control.within(&section.controls), next, members));
                }
                Some(SectionMember::SectionRef(section_ref)) => {
                    let named = self.section_ref(document, &section_ref.href);
                    if let Some((name, section)) = named {
                        let members = self.enter(section, depth, &mut structure);
                        let control = control.within(&section.controls);
                        open.push((Some(name), control, next, members));
                    }
                }
            }
        }
        structure
    }

    /// The members of `section`, whose CAT engine and whose sounds are
    /// described where it has any, and whose structure at `depth` is added to
    /// `structure`.
    fn enter<'m>(
        &mut self,
        section: &'m AssessmentSection,
        depth: usize,
        structure: &mut Vec<SectionStructure>,
    ) -> Iter<'m, SectionMember> {
        if let SectionAssembly::Adaptive(adaptive) = &section.assembly {
            self.described.adaptive_sections.push(AdaptiveSection {
                identifier: section.identifier.clone(),
                engine: adaptive.adaptive_engine_ref.href.clone(),
            });
        }
        self.plays_sound |= plays_sound(&section.rubric_blocks);
        structure.push(structure_of(section, depth));
        section.members.iter()
    }

    /// Adds the interactions, the context variables, and the sounds of the
    /// item that `item_ref` of `document` names, unless a reference to it was
    /// met, and its questions where it does not stand for one. Returns what a
    /// wrong answer to it costs.
    fn item_ref(
        &mut self,
        document: Option<&'s str>,
        item_ref: &AssessmentItemRef,
    ) -> Option<Penalty> {
        let href = item_ref.href.as_str();
        let item = (self.items)(document, href);
        let mut penalty = Some(Penalty::UNREAD);
        if let Some(DocumentKind::Item(of)) = item.map(|item| &item.kind) {
            penalty = of.penalty;
            if !of.below_0.is_empty() {
                let mapped = item_ref.mapped_outcomes();
                let own = of.below_0.iter().filter(|own| !mapped.contains_key(own));
                let given = (mapped.iter())
                    .filter(|(_, outcome)| of.below_0.contains(outcome))
                    .map(|(name, _)| *name);
                let names = own.chain(given).map(|name| name.as_str().to_owned());
                let reference = item_ref.identifier.as_str().to_owned();
                self.below_0.entry(reference).or_default().extend(names);
            }
            if of.questions != 1 {
                let questions_of = &mut self.described.questions;
                questions_of.insert(item_ref.identifier.clone(), of.questions);
            }
        }
        if !self.met_items.insert((document, href.to_owned())) {
            return penalty;
        }
        match item {
            Some(item) => {
                self.interactions.add(item.interactions.iter().cloned());
                self.context_variables
                    .add(item.context_variables.iter().cloned());
                self.plays_sound |= item.plays_sound;
            }
            None => self.described.unresolved_items.push(href.to_owned()),
        }
        penalty
    }

    /// The section document that the reference `href` of `document` names,
    /// with its name, unless a reference to it was met; one not given is
    /// reported once for each document that refers to it.
    fn section_ref(
        &mut self,
        document: Option<&'s str>,
        href: &str,
    ) -> Option<(&'s str, &'s AssessmentSection)> {
        if !self.met_section_refs.insert((document, href.to_owned())) {
            return None;
        }
        let named = (self.sections)(document, href);
        if named.is_none() {
            self.described.unresolved_sections.push(href.to_owned());
        }
        named.filter(|(name, _)| self.met_sections.insert(name))
    }
}
