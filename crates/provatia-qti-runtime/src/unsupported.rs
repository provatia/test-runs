//! What this runtime runs: items whose interactions it validates, scored by
//! their own rules, a standard response processing template, or the rules
//! of a template's document, the tests whose structure it runs, and the
//! outcome processing it executes. The content of an item or a test is
//! built only for what it runs.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentSection, AssessmentSectionRef, AssessmentTest, Identifier, SectionAssembly,
    SectionMember, TestPart, TestPartSection,
};
use thiserror::Error;

use crate::expression::PatternError;

/// Why this runtime does not run an item: it holds a custom interaction, a
/// slider whose step is 0, a drawing whose canvas has no known format, an
/// area in percentages of an image of unknown size, response processing by a
/// template the runtime neither provides nor is given, processing that uses
/// a rule or an expression it does not run, reads `duration` of an item that
/// is not time-dependent, or names what it cannot resolve against the item,
/// or a regular expression it does not compile.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemSupportError {
    /// The first element of the item, in document order, that the runtime
    /// does not run: an interaction other than those whose responses it
    /// validates, the associate, choice, drawing, extended text, gap match,
    /// end-attempt, graphic associate, graphic gap match, graphic order,
    /// hotspot, hottext, inline choice, match, media, order, portable custom,
    /// position object, select point, slider, text entry, and upload
    /// interactions.
    #[error("this runtime does not run {0}")]
    Construct(&'static str),
    /// Two interactions bind this response variable, as the one each is
    /// bound to or as the `string-identifier` of a text interaction, which
    /// reading a document rejects and a model built in code may hold.
    #[error("two interactions of the item bind {0}")]
    SharedBinding(Identifier),
    /// The template the response processing names, by its URI, which is
    /// not a standard template and whose document was not given.
    #[error("this runtime does not run the response processing template {0}")]
    ResponseProcessingTemplate(String),
    /// A rule of the response processing, by the name of its element.
    #[error("response processing holds a {0}, which this runtime does not run")]
    ResponseRule(&'static str),
    /// An expression of the item's template or response processing, or of
    /// another expression of the item, by the name of its element.
    #[error("the item uses the expression {0}, which this runtime does not evaluate")]
    Expression(&'static str),
    /// An expression of the item names this variable, which the item does
    /// not declare as the variable of that kind the expression needs.
    #[error("an expression of the item names {0}, which the item does not declare as it needs")]
    UndeclaredVariable(Identifier),
    /// An expression of the item reads `duration`, which an item that is not
    /// time-dependent must not use, which reading a document rejects and a
    /// model built in code may hold.
    #[error(
        "an expression of the item reads duration, which an item that is not time-dependent must not use"
    )]
    Duration,
    /// The response processing maps this response variable, which declares
    /// no mapping of the kind the expression needs.
    #[error("response processing maps {0}, which declares no such mapping")]
    NoMapping(Identifier),
    /// The response processing looks up a value for this outcome variable,
    /// which declares no lookup table.
    #[error("response processing looks up a value of {0}, which declares no lookup table")]
    NoLookupTable(Identifier),
    /// A value of the lookup table of an outcome variable is not a value of
    /// its base type, which reading a document rejects and a model built in
    /// code may hold.
    #[error(
        "the lookup table of {variable} has the value \"{value}\", which is no value of its base type"
    )]
    LookupValue {
        /// The outcome variable.
        variable: Identifier,
        /// The value, as written.
        value: String,
    },
    /// A key of the mapping of a response variable is not a value of its
    /// base type, which reading a document rejects and a model built in code
    /// may hold.
    #[error("the mapping of {variable} has the key \"{key}\", which is no value of its base type")]
    MapKey {
        /// The response variable.
        variable: Identifier,
        /// The key, as written.
        key: String,
    },
    /// The coordinates of an area other than the default one, as written,
    /// which the runtime does not resolve: a percentage of an image whose
    /// coordinate space is not known, as of an area that no graphic
    /// interaction's image places, which reading a document rejects and a
    /// model built in code may hold, or of an image that declares no width
    /// or height and whose file the runtime is not given; or a coordinate
    /// outside the range of a 32-bit integer or a count of coordinates its
    /// shape does not take, which reading a document rejects and a model
    /// built in code may hold.
    #[error("this runtime does not resolve the coordinates {0}")]
    Coordinates(String),
    /// The slider bound to this response variable has a step of 0, which
    /// moves its control by no amount, which reading a document rejects
    /// and a model built in code may hold.
    #[error("this runtime does not run the slider bound to {0}, whose step is 0")]
    SliderStep(Identifier),
    /// The drawing interaction bound to this response variable has a
    /// canvas whose format nothing names: no `object` or `source` states a
    /// type, and the file of its image is no image a browser shows, or is
    /// not given to the runtime.
    #[error("the format of the canvas of the drawing bound to {0} is not known")]
    CanvasFormat(Identifier),
    /// A regular expression of a pattern mask or a `qti-pattern-match`,
    /// which the runtime does not compile.
    #[error("this runtime does not compile the pattern {pattern}: {error}")]
    Pattern {
        /// The regular expression, as written.
        pattern: String,
        /// Why it is not compiled.
        error: PatternError,
    },
}

/// Why this runtime does not run a test, the first construct found that it
/// does not run: an adaptive section the CAT 1.0 implementation guide, section
/// 2.3, does not allow, a selection or an ordering by a vendor's algorithm, a
/// test expression or an outcome rule it would not run
/// in an item, an outcome rule included from another document, or an item it
/// does not run. Reading a test with its section documents and items rejects
/// an adaptive section placed otherwise, an expression outside outcome
/// processing that only outcome processing runs, and one that names what the
/// test or its items do not declare as it needs, which a model built in code
/// may hold.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TestSupportError {
    /// A construct of the test's structure: `qti-adaptive-selection` of a
    /// section that is not a member of a test part, or that has a member
    /// other than an item reference; or a `qti-selection` or `qti-ordering`
    /// by a vendor's algorithm ([`SectionAssembly::vendor_extensions`]).
    #[error("{holder} holds a {element} that this runtime does not run")]
    Construct {
        /// The construct's element.
        element: &'static str,
        /// The identifier of the test, test part, section, or item reference
        /// that holds it.
        holder: Identifier,
    },
    /// An expression of the test outside outcome processing, such as that
    /// of a template default, that the runtime does not run, as it would
    /// not in an item, or that reads what a test does not declare.
    #[error("an expression of {holder} is not run by this runtime")]
    TestExpression {
        /// The identifier of the item reference, section, or test part that
        /// holds it.
        holder: Identifier,
        /// Why the runtime does not run it.
        #[source]
        error: ItemSupportError,
    },
    /// A rule of outcome processing, by the name of its element.
    #[error("outcome processing holds a {0}, which this runtime does not run")]
    OutcomeRule(&'static str),
    /// A rule or an expression of outcome processing that the runtime does
    /// not run, as it would not in an item, or that names what the test does
    /// not declare.
    #[error("outcome processing is not run by this runtime: {0}")]
    OutcomeProcessing(#[source] ItemSupportError),
    /// An item of the test.
    #[error("item {reference} is not run by this runtime")]
    Item {
        /// The identifier of the item reference.
        reference: Identifier,
        /// Why the runtime does not run the item.
        #[source]
        error: ItemSupportError,
    },
}

/// Checks that this runtime runs the structure of `test`, with the section
/// documents of its section references, by reference identifier: each
/// adaptive section is a member of a test part holding only item
/// references, and no other selects or orders by a vendor's algorithm.
pub(crate) fn check_test(
    test: &AssessmentTest,
    sections: &BTreeMap<Identifier, AssessmentSection>,
) -> Result<(), TestSupportError> {
    match unsupported_construct(test, sections) {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

// Each check below names every field of what it checks, so that a field a
// later model adds is weighed here.

/// The first construct of the structure of `test`, in document order, that
/// this runtime does not run, those of the section documents `sections`
/// gives included. The test's outcome processing is checked when its rules
/// are built.
fn unsupported_construct(
    test: &AssessmentTest,
    sections: &BTreeMap<Identifier, AssessmentSection>,
) -> Option<TestSupportError> {
    let AssessmentTest {
        // Metadata and presentation, which no input reads.
        identifier: _,
        title: _,
        class: _,
        tool_name: _,
        tool_version: _,
        extensions: _,
        stylesheets: _,
        // Read when the session is created and its outcomes processed.
        outcome_declarations: _,
        outcome_processing: _,
        // Read when the content is built, and as the session runs.
        time_limits: _,
        rubric_blocks: _,
        test_feedbacks: _,
        context_declarations: _,
        test_parts,
    } = test;
    test_parts
        .iter()
        .find_map(|part| unsupported_in_part(part, sections))
}

/// The first construct of `part`, in document order, that this runtime does
/// not run.
fn unsupported_in_part(
    part: &TestPart,
    sections: &BTreeMap<Identifier, AssessmentSection>,
) -> Option<TestSupportError> {
    let TestPart {
        // Metadata and presentation, which no input reads.
        identifier: _,
        title: _,
        class: _,
        extensions: _,
        location: _,
        // Read when the content is built and as the session runs.
        navigation_mode: _,
        submission_mode: _,
        controls: _,
        rubric_blocks: _,
        test_feedbacks: _,
        sections: members,
    } = part;
    members.iter().find_map(|member| match member {
        TestPartSection::Section(section) => unsupported_in_section(section, sections, true),
        TestPartSection::SectionRef(section_ref) => {
            unsupported_in_section_ref(section_ref, sections, true)
        }
    })
}

/// The first construct of `section` and what it holds, in document order,
/// that this runtime does not run. It runs no selection and no ordering by a
/// vendor's algorithm. It runs an adaptive section only where
/// `adaptive` holds, for a member of a test part, and only when its members
/// are item references, as the CAT 1.0 implementation guide, section 2.3,
/// restricts one: "An adaptive section must not have nested subsections
/// and cannot be nested in another QTI assessment section".
fn unsupported_in_section(
    section: &AssessmentSection,
    sections: &BTreeMap<Identifier, AssessmentSection>,
    adaptive: bool,
) -> Option<TestSupportError> {
    let AssessmentSection {
        identifier,
        // Metadata and presentation, which no input reads.
        title: _,
        class: _,
        extensions: _,
        location: _,
        // Read when the content is built and its plan assembled.
        required: _,
        fixed: _,
        visible: _,
        keep_together: _,
        controls: _,
        // Read as the session runs.
        rubric_blocks: _,
        assembly,
        members,
    } = section;
    if let Some(extension) = assembly.vendor_extensions().first() {
        return Some(construct(extension.kind.token(), identifier));
    }
    if let SectionAssembly::Adaptive(_) = assembly {
        let pooled = members
            .iter()
            .all(|member| matches!(member, SectionMember::ItemRef(_)));
        if !adaptive || !pooled {
            return Some(construct("qti-adaptive-selection", identifier));
        }
    }
    members
        .iter()
        .find_map(|member| unsupported_in_member(member, sections))
}

/// The first construct of `member`, a member of a section, and of what it
/// holds or stands for, in document order, that this runtime does not run.
fn unsupported_in_member(
    member: &SectionMember,
    sections: &BTreeMap<Identifier, AssessmentSection>,
) -> Option<TestSupportError> {
    match member {
        // The runtime runs every construct of an item reference.
        SectionMember::ItemRef(_) => None,
        SectionMember::Section(inner) => unsupported_in_section(inner, sections, false),
        SectionMember::SectionRef(section_ref) => {
            unsupported_in_section_ref(section_ref, sections, false)
        }
        SectionMember::Include(include) => include
            .fallback_contents()
            .find_map(|member| unsupported_in_member(member, sections)),
    }
}

/// The first construct of the section document `section_ref` includes,
/// which `sections` gives, in document order, that this runtime does not
/// run; building the content finds a reference without its document
/// first. `adaptive` holds where it may be an adaptive section.
fn unsupported_in_section_ref(
    section_ref: &AssessmentSectionRef,
    sections: &BTreeMap<Identifier, AssessmentSection>,
    adaptive: bool,
) -> Option<TestSupportError> {
    let AssessmentSectionRef {
        identifier,
        // Metadata, and the document the caller resolves the section from.
        class: _,
        href: _,
        extensions: _,
        location: _,
    } = section_ref;
    sections
        .get(identifier)
        .and_then(|document| unsupported_in_section(document, sections, adaptive))
}

fn construct(element: &'static str, holder: &Identifier) -> TestSupportError {
    TestSupportError::Construct {
        element,
        holder: holder.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use provatia_qti::{AssessmentItem, AssessmentSection, AssessmentTest};

    use super::*;
    use crate::test_session::{TestContent, TestContentError};

    /// An item that holds nothing.
    fn empty_item() -> AssessmentItem {
        AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"/>"#,
        )
        .expect("the item reads")
    }

    /// The content of `test`, with an empty item for each of its
    /// references.
    fn with_items(test: AssessmentTest) -> Result<TestContent, TestContentError> {
        let items = test
            .item_refs()
            .map(|item_ref| (item_ref.identifier.clone(), empty_item()))
            .collect::<BTreeMap<Identifier, AssessmentItem>>();
        TestContent::new(test, &BTreeMap::new(), items)
    }

    /// The content of a test `t` whose content is `test`, with an item for
    /// each of its references.
    fn content_of_test(test: &str) -> Result<TestContent, TestContentError> {
        with_items(
            AssessmentTest::read(&format!(
                r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">{test}</qti-assessment-test>"#
            ))
            .expect("the test reads"),
        )
    }

    /// A test with one nonlinear part holding `part`, outcome processing
    /// `processing`, and an item for each of its references.
    fn content_of_part(part: &str, processing: &str) -> Result<TestContent, TestContentError> {
        content_of_test(&format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
               <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">{part}</qti-test-part>
               {processing}"#
        ))
    }

    /// A test with one nonlinear part whose section `S` holds `members`,
    /// outcome processing `processing`, and an item for each reference.
    fn content(members: &str, processing: &str) -> Result<TestContent, TestContentError> {
        content_of_part(
            &format!(
                r#"<qti-assessment-section identifier="S" title="s" visible="true">{members}</qti-assessment-section>"#
            ),
            processing,
        )
    }

    /// What the support check found when `content` was built.
    fn support(content: Result<TestContent, TestContentError>) -> Result<(), TestSupportError> {
        match content {
            Ok(_) => Ok(()),
            Err(TestContentError::Unsupported(error)) => Err(error),
            Err(failure) => panic!("the content is not built for another reason: {failure:?}"),
        }
    }

    /// The assembly of an adaptive section, whose engine `engine.json`
    /// describes.
    fn adaptive_assembly() -> SectionAssembly {
        AssessmentSection::read(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="A" title="a" visible="true">
                 <qti-adaptive-selection>
                   <qti-adaptive-engine-ref identifier="E" href="engine.json"/>
                 </qti-adaptive-selection>
                 <qti-assessment-item-ref identifier="I" href="i.xml"/>
               </qti-assessment-section>"#,
        )
        .expect("the section reads")
        .assembly
    }

    /// Makes adaptive the section `identifier` of `section`, or of a
    /// section it holds, as code may build one that reading rejects.
    fn make_adaptive(section: &mut AssessmentSection, identifier: &str) {
        if section.identifier.as_str() == identifier {
            section.assembly = adaptive_assembly();
        }
        for member in &mut section.members {
            if let SectionMember::Section(inner) = member {
                make_adaptive(inner, identifier);
            }
        }
    }

    /// The content of a test whose nonlinear part holds the section `S`,
    /// which holds `members`, with the section `adaptive` made adaptive.
    fn content_with_adaptive(
        members: &str,
        adaptive: &str,
    ) -> Result<TestContent, TestContentError> {
        let mut test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
                 <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
                   <qti-assessment-section identifier="S" title="s" visible="true">{members}</qti-assessment-section>
                 </qti-test-part>
               </qti-assessment-test>"#
        ))
        .expect("the test reads");
        for part in &mut test.test_parts {
            for section in &mut part.sections {
                if let TestPartSection::Section(section) = section {
                    make_adaptive(section, adaptive);
                }
            }
        }
        with_items(test)
    }

    #[test]
    fn an_adaptive_selection_is_run_only_in_a_section_of_item_references_its_test_part_holds() {
        let pooled = r#"<qti-adaptive-selection>
                          <qti-adaptive-engine-ref identifier="E" href="engine.json"/>
                        </qti-adaptive-selection>
                        <qti-assessment-item-ref identifier="I1" href="i.xml"/>"#;
        assert_eq!(
            support(content(pooled, "")),
            Ok(()),
            "in a nonlinear test part"
        );
        let inner = r#"<qti-assessment-section identifier="S2" title="s" visible="true">
                         <qti-assessment-item-ref identifier="I1" href="i.xml"/>
                       </qti-assessment-section>"#;
        for adaptive in ["S", "S2"] {
            assert_eq!(
                support(content_with_adaptive(inner, adaptive)),
                Err(construct(
                    "qti-adaptive-selection",
                    &Identifier::from_static(adaptive)
                )),
                "{adaptive}"
            );
        }
    }

    #[test]
    fn a_construct_of_a_section_document_is_not_run() {
        let test = AssessmentTest::read(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
                 <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
                   <qti-assessment-section-ref identifier="M" href="moons.xml"/>
                 </qti-test-part>
               </qti-assessment-test>"#,
        )
        .expect("the test reads");
        let mut moons = AssessmentSection::read(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="M" title="Moons" visible="true">
                 <qti-assessment-section identifier="M2" title="Inner moons" visible="true">
                   <qti-assessment-item-ref identifier="I1" href="i.xml"/>
                 </qti-assessment-section>
               </qti-assessment-section>"#,
        )
        .expect("the section reads");
        make_adaptive(&mut moons, "M");
        let content = TestContent::new(
            test,
            &BTreeMap::from([(Identifier::from_static("M"), moons)]),
            BTreeMap::from([(Identifier::from_static("I1"), empty_item())]),
        );
        assert_eq!(
            support(content),
            Err(construct(
                "qti-adaptive-selection",
                &Identifier::from_static("M")
            ))
        );
    }

    /// qti/test-processing#Ordering by a vendor's algorithm
    #[test]
    fn a_selection_or_an_ordering_by_a_vendors_algorithm_is_not_run() {
        for (rule, element) in [
            (
                r#"<qti-selection select="1" v:strategy="balanced"/>"#,
                "qti-selection",
            ),
            (
                r#"<qti-ordering shuffle="true"><v:by-topic/></qti-ordering>"#,
                "qti-ordering",
            ),
        ] {
            let inner = format!(
                r#"<qti-assessment-section xmlns:v="urn:example:vendor" identifier="S2" title="s" visible="true">
                     {rule}
                     <qti-assessment-item-ref identifier="I1" href="i.xml"/>
                   </qti-assessment-section>"#
            );
            assert_eq!(
                support(content(&inner, "")),
                Err(construct(element, &Identifier::from_static("S2"))),
                "{rule}"
            );
        }
    }

    #[test]
    fn included_outcome_rules_are_not_run() {
        let included = content(
            r#"<qti-assessment-item-ref identifier="I1" href="i.xml"/>"#,
            r#"<qti-outcome-processing>
                 <xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="rules.xml"/>
               </qti-outcome-processing>"#,
        );
        assert_eq!(
            support(included),
            Err(TestSupportError::OutcomeRule("xi:include"))
        );
    }

    #[test]
    fn outcome_processing_with_a_vendors_operator_is_not_run() {
        let vendor = content(
            r#"<qti-assessment-item-ref identifier="I1" href="i.xml"/>"#,
            r#"<qti-outcome-processing>
                 <qti-set-outcome-value identifier="SCORE">
                   <qti-custom-operator class="org.example.Total"/>
                 </qti-set-outcome-value>
               </qti-outcome-processing>"#,
        );
        assert_eq!(
            support(vendor),
            Err(TestSupportError::OutcomeProcessing(
                ItemSupportError::Expression("qti-custom-operator")
            ))
        );
    }
}
