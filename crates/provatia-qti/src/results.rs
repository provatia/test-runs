//! The documents of QTI Results Reporting 3.0, `assessmentResult`: what one
//! candidate's attempt came to, for a system that knows QTI. The library
//! writes them and reads none.
//!
//! A document says what the candidate answered and scored. The comments, the
//! correct responses, and the access needs that the XSD also admits have no
//! place in the model, so that no caller sends them by mistake.
//!
//! ```
//! use provatia_qti::results::{
//!     AssessmentResult, OutcomeVariable, SessionIdentifier, TestResult, Variable,
//! };
//! use provatia_qti::{BaseType, Cardinality, Identifier, Single, VariableValue};
//!
//! let score = OutcomeVariable {
//!     variable: Variable {
//!         identifier: Identifier::from_static("SCORE"),
//!         cardinality: Cardinality::Single,
//!         base_type: Some(BaseType::Float),
//!         value: VariableValue::Single(Single::Float(47.0)),
//!     },
//!     views: None,
//!     interpretation: None,
//!     normal_maximum: Some(60.0),
//! };
//! let result = AssessmentResult {
//!     sourced_id: Some(Identifier::from_static("candidate-7")),
//!     sessions: vec![SessionIdentifier {
//!         source_id: "https://assessment.example.org".to_owned(),
//!         identifier: Identifier::from_static("attempt-12"),
//!     }],
//!     test: Some(TestResult {
//!         identifier: Identifier::from_static("algebra-1"),
//!         datestamp: "2026-12-05T09:02:11Z".to_owned(),
//!         outcomes: vec![score],
//!     }),
//!     items: Vec::new(),
//! };
//! let document = result.to_xml();
//! assert!(document.contains(r#"<testResult identifier="algebra-1""#));
//! assert!(document.contains(r#"baseType="float" normalMaximum="60">"#));
//! assert!(document.contains("<value>47</value>"));
//! ```

use crate::content_inspection::Views;
use crate::simple_types::{Canonical, Identifier};
use crate::variable_value::VariableValue;
use crate::variables::{BaseType, Cardinality};
use crate::write::{WriteXml, Writer, WrittenAttributes};
use crate::xml::replace_inadmissible;

/// The namespace of Results Reporting 3.0, that of
/// `imsqti_resultv3p0_v1p0.xsd`.
const RESULTS: &str = "http://www.imsglobal.org/xsd/imsqti_result_v3p0";

/// The location of the XSD, written on the root element.
const SCHEMA_LOCATION: &str = "http://www.imsglobal.org/xsd/imsqti_result_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_resultv3p0_v1p0.xsd";

/// An `assessmentResult`: the result of one candidate's attempt.
#[derive(Debug, Clone, PartialEq)]
pub struct AssessmentResult {
    /// The candidate, as `sourcedId` of the `context`.
    pub sourced_id: Option<Identifier>,
    /// The names of the attempt, each by the system that gave it.
    pub sessions: Vec<SessionIdentifier>,
    /// The result of the test.
    pub test: Option<TestResult>,
    /// The result of each item, in the order presented.
    pub items: Vec<ItemResult>,
}

/// A `sessionIdentifier`: what a system calls the attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIdentifier {
    /// The system, a URI.
    pub source_id: String,
    /// Its name for the attempt.
    pub identifier: Identifier,
}

/// A `testResult`: the outcomes of the test.
#[derive(Debug, Clone, PartialEq)]
pub struct TestResult {
    /// The identifier of the test.
    pub identifier: Identifier,
    /// When the result was as it is given, an RFC 3339 date-time.
    pub datestamp: String,
    /// The outcome variables of the test.
    pub outcomes: Vec<OutcomeVariable>,
}

/// An `itemResult`: what the candidate answered to one item, and its
/// outcomes.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemResult {
    /// The identifier of the item in the test.
    pub identifier: Identifier,
    /// Its place among the items presented, from 1.
    pub sequence_index: Option<usize>,
    /// When the result was as it is given, an RFC 3339 date-time.
    pub datestamp: String,
    /// What the result still waits for.
    pub session_status: SessionStatus,
    /// The response variables, the built-in `numAttempts` and `duration`
    /// among them, which QTI counts as such (QTI 3.0.1 information model,
    /// section 2.2.2.2).
    pub responses: Vec<Variable>,
    /// The template variables.
    pub templates: Vec<Variable>,
    /// The outcome variables, the built-in `completionStatus` among them.
    pub outcomes: Vec<OutcomeVariable>,
}

crate::enumeration! {
    /// What the result of an item still waits for, as `sessionStatus`.
    pub SessionStatus {
        /// `initial`: the first response.
        Initial = "initial",
        /// `pendingSubmission`: the candidate, who may still answer.
        PendingSubmission = "pendingSubmission",
        /// `pendingResponseProcessing`: response processing.
        PendingResponseProcessing = "pendingResponseProcessing",
        /// `pendingExternalScoring`: a person or a program that scores it.
        PendingExternalScoring = "pendingExternalScoring",
        /// `final`: nothing.
        Final = "final",
    }
}

/// A variable and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    /// The identifier of the variable.
    pub identifier: Identifier,
    /// How many values it holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// Its value. A file is written as its reference, and a character that
    /// XML does not admit as U+FFFD.
    pub value: VariableValue,
}

/// An outcome variable, with what its declaration says of its value.
#[derive(Debug, Clone, PartialEq)]
pub struct OutcomeVariable {
    /// The variable.
    pub variable: Variable,
    /// The audiences it is declared for.
    pub views: Option<Views>,
    /// What its value means.
    pub interpretation: Option<String>,
    /// The greatest value it normally takes.
    pub normal_maximum: Option<f64>,
}

impl AssessmentResult {
    /// The document, valid against the XSD of Results Reporting 3.0 when each
    /// datestamp is an RFC 3339 date-time and each `source_id` a URI.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document_in(RESULTS, SCHEMA_LOCATION, |writer| self.write(writer))
    }
}

impl WriteXml for AssessmentResult {
    fn write(&self, writer: &mut Writer) {
        writer.elements("assessmentResult", WrittenAttributes::new(), |writer| {
            let context =
                WrittenAttributes::new().with_optional("sourcedId", self.sourced_id.as_ref());
            writer.elements("context", context, |writer| {
                for session in &self.sessions {
                    let attributes = WrittenAttributes::new()
                        .with("sourceID", &session.source_id)
                        .with("identifier", &session.identifier);
                    writer.empty("sessionIdentifier", attributes);
                }
            });
            if let Some(test) = &self.test {
                test.write(writer);
            }
            for item in &self.items {
                item.write(writer);
            }
        });
    }
}

impl WriteXml for TestResult {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("datestamp", &self.datestamp);
        writer.elements("testResult", attributes, |writer| {
            for outcome in &self.outcomes {
                outcome.write(writer);
            }
        });
    }
}

impl WriteXml for ItemResult {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("sequenceIndex", self.sequence_index)
            .with("datestamp", &self.datestamp)
            .with("sessionStatus", &self.session_status.token());
        writer.elements("itemResult", attributes, |writer| {
            for response in &self.responses {
                writer.elements("responseVariable", response.attributes(), |writer| {
                    writer.elements("candidateResponse", WrittenAttributes::new(), |writer| {
                        response.write_values(writer);
                    });
                });
            }
            for template in &self.templates {
                writer.elements("templateVariable", template.attributes(), |writer| {
                    template.write_values(writer);
                });
            }
            for outcome in &self.outcomes {
                outcome.write(writer);
            }
        });
    }
}

impl WriteXml for OutcomeVariable {
    fn write(&self, writer: &mut Writer) {
        let maximum = self.normal_maximum.map(|maximum| maximum.canonical());
        let attributes = self
            .variable
            .attributes()
            .with_optional("view", self.views.as_ref())
            .with_optional("interpretation", self.interpretation.as_ref())
            .with_optional("normalMaximum", maximum);
        writer.elements("outcomeVariable", attributes, |writer| {
            self.variable.write_values(writer);
        });
    }
}

impl Variable {
    /// The attributes that every kind of variable has.
    fn attributes(&self) -> WrittenAttributes<'static> {
        WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("cardinality", &self.cardinality.token())
            .with_optional("baseType", self.base_type.map(BaseType::token))
    }

    /// Writes a `value` for each value held, none for NULL.
    fn write_values(&self, writer: &mut Writer) {
        if self.value.is_null() {
            return;
        }
        for (field, single) in self.value.entries() {
            let base_type = field.map(|_| single.base_type().token());
            let attributes = WrittenAttributes::new()
                .with_optional("fieldIdentifier", field)
                .with_optional("baseType", base_type);
            writer.text_element(
                "value",
                attributes,
                &replace_inadmissible(&single.canonical()),
            );
        }
    }
}
