//! The end attempt interaction, through which the candidate ends the
//! attempt.

use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical};
use crate::write::{WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-end-attempt-interaction`: a control, typically asking for a
/// hint, that ends the attempt and sets its response variable to true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndAttemptInteraction {
    /// The response variable set to true when the candidate ends the
    /// attempt through this control.
    pub response_identifier: Identifier,
    /// The label of the control, such as `Hint`.
    pub title: String,
    /// The `count-attempt` flag, which the XSD types as a boolean and the
    /// QTI 3.0.1 information model describes as limiting the attempts made
    /// through the interaction, such as the number of hints.
    pub count_attempt: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where it was read from.
    pub location: Location,
}

impl EndAttemptInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let title = attributes.required(reporter, "title");
        let count_attempt = attributes.optional(reporter, "count-attempt");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            title: title?,
            count_attempt: count_attempt?,
            attributes: common?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for EndAttemptInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with("title", &self.title)
            .with_optional("count-attempt", self.count_attempt.as_ref());
        writer.empty(
            "qti-end-attempt-interaction",
            self.attributes.written(attributes),
        );
    }
}

walk_fields!(part EndAttemptInteraction {});
