//! Assessment tests: their test parts, sections, and item references, how
//! each section's members are chosen and delivered, and the feedback a test
//! shows.

mod assembly;
mod controls;
mod feedback;
mod item_ref;
mod item_variable;
mod section;
mod walk;

pub use assembly::{AdaptiveRef, AdaptiveSelection, Ordering, SectionAssembly, Selection};
pub use controls::{BranchRule, Controls, ItemSessionControl, PreCondition, TimeLimits};
pub use feedback::{TestFeedback, TestFeedbackAccess};
pub use item_ref::{AssessmentItemRef, TemplateDefault, VariableMapping, Weight};
pub use item_variable::ItemVariableName;
pub use section::{AssessmentSection, AssessmentSectionRef, SectionMember};

pub(crate) use walk::Member;

use std::collections::HashSet;

use crate::content::TestRubricBlock;
use crate::diagnostics::{DocumentError, Location};
use crate::processing::OutcomeProcessing;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, qti_enumeration};
use crate::stylesheet::Stylesheet;
use crate::validate::DeclaredVariables;
use crate::variables::{ContextDeclaration, OutcomeDeclaration};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{self, Element, QTI};

qti_enumeration! {
    /// How a candidate moves through the items of a test part.
    NavigationMode {
        /// In order, without returning to an earlier item.
        Linear = "linear",
        /// To any item of the part, in any order.
        Nonlinear = "nonlinear",
    }
}

qti_enumeration! {
    /// When the responses of a test part's items are processed.
    SubmissionMode {
        /// Each item's responses, when that item is submitted.
        Individual = "individual",
        /// All of them when the part ends.
        Simultaneous = "simultaneous",
    }
}

/// A `qti-assessment-test`: a test, made of test parts, with its outcomes and
/// how they are computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentTest {
    /// The test's identifier.
    pub identifier: Identifier,
    /// The title shown to the candidate.
    pub title: String,
    /// Its classes, as written.
    pub class: Option<String>,
    /// The tool that wrote it.
    pub tool_name: Option<String>,
    /// The version of that tool.
    pub tool_version: Option<String>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The variables whose values the delivery context gives.
    pub context_declarations: Vec<ContextDeclaration>,
    /// The test's outcome variables.
    pub outcome_declarations: Vec<OutcomeDeclaration>,
    /// The time the candidate is allowed for the whole test.
    pub time_limits: Option<TimeLimits>,
    /// The stylesheets that apply to the test's rubric blocks and feedback.
    pub stylesheets: Vec<Stylesheet>,
    /// The rubric blocks shown with it, each to the views it names.
    pub rubric_blocks: Vec<TestRubricBlock>,
    /// Its test parts, in order.
    pub test_parts: Vec<TestPart>,
    /// How its outcomes are computed.
    pub outcome_processing: Option<OutcomeProcessing>,
    /// The feedback its outcomes control.
    pub test_feedbacks: Vec<TestFeedback>,
}

impl AssessmentTest {
    /// Reads a test document, rejecting it with every violation found.
    ///
    /// ```
    /// use provatia_qti::{AssessmentTest, TestPartSection};
    ///
    /// // The test of `doc/planets-test.xml`: one part holding the section S,
    /// // which holds I1, the section S2 with I2, and I3.
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let test = AssessmentTest::read(text)?;
    /// assert_eq!(test.identifier.as_str(), "planets");
    /// let TestPartSection::Section(section) = &test.test_parts[0].sections[0] else {
    ///     panic!("the part holds the section S")
    /// };
    /// assert_eq!(section.members.len(), 3);
    ///
    /// let rejected = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets"/>"#).expect_err("the test has no test part");
    /// assert_eq!(
    ///     rejected.to_string(),
    ///     "2:5: qti-assessment-test needs at least one qti-test-part"
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 binding.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        Self::read_tree_with_sections(&xml::parse(text)?, |_, _| None)
    }

    /// Reads a test from the tree of its document, which may have changed
    /// since it was parsed, as [`AssessmentTest::read`] reads its text, with
    /// the section documents its `qti-assessment-section-ref`s include, which
    /// `sections` gives for each reference from the name of the section
    /// document that holds it, or `None` for the test, and its `href` as
    /// written: the document, with a name that identifies it among those
    /// `sections` gives, by which a document that includes itself or is
    /// included twice is found and diagnostics name it. A branch rule may
    /// target a reference, or the section its document holds, but nothing
    /// inside that section, and reading with the documents rejects a rule that
    /// does; it also checks the sections and variables of the documents that
    /// outcome processing names. A reference whose document `sections` does
    /// not give is read as [`AssessmentTest::read`] reads it. Each diagnostic
    /// is at the position the tree gives the node it concerns.
    ///
    /// ```
    /// use provatia_qti::{AssessmentSection, AssessmentTest, xml};
    ///
    /// let moons = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-assessment-item-ref identifier="phobos" href="items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let test = xml::parse(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="mars" href="items/mars.xml">
    ///             <qti-branch-rule target="phobos"><qti-base-value base-type="boolean">true</qti-base-value></qti-branch-rule>
    ///           </qti-assessment-item-ref>
    ///           <qti-assessment-section-ref identifier="M" href="moons.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#)?;
    /// let sections = |_: Option<&str>, href: &str| (href == "moons.xml").then_some(("moons.xml", &moons));
    /// let error = AssessmentTest::read_tree_with_sections(&test, sections)
    ///     .expect_err("the rule targets an item reference inside the referenced section");
    /// assert_eq!(error.diagnostics()[0].position().to_string(), "7:13");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree_with_sections<'s>(
        root: &Element,
        sections: impl Fn(Option<&str>, &str) -> Option<(&'s str, &'s AssessmentSection)>,
    ) -> Result<Self, DocumentError> {
        Self::read_tree_with_documents(root, sections, |_, _| None)
    }

    /// Reads a test from the tree of its document, as
    /// [`AssessmentTest::read_tree_with_sections`] reads it, with the
    /// variables of the items its item references, and those of its section
    /// documents, name: `items` gives those of the item an `href` names,
    /// given the name of the section document that holds the reference, or
    /// `None` for the test. Reading then checks what the test reads of each
    /// item it is given: the item variables its expressions name, which the
    /// item declares, as each expression needs them, and the template
    /// variables its template defaults set.
    ///
    /// ```
    /// use provatia_qti::{AssessmentItem, AssessmentTest, DeclaredVariables, xml};
    ///
    /// let mars = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///       <qti-item-body><p>Mars</p></qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let mars = DeclaredVariables::of(&mars);
    /// let root = xml::parse(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="mars.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///       <qti-outcome-processing>
    ///         <qti-set-outcome-value identifier="TOTAL">
    ///           <qti-variable identifier="I1.GRADE"/>
    ///         </qti-set-outcome-value>
    ///       </qti-outcome-processing>
    ///     </qti-assessment-test>"#)?;
    /// let error = AssessmentTest::read_tree_with_documents(&root, |_, _| None, |_, href| {
    ///     (href == "mars.xml").then_some(&mars)
    /// })
    /// .expect_err("the item does not declare GRADE");
    /// assert_eq!(
    ///     error.to_string(),
    ///     "12:11: qti-variable names I1.GRADE, which item I1 does not declare"
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree_with_documents<'s>(
        root: &Element,
        sections: impl Fn(Option<&str>, &str) -> Option<(&'s str, &'s AssessmentSection)>,
        items: impl Fn(Option<&str>, &str) -> Option<&'s DeclaredVariables>,
    ) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-assessment-test",
            Self::read_element,
            |reporter, test, root| {
                crate::validate::test(
                    reporter,
                    test,
                    root,
                    &|referrer, href| sections(referrer, href),
                    &|referrer, href| items(referrer, href),
                );
            },
        )
    }

    /// Writes the test as a document. Written from a model that
    /// [`AssessmentTest::read`] returned, the document validates against the
    /// QTI 3.0.1 XSD and reads back to an equal model; a model built or
    /// changed in code is written as it is, unchecked.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }

    /// The item references of the test's inline sections, in document
    /// order, those in the fallbacks of inclusions included, since reading
    /// takes a fallback for the content it stands in for. Those of a section
    /// document that a `qti-assessment-section-ref` names are in that
    /// document.
    pub fn item_refs(&self) -> impl Iterator<Item = &AssessmentItemRef> {
        self.inline_sections()
            .flat_map(AssessmentSection::item_refs)
    }

    /// The section references of the test's parts and of the sections they
    /// define inline, in document order, those in the fallbacks of
    /// inclusions included. Those of a section document that a reference
    /// names are in that document, whose [`AssessmentSection::section_refs`]
    /// gives them.
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    ///
    /// let test = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///           <qti-assessment-section-ref identifier="M" href="sections/moons.xml"/>
    ///         </qti-assessment-section>
    ///         <qti-assessment-section-ref identifier="R" href="sections/rings.xml"/>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#)?;
    /// let hrefs: Vec<&str> = test
    ///     .section_refs()
    ///     .iter()
    ///     .map(|section_ref| section_ref.href.as_str())
    ///     .collect();
    /// assert_eq!(hrefs, ["sections/moons.xml", "sections/rings.xml"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn section_refs(&self) -> Vec<&AssessmentSectionRef> {
        let mut section_refs = Vec::new();
        for section in self.part_sections() {
            match section {
                TestPartSection::Section(section) => section_refs.extend(section.section_refs()),
                TestPartSection::SectionRef(section_ref) => section_refs.push(section_ref),
            }
        }
        section_refs
    }

    /// The rubric blocks that apply at the item reference `reference`: the
    /// test's, then those of the test part that holds it, then those of each
    /// section that holds it, outermost first; empty when no section holds
    /// it. `resolve` gives the section document a `qti-assessment-section-ref`
    /// names, with a key of the caller's for it, from the key of the
    /// document holding the reference (`None` for the test); a reference it
    /// gives no document for holds nothing. Each block is kept whatever views
    /// it names. Each document is searched once, so one that includes itself,
    /// which only reading the test with its section documents rejects, ends
    /// the search.
    ///
    /// ```
    /// use provatia_qti::{AssessmentSection, AssessmentTest, Identifier};
    ///
    /// let test = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-rubric-block view="candidate">
    ///             <qti-content-body><p>Answer every question.</p></qti-content-body>
    ///           </qti-rubric-block>
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///           <qti-assessment-section-ref identifier="M" href="sections/moons.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#)?;
    /// let moons = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-rubric-block view="candidate">
    ///         <qti-content-body><p>Mars has two moons.</p></qti-content-body>
    ///       </qti-rubric-block>
    ///       <qti-assessment-item-ref identifier="I2" href="../items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let path = String::from("sections/moons.xml");
    /// let blocks = test.rubric_blocks_at(&Identifier::from_static("I2"), |_, section_ref| {
    ///     (section_ref.href == path).then_some((&path, &moons))
    /// });
    /// let documents: Vec<_> = blocks.iter().map(|held| held.document).collect();
    /// assert_eq!(documents, [None, Some(&path)]);
    /// let unresolved = |_: Option<&String>, _: &_| None;
    /// assert_eq!(test.rubric_blocks_at(&Identifier::from_static("I1"), unresolved).len(), 1);
    /// assert!(test.rubric_blocks_at(&Identifier::from_static("I2"), unresolved).is_empty());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn rubric_blocks_at<'a, D>(
        &'a self,
        reference: &Identifier,
        mut resolve: impl FnMut(
            Option<&'a D>,
            &'a AssessmentSectionRef,
        ) -> Option<(&'a D, &'a AssessmentSection)>,
    ) -> Vec<HeldRubricBlock<'a, D>> {
        let mut searched = HashSet::new();
        for part in &self.test_parts {
            let holding = part.sections.iter().find_map(|section| match section {
                TestPartSection::Section(section) => {
                    section.sections_holding(None, reference, &mut resolve, &mut searched)
                }
                TestPartSection::SectionRef(section_ref) => {
                    section_ref.sections_holding(None, reference, &mut resolve, &mut searched)
                }
            });
            if let Some(sections) = holding {
                let of_test = self
                    .rubric_blocks
                    .iter()
                    .chain(&part.rubric_blocks)
                    .map(|block| HeldRubricBlock {
                        block,
                        document: None,
                    });
                let of_sections = sections.into_iter().flat_map(|(document, section)| {
                    section
                        .rubric_blocks
                        .iter()
                        .map(move |block| HeldRubricBlock { block, document })
                });
                return of_test.chain(of_sections).collect();
            }
        }
        Vec::new()
    }

    /// The declaration of the test's outcome variable `identifier`.
    ///
    /// ```
    /// use provatia_qti::{AssessmentTest, Cardinality, Identifier};
    ///
    /// let test = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#)?;
    /// let score = test.outcome_declaration(&Identifier::from_static("SCORE"));
    /// assert_eq!(score.map(|declaration| declaration.cardinality), Some(Cardinality::Single));
    /// assert!(test.outcome_declaration(&Identifier::from_static("PASSED")).is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn outcome_declaration(&self, identifier: &Identifier) -> Option<&OutcomeDeclaration> {
        self.outcome_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    /// The declaration of the test's context variable `identifier`, as
    /// [`AssessmentTest::outcome_declaration`] gives that of an outcome.
    #[must_use]
    pub fn context_declaration(&self, identifier: &Identifier) -> Option<&ContextDeclaration> {
        self.context_declarations
            .iter()
            .find(|declaration| &declaration.identifier == identifier)
    }

    pub(crate) fn read_element(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.title(reporter);
        let class = attributes.optional(reporter, "class");
        let tool_name = attributes.optional(reporter, "tool-name");
        let tool_version = attributes.optional(reporter, "tool-version");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let context_declarations = children.each(
            reporter,
            "qti-context-declaration",
            ContextDeclaration::read,
        );
        let outcome_declarations = children.each(
            reporter,
            "qti-outcome-declaration",
            OutcomeDeclaration::read,
        );
        let time_limits = children.read_optional(reporter, "qti-time-limits", TimeLimits::read);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let rubric_blocks = children.each(reporter, "qti-rubric-block", TestRubricBlock::read);
        let test_parts = children.at_least_one(reporter, "qti-test-part", TestPart::read);
        let outcome_processing =
            children.read_optional(reporter, "qti-outcome-processing", OutcomeProcessing::read);
        let test_feedbacks = children.each(reporter, "qti-test-feedback", TestFeedback::read);
        children.finish(reporter);
        Ok(Self {
            identifier: identifier?,
            title: title?,
            class: class?,
            tool_name: tool_name?,
            tool_version: tool_version?,
            extensions,
            context_declarations: context_declarations?,
            outcome_declarations: outcome_declarations?,
            time_limits: time_limits?,
            stylesheets: stylesheets?,
            rubric_blocks: rubric_blocks?,
            test_parts: test_parts?,
            outcome_processing: outcome_processing?,
            test_feedbacks: test_feedbacks?,
        })
    }
}

impl WriteXml for AssessmentTest {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("title", &self.title)
            .with_optional("class", self.class.as_ref())
            .with_optional("tool-name", self.tool_name.as_ref())
            .with_optional("tool-version", self.tool_version.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-assessment-test", attributes, |writer| {
            write::each(writer, &self.context_declarations);
            write::each(writer, &self.outcome_declarations);
            if let Some(time_limits) = &self.time_limits {
                time_limits.write(writer);
            }
            write::each(writer, &self.stylesheets);
            write::each(writer, &self.rubric_blocks);
            write::each(writer, &self.test_parts);
            if let Some(outcome_processing) = &self.outcome_processing {
                outcome_processing.write(writer);
            }
            write::each(writer, &self.test_feedbacks);
        });
    }
}

/// A `qti-test-part`: sections delivered under one navigation mode and one
/// submission mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPart {
    /// The identifier branch rules and outcome processing name the part by.
    pub identifier: Identifier,
    /// The title shown to the candidate, if any.
    pub title: Option<String>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// How a candidate moves through its items.
    pub navigation_mode: NavigationMode,
    /// When its items' responses are processed.
    pub submission_mode: SubmissionMode,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// How its items are delivered: whether the part is presented, where
    /// the test goes after it, and the constraints and time of the whole part.
    pub controls: Controls,
    /// The rubric blocks shown with it, each to the views it names.
    pub rubric_blocks: Vec<TestRubricBlock>,
    /// Its sections, inline or by reference, in order.
    pub sections: Vec<TestPartSection>,
    /// The feedback the test's outcomes control for this part.
    pub test_feedbacks: Vec<TestFeedback>,
    /// Where the part was read from.
    pub location: Location,
}

impl TestPart {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.optional(reporter, "title");
        let class = attributes.optional(reporter, "class");
        let navigation_mode = attributes.required(reporter, "navigation-mode");
        let submission_mode = attributes.required(reporter, "submission-mode");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let controls = Controls::read(reporter, &mut children);
        let rubric_blocks = children.each(reporter, "qti-rubric-block", TestRubricBlock::read);
        let mut sections = Vec::new();
        while let Some(child) = children.next_if(|name| {
            matches!(
                read::qti_local(name),
                Some("qti-assessment-section" | "qti-assessment-section-ref")
            )
        }) {
            sections.push(
                if read::qti_local(&child.name) == Some("qti-assessment-section") {
                    AssessmentSection::read_element(reporter, child)
                        .map(|section| TestPartSection::Section(Box::new(section)))
                } else {
                    AssessmentSectionRef::read(reporter, child).map(TestPartSection::SectionRef)
                },
            );
        }
        let sections = if sections.is_empty() {
            reporter.reject(
                element.position,
                "qti-test-part needs at least one qti-assessment-section or \
                 qti-assessment-section-ref",
            )
        } else {
            read::all(sections)
        };
        let test_feedbacks = children.each(reporter, "qti-test-feedback", TestFeedback::read);
        children.finish(reporter);
        Ok(Self {
            identifier: identifier?,
            title: title?,
            class: class?,
            navigation_mode: navigation_mode?,
            submission_mode: submission_mode?,
            extensions,
            controls: controls?,
            rubric_blocks: rubric_blocks?,
            sections: sections?,
            test_feedbacks: test_feedbacks?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TestPart {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("title", self.title.as_ref())
            .with_optional("class", self.class.as_ref())
            .with("navigation-mode", &self.navigation_mode)
            .with("submission-mode", &self.submission_mode)
            .with_extensions(&self.extensions);
        writer.elements("qti-test-part", attributes, |writer| {
            self.controls.write(writer);
            write::each(writer, &self.rubric_blocks);
            write::each(writer, &self.sections);
            write::each(writer, &self.test_feedbacks);
        });
    }
}

/// A rubric block of a test, a test part, or a section, with the section
/// document that holds it, by the key of [`AssessmentTest::rubric_blocks_at`]'s
/// resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldRubricBlock<'a, D> {
    /// The rubric block.
    pub block: &'a TestRubricBlock,
    /// The key of the section document that holds it; `None` for the test.
    pub document: Option<&'a D>,
}

/// A section of a test part: defined inline, or by reference to a section
/// document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPartSection {
    /// A section defined inline.
    Section(Box<AssessmentSection>),
    /// A reference to a section document.
    SectionRef(AssessmentSectionRef),
}

impl WriteXml for TestPartSection {
    fn write(&self, writer: &mut Writer) {
        match self {
            TestPartSection::Section(section) => section.write(writer),
            TestPartSection::SectionRef(section_ref) => section_ref.write(writer),
        }
    }
}
