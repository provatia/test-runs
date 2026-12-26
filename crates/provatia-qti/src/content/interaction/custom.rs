//! The custom interaction, whose content and behaviour a vendor defines.

use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::extension::ExtensionElement;
use crate::simple_types::Identifier;

/// A `qti-custom-interaction`: an interaction a vendor defines, kept with
/// its content as written. QTI 3.0.1 deprecates it for the portable custom
/// interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomInteraction {
    /// The response variable the vendor's interaction sets.
    pub response_identifier: Identifier,
    /// The attributes every content element may carry, the vendor's among
    /// them.
    pub attributes: CommonAttributes,
    /// The vendor-defined elements, in document order.
    pub content: Vec<ExtensionElement>,
    /// Where it was read from.
    pub location: Location,
}

element!(part CustomInteraction at location = "qti-custom-interaction" [
    response_identifier, ..attributes
] { content of ANY });
