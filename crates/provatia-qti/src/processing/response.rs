//! Response processing: how an item's responses become outcomes, by the
//! item's own rules or by reference to a template.

use super::{
    Condition, Rule, SetElement, SetValue, branch_expressions, branch_rules, processing_rules,
    read_condition, read_rules,
};
use crate::diagnostics::{DocumentError, Location};
use crate::expression::Expression;
use crate::extension::{Include, is_include};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::trimmed;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{self, Element, QTI};

/// A `qti-response-processing`: how responses are turned into outcomes, by
/// its rules or by reference to a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseProcessing {
    /// The URI that identifies the template.
    pub template: Option<String>,
    /// Where a copy of the template can be found.
    pub template_location: Option<String>,
    /// The rules, in the order they run.
    pub rules: Vec<ResponseRule>,
    /// Where the element was read from.
    pub location: Location,
}

impl ResponseProcessing {
    /// The URI of the template that gives the rules, without the white space
    /// around it: that of the `template` attribute, unless the element holds
    /// rules of its own, which "take precedence" (QTI 3.0.1 information
    /// model, section 4.1.20), or the attribute is empty, which names no
    /// template (interpretation INT-129 of the conformance suite).
    #[must_use]
    pub fn used_template(&self) -> Option<&str> {
        let template = trimmed(self.template.as_deref()?);
        (self.rules.is_empty() && !template.is_empty()).then_some(template)
    }

    /// The standard template that gives the rules, if one does.
    #[must_use]
    pub fn standard_template(&self) -> Option<StandardTemplate> {
        self.used_template().and_then(StandardTemplate::from_uri)
    }

    /// Reads a response processing document, such as the document of a
    /// response processing template that a content package supplies. Its
    /// rules are read as the QTI 3.0.1 binding states; the variables they
    /// name are those of the item that uses the template, so they are not
    /// checked here.
    ///
    /// ```
    /// use provatia_qti::ResponseProcessing;
    ///
    /// let half_credit = ResponseProcessing::read(r#"
    ///     <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
    ///       <qti-set-outcome-value identifier="SCORE">
    ///         <qti-base-value base-type="float">0.5</qti-base-value>
    ///       </qti-set-outcome-value>
    ///     </qti-response-processing>"#)?;
    /// assert_eq!(half_credit.rules.len(), 1);
    ///
    /// let rejected = ResponseProcessing::read(r#"
    ///     <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
    ///       <qti-set-outcome-value identifier="SCORE"/>
    ///     </qti-response-processing>"#)
    /// .expect_err("qti-set-outcome-value holds an expression");
    /// assert_eq!(
    ///     rejected.to_string(),
    ///     "3:7: qti-set-outcome-value needs an expression"
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 binding.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        Self::read_tree(&xml::parse(text)?)
    }

    /// Reads a response processing document from its tree, which may have
    /// changed since it was parsed, as [`ResponseProcessing::read`] reads
    /// its text. Each diagnostic is at the position the tree gives the node
    /// it concerns.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-response-processing",
            Self::read_element,
            // The document declares no variables: its rules name those of
            // the items that use it, so no check spans its tree.
            |_, _, _| {},
        )
    }

    /// Writes the response processing as a document whose root is the
    /// `qti-response-processing`, as a content package holds a response
    /// processing template, which [`ResponseProcessing::read`] reads back
    /// to an equal model.
    ///
    /// ```
    /// use provatia_qti::ResponseProcessing;
    ///
    /// let template = ResponseProcessing::read(r#"
    ///     <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
    ///       <qti-set-outcome-value identifier="SCORE">
    ///         <qti-base-value base-type="float">0.5</qti-base-value>
    ///       </qti-set-outcome-value>
    ///     </qti-response-processing>"#)?;
    /// assert_eq!(ResponseProcessing::read(&template.to_xml())?, template);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }

    pub(crate) fn read_element(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let template = attributes.optional(reporter, "template");
        let template_location = attributes.optional(reporter, "template-location");
        attributes.finish(reporter);
        let rules = read_rules(reporter, element);
        Ok(Self {
            template: template?,
            template_location: template_location?,
            rules: rules?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ResponseProcessing {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("template", self.template.as_ref())
            .with_optional("template-location", self.template_location.as_ref());
        writer.elements("qti-response-processing", attributes, |writer| {
            write::each(writer, &self.rules);
        });
    }
}

processing_rules! {
    /// A rule of response processing.
    ResponseRule {
        ResponseCondition = [
            "qti-response-condition",
            "qti-response-if",
            "qti-response-else-if",
            "qti-response-else"
        ],
        ResponseProcessingFragment = "qti-response-processing-fragment",
        /// `qti-exit-response`: ends response processing.
        ExitResponse = "qti-exit-response",
    }
}

crate::enumeration! {
    /// A response processing template that section 2.5.1 of the QTI 3.0.1
    /// information model defines, whose token is its name.
    pub StandardTemplate {
        /// `match_correct`: `SCORE` is 1 when `RESPONSE` matches its correct
        /// response, and 0 otherwise. `CC2_match`, of Common Cartridge,
        /// holds the same rules and is read as this one.
        MatchCorrect = "match_correct",
        /// `CC2_match_basic`, of Common Cartridge: `SCORE` is `MAXSCORE`
        /// when `RESPONSE` matches its correct response, and
        /// `FEEDBACKBASIC` says `correct` or `incorrect`.
        MatchBasic = "CC2_match_basic",
        /// `map_response`: `SCORE` is `RESPONSE` mapped through its mapping.
        MapResponse = "map_response",
        /// `CC2_map_response`, of Common Cartridge: `SCORE` as
        /// `map_response` sets it, and `FEEDBACK` says `correct` when it
        /// equals `MAXSCORE`, and `incorrect` otherwise.
        MapResponseFeedback = "CC2_map_response",
        /// `map_response_point`: `SCORE` is `RESPONSE` mapped through its area
        /// mapping.
        MapResponsePoint = "map_response_point",
    }
}

impl StandardTemplate {
    const LOCATION: &'static str = "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/";
    const QUESTION_LOCATION: &'static str =
        "https://www.imsglobal.org/question/qti_v3p0/rptemplates/";

    /// The template a URI names: its full URL, that URL without `.xml`, or
    /// the URL under
    /// `https://www.imsglobal.org/question/qti_v3p0/rptemplates/`, the forms
    /// interpretation INT-001 of the conformance suite accepts.
    #[must_use]
    pub fn from_uri(uri: &str) -> Option<Self> {
        let name = if let Some(name) = uri.strip_prefix(Self::LOCATION) {
            name.strip_suffix(".xml").unwrap_or(name)
        } else {
            uri.strip_prefix(Self::QUESTION_LOCATION)?
                .strip_suffix(".xml")?
        };
        match name {
            "CC2_match" => Some(Self::MatchCorrect),
            name => Self::from_token(name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test of interpretation INT-129 of the conformance suite.
    #[test]
    fn a_template_attribute_names_a_template_without_the_white_space_around_it() {
        let location = "https://example.org/rptemplates/half_credit.xml";
        for (written, used) in [
            (location.to_owned(), Some(location)),
            (format!(" {location}&#10;"), Some(location)),
            (String::new(), None),
            (" ".to_owned(), None),
        ] {
            let processing = ResponseProcessing::read(&format!(
                r#"<qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" template="{written}"/>"#
            ))
            .expect("the document reads");
            assert_eq!(processing.used_template(), used, "{written:?}");
        }
    }

    /// The test of interpretation INT-001 of the conformance suite.
    #[test]
    fn the_standard_templates_are_recognized_at_their_purl_with_or_without_xml_and_at_the_question_url()
     {
        for &template in StandardTemplate::ALL {
            for uri in [
                format!("https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{template}.xml"),
                format!("https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{template}"),
                format!("https://www.imsglobal.org/question/qti_v3p0/rptemplates/{template}.xml"),
            ] {
                assert_eq!(StandardTemplate::from_uri(&uri), Some(template), "{uri}");
            }
        }
        assert_eq!(
            StandardTemplate::from_uri(
                "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/CC2_match.xml"
            ),
            Some(StandardTemplate::MatchCorrect)
        );
        for uri in [
            "https://www.imsglobal.org/question/qti_v3p0/rptemplates/match_correct",
            "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.json",
            "https://example.org/rptemplates/match_correct.xml",
            "match_correct",
        ] {
            assert_eq!(StandardTemplate::from_uri(uri), None, "{uri}");
        }
    }
}
