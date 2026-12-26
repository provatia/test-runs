//! How a section's members are chosen and arranged for each test session:
//! by selection and ordering rules, or by a CAT engine.

use crate::diagnostics::Location;
use crate::element::read::{Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ChildField, NamedElement, element};
use crate::extension::ExtensionElement;
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};

/// How the members of a section are chosen and arranged for each test
/// session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionAssembly {
    /// By the rules of `qti-selection` and `qti-ordering`. Without a
    /// selection every member is selected, and without an ordering the
    /// members keep the order they are written in, so a section that
    /// declares neither has both absent.
    Rules {
        /// The rule that selects members.
        selection: Option<Selection>,
        /// The rule that arranges the members selected.
        ordering: Option<Ordering>,
    },
    /// `qti-adaptive-selection`: a CAT engine chooses the items.
    Adaptive(AdaptiveSelection),
}

impl ChildField for SectionAssembly {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let either = [AdaptiveSelection::NAME, Selection::NAME, Ordering::NAME];
        if children.first_of(&either) == Some(AdaptiveSelection::NAME) {
            return ChildField::read_from(reporter, children).map(SectionAssembly::Adaptive);
        }
        let selection = ChildField::read_from(reporter, children);
        let ordering = ChildField::read_from(reporter, children);
        Ok(SectionAssembly::Rules {
            selection: selection?,
            ordering: ordering?,
        })
    }
}

impl WriteXml for SectionAssembly {
    fn write(&self, writer: &mut Writer) {
        match self {
            SectionAssembly::Rules {
                selection,
                ordering,
            } => {
                selection.write(writer);
                ordering.write(writer);
            }
            SectionAssembly::Adaptive(adaptive) => adaptive.write(writer),
        }
    }
}

/// A `qti-selection`: how many of a section's members each test session
/// selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The number of members to select, a sub-section counting as one: from
    /// 0, at least the number of required members, and more than the number
    /// of members only with replacement, which validation checks.
    pub select: Lexical<i32>,
    /// Whether a member may be selected more than once; absent means false.
    pub with_replacement: Option<Lexical<bool>>,
    /// Further attributes, each of another namespace, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Vendor-defined content, each element of another namespace.
    pub content: Vec<ExtensionElement>,
    /// Where the rule was read from.
    pub location: Location,
}

element!(Selection at location = "qti-selection" [select, with_replacement, ..extensions != QTI] { content });

/// A `qti-ordering`: how the members a section selects are arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordering {
    /// Whether the members are arranged in a random order; absent means
    /// false, the order they are written in. A visible sub-section, or an
    /// invisible one that keeps its members together, moves as one block.
    pub shuffle: Option<Lexical<bool>>,
    /// Further attributes, each of another namespace, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Vendor-defined content, each element of another namespace.
    pub content: Vec<ExtensionElement>,
    /// Where the rule was read from.
    pub location: Location,
}

element!(Ordering at location = "qti-ordering" [shuffle, ..extensions != QTI] { content });

/// A `qti-adaptive-selection`: the CAT engine that chooses a section's
/// items through the API of CAT 1.0, and the documents given to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveSelection {
    /// `qti-adaptive-engine-ref`: "The URL prefix of the CAT engine service
    /// endpoints" (CAT 1.0 implementation guide, section 2.2, read as
    /// interpretation INT-066 states), where the QTI 3.0.1 information
    /// model, section 5.3.1, names a file of "data about the target adaptive
    /// engine".
    pub adaptive_engine_ref: AdaptiveRef,
    /// `qti-adaptive-settings-ref`: the engine's settings, in a format of
    /// the engine's own.
    pub adaptive_settings_ref: Option<AdaptiveRef>,
    /// `qti-usagedata-ref`: the usage data of the items, in the format of
    /// QTI Usage Data.
    pub usagedata_ref: Option<AdaptiveRef>,
    /// `qti-metadata-ref`: the metadata of the items, in the format of QTI
    /// Metadata.
    pub metadata_ref: Option<AdaptiveRef>,
}

element!(AdaptiveSelection = "qti-adaptive-selection" [] {
    adaptive_engine_ref = "qti-adaptive-engine-ref",
    adaptive_settings_ref = "qti-adaptive-settings-ref",
    usagedata_ref = "qti-usagedata-ref",
    metadata_ref = "qti-metadata-ref"
});

/// A reference of an [`AdaptiveSelection`]: the content of
/// `qti-adaptive-engine-ref` and of the references to the documents given
/// to the CAT engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveRef {
    /// The identifier by which the engine knows what is referred to.
    pub identifier: Identifier,
    /// The URI. It is not checked for a scripting scheme: it is never given
    /// to a browser.
    pub href: String,
}

element!(AdaptiveRef [identifier, href] {});
