//! What this runtime runs: items whose interactions it validates, scored by
//! their own rules, a standard response processing template, or the rules
//! of a template's document, the tests whose structure it runs, and the
//! outcome processing it executes. The content of an item or a test is
//! built only for what it runs.

use provatia_qti::Identifier;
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
    /// not standard, and whose document has not taken its place.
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
/// does not run: an adaptive section in another section, a selection or an
/// ordering by a vendor's algorithm, a test expression or an outcome rule it
/// would not run in an item, an outcome rule included from another document,
/// or an item it does not run. Reading a test with its section documents and
/// items rejects an adaptive section in another, an expression outside
/// outcome processing that only outcome processing runs, and one that names
/// what the test or its items do not declare as it needs.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TestSupportError {
    /// A construct of the test's structure: `qti-adaptive-selection` of a
    /// section in another section, or a `qti-selection` or `qti-ordering` by
    /// a vendor's algorithm
    /// ([`vendor_extensions`](provatia_qti::SectionAssembly::vendor_extensions)).
    #[error("{holder} holds a {element} that this runtime does not run")]
    Construct {
        /// The construct's element.
        element: &'static str,
        /// The identifier of the section that holds it.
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use provatia_qti::{AssessmentItem, AssessmentSection, AssessmentTest};

    use super::*;
    use crate::test_session::{TestContent, TestContentError};

    /// What this runtime does not run of a test whose nonlinear part holds
    /// `section`, with the outcome processing `processing`. Its item is
    /// `I1`, and `POOL` the document of an adaptive section.
    fn support(section: &str, processing: &str) -> Result<(), TestSupportError> {
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:v="urn:example:vendor" identifier="t" title="t">
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">{section}</qti-test-part>
                 {processing}
               </qti-assessment-test>"#
        ))
        .expect("the test reads");
        let pool = AssessmentSection::read(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="POOL" title="p" visible="true">
                 <qti-adaptive-selection>
                   <qti-adaptive-engine-ref identifier="E" href="engine.json"/>
                 </qti-adaptive-selection>
                 <qti-assessment-item-ref identifier="I1" href="i.xml"/>
               </qti-assessment-section>"#,
        )
        .expect("the section reads");
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"/>"#,
        )
        .expect("the item reads");
        let content = TestContent::new(
            test,
            &BTreeMap::from([(pool.identifier.clone(), pool)]),
            BTreeMap::from([(Identifier::from_static("I1"), item)]),
        );
        match content {
            Ok(_) => Ok(()),
            Err(TestContentError::Unsupported(error)) => Err(error),
            Err(failure) => panic!("the content is not built for another reason: {failure:?}"),
        }
    }

    /// A section `S` that holds `members`.
    fn section(members: &str) -> String {
        format!(
            r#"<qti-assessment-section identifier="S" title="s" visible="true">{members}</qti-assessment-section>"#
        )
    }

    /// The failure that names `element` of the section `holder`.
    fn construct(element: &'static str, holder: &'static str) -> TestSupportError {
        TestSupportError::Construct {
            element,
            holder: Identifier::from_static(holder),
        }
    }

    #[test]
    fn an_adaptive_section_document_is_run_only_where_a_test_part_includes_it() {
        let included = r#"<qti-assessment-section-ref identifier="POOL" href="pool.xml"/>"#;
        assert_eq!(support(included, ""), Ok(()));
        assert_eq!(
            support(&section(included), ""),
            Err(construct("qti-adaptive-selection", "POOL"))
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
                r#"<qti-assessment-section identifier="S2" title="s" visible="true">
                     {rule}
                     <qti-assessment-item-ref identifier="I1" href="i.xml"/>
                   </qti-assessment-section>"#
            );
            assert_eq!(
                support(&section(&inner), ""),
                Err(construct(element, "S2")),
                "{rule}"
            );
        }
    }

    #[test]
    fn outcome_processing_is_run_by_the_rules_of_the_test_and_of_qti_alone() {
        let item = section(r#"<qti-assessment-item-ref identifier="I1" href="i.xml"/>"#);
        for (rule, failure) in [
            (
                r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="rules.xml"/>"#,
                TestSupportError::OutcomeRule("xi:include"),
            ),
            (
                r#"<qti-set-outcome-value identifier="SCORE">
                     <qti-custom-operator class="org.example.Total"/>
                   </qti-set-outcome-value>"#,
                TestSupportError::OutcomeProcessing(ItemSupportError::Expression(
                    "qti-custom-operator",
                )),
            ),
        ] {
            let processing = format!("<qti-outcome-processing>{rule}</qti-outcome-processing>");
            assert_eq!(support(&item, &processing), Err(failure), "{rule}");
        }
    }
}
