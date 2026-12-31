//! PNP documents: a candidate's personal needs and preferences, in the QTI 3
//! profile of AccessForAll PNP 3.0, read from and written to XML as the
//! QTI documents of this crate are.
//!
//! A PNP document lists the supports it requests and the support sets that
//! activate or prohibit them, in any order, which the model keeps. Reading
//! applies the profile's XSD, the multiplicity of each element its
//! information model states (interpretation INT-008 of the conformance
//! suite), and the values the profile prohibits (INT-009). The document's
//! namespace is the one the profile's XSD declares, which the examples of
//! the QTI 3 Best Practices and Implementation Guide do not use (INT-007).

mod additional_time;
mod braille;
mod named_supports;
mod spoken;
mod support;
mod text_appearance;
mod vocabulary;

pub use additional_time::{AdditionalTime, AdditionalTimeError, TimeMultiplier};
pub use braille::{Braille, BrailleSetting};
pub use named_supports::{NamedSupport, NamedSupports};
pub use spoken::{Spoken, SpokenSetting};
pub use support::{
    AccessMode, AdditionalTestingTime, CalculatorOnScreen, DeclaredTime, Environment,
    EnvironmentDetail, InvertDisplayPolarity, LanguageMode, LanguageSupport, LineReader,
    LongDescription, Magnification, MagnificationScope, OnScreenTool, SimpleSupport, Support,
    SupportName, ZoomAmount,
};
pub use text_appearance::{Font, FontFace, TextAppearance, TextAppearanceSetting};
pub use vocabulary::{
    BrailleGrade, BrailleType, CalculatorType, DeliveryMode, Extensible, ExtensionValue,
    GenericFontFace, Hazard, HexColor, InputRequirement, LinkIndication, MathType, ReadingType,
    RestrictionType, TypingEcho,
};

use std::collections::HashSet;
use std::fmt;

use crate::diagnostics::DocumentError;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::element::{ChildField, ElementType, element};
use crate::extension::ExtensionElement;
use crate::simple_types::FromText;
use crate::xml::{self, Element, Name};

/// The namespace of the QTI 3 profile of AccessForAll PNP 3.0, as its XSD
/// declares it.
pub(crate) const NAMESPACE: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0";

/// The location of the profile's XSD, written on every root element.
const SCHEMA_LOCATION: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0pnp_v1p0.xsd";

crate::enumeration! {
    /// What a support set does with the supports it names, whose token is
    /// the name of its element.
    pub SetKind {
        /// The supports are active when the test starts.
        ActivateAtInitialization = "activate-at-initialization-set",
        /// The candidate may activate the supports during the test.
        ActivateAsOption = "activate-as-option-set",
        /// The supports are not available during the test.
        Prohibit = "prohibit-set",
    }
}

/// An `access-for-all-pnp` document: the supports a candidate needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PnpDocument {
    /// The supports, support sets, and extension elements, in the order
    /// written: at most one support set of each kind, and at most one of
    /// each support other than `hazard-avoidance` and
    /// `language-of-interface`.
    pub content: Vec<PnpEntry>,
}

impl PnpDocument {
    /// Reads a PNP document, rejecting it with every violation found.
    ///
    /// ```
    /// use provatia_qti::pnp::{DeclaredTime, PnpDocument, PnpEntry, Support};
    ///
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <additional-testing-time><fixed-minutes>30</fixed-minutes></additional-testing-time>
    ///     </access-for-all-pnp>"#)?;
    /// let [PnpEntry::Support(Support::AdditionalTestingTime(time))] = &pnp.content[..] else {
    ///     panic!("the document holds additional testing time")
    /// };
    /// let DeclaredTime::FixedMinutes(minutes) = &time.time else { panic!("in minutes") };
    /// assert_eq!(*minutes.value(), 30);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the profile.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        read::tree(
            &xml::parse(text)?,
            NAMESPACE,
            "access-for-all-pnp",
            ElementType::read,
            // Every rule of the profile is checked while reading.
            |_, _, _| {},
        )
    }

    /// The languages the document asks an interface to use, as its
    /// `language-of-interface` elements name them, in the order written: none
    /// where its `prohibit-set` names that support.
    ///
    /// ```
    /// use provatia_qti::pnp::PnpDocument;
    ///
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <language-of-interface xml:lang="jv"/>
    ///       <language-of-interface xml:lang="id"/>
    ///     </access-for-all-pnp>"#)?;
    /// assert_eq!(pnp.interface_languages().collect::<Vec<_>>(), ["jv", "id"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn interface_languages(&self) -> impl Iterator<Item = &str> {
        let supports = self.named_supports();
        let prohibited =
            supports.prohibits(SupportName::Language(LanguageSupport::LanguageOfInterface));
        let entries = self.content.iter().filter(move |_| !prohibited);
        entries.filter_map(|entry| match entry {
            PnpEntry::Support(Support::Language(LanguageSupport::LanguageOfInterface, mode)) => {
                Some(mode.xml_lang.as_str().trim()).filter(|language| !language.is_empty())
            }
            _ => None,
        })
    }

    /// Whether the document grants the candidate breaks: whether its
    /// `environment` gives `breaks` as true, which no support set prohibits,
    /// since none names `environment`.
    ///
    /// ```
    /// use provatia_qti::pnp::PnpDocument;
    ///
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <environment><breaks>true</breaks></environment>
    ///     </access-for-all-pnp>"#)?;
    /// assert!(pnp.grants_breaks());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn grants_breaks(&self) -> bool {
        self.content.iter().any(|entry| match entry {
            PnpEntry::Support(Support::Environment(environment)) => environment.details.iter().any(
                |detail| matches!(detail, EnvironmentDetail::Breaks(breaks) if *breaks.value()),
            ),
            _ => false,
        })
    }

    /// Writes the PNP document. Written from a model that
    /// [`PnpDocument::read`] returned, the document validates against the
    /// profile's XSD, given the schemas of the namespaces of its extension
    /// elements, and reads back to an equal model; a model built or changed
    /// in code is written as it is, unchecked.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document_in(NAMESPACE, SCHEMA_LOCATION, |writer| self.write(writer))
    }
}

element!(PnpDocument = "access-for-all-pnp" [] { content });

/// A child of a PNP document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PnpEntry {
    /// A support the document requests.
    Support(Support),
    /// A support set.
    Set(SupportSet),
    /// An element of another namespace.
    Extension(ExtensionElement),
}

impl ChildField for Vec<PnpEntry> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let repeatable = &["hazard-avoidance", "language-of-interface"];
        unordered(reporter, children, repeatable, &[], |reporter, child| {
            if is_extension(&child.name) {
                return Some(Ok(PnpEntry::Extension(ExtensionElement::from_tree(child))));
            }
            match SetKind::from_token(pnp_local(&child.name)?) {
                Some(kind) => Some(SupportSet::read(reporter, child, kind).map(PnpEntry::Set)),
                None => {
                    Support::read(reporter, child).map(|support| support.map(PnpEntry::Support))
                }
            }
        })
    }
}

impl WriteXml for PnpEntry {
    fn write(&self, writer: &mut Writer) {
        match self {
            Self::Support(support) => support.write(writer),
            Self::Set(set) => set.write(writer),
            Self::Extension(extension) => extension.write(writer),
        }
    }
}

/// A support set: the supports activated at the start, offered as options,
/// or prohibited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportSet {
    /// What the set does with its supports.
    pub kind: SetKind,
    /// The supports it names and its extension elements, in the order
    /// written, each support at most once.
    pub members: Vec<SetMember>,
}

impl SupportSet {
    fn read(reporter: &mut Reporter, element: &Element, kind: SetKind) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let children = &mut Children::new(reporter, element);
        let members = unordered(reporter, children, &[], &[], |reporter, child| {
            if is_extension(&child.name) {
                return Some(Ok(SetMember::Extension(ExtensionElement::from_tree(child))));
            }
            let support = SupportName::from_token(pnp_local(&child.name)?)?;
            empty(reporter, child);
            Some(Ok(SetMember::Support(support)))
        });
        children.finish(reporter)?;
        Ok(Self {
            kind,
            members: members?,
        })
    }
}

impl WriteXml for SupportSet {
    fn write(&self, writer: &mut Writer) {
        writer.elements(self.kind.token(), WrittenAttributes::new(), |writer| {
            for member in &self.members {
                match member {
                    SetMember::Support(support) => {
                        writer.empty(support.token(), WrittenAttributes::new());
                    }
                    SetMember::Extension(extension) => extension.write(writer),
                }
            }
        });
    }
}

/// A member of a support set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetMember {
    /// A support the set names.
    Support(SupportName),
    /// An element of another namespace.
    Extension(ExtensionElement),
}

/// The support it names, as [`NamedSupport`] is written.
impl fmt::Display for SetMember {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        NamedSupport::of(self).fmt(f)
    }
}

/// The local part of `name` when it is in the profile's namespace.
pub(crate) fn pnp_local(name: &Name) -> Option<&str> {
    (name.namespace.as_deref() == Some(NAMESPACE)).then_some(name.local.as_str())
}

/// Whether `name` is that of an extension element, which the profile's
/// wildcard, `##other`, admits.
fn is_extension(name: &Name) -> bool {
    read::is_outside(name, NAMESPACE)
}

/// Reads what remains of `children` as unordered content, each child with
/// `read`, which returns `None` for a child the content model does not have.
/// A child of the profile's namespace may occur once unless `repeatable`
/// names it, and must occur when `required` names it.
fn unordered<'e, T>(
    reporter: &mut Reporter,
    children: &mut Children<'e>,
    repeatable: &[&str],
    required: &[&str],
    mut read: impl FnMut(&mut Reporter, &'e Element) -> Option<Read<T>>,
) -> Read<Vec<T>> {
    let parent = children.parent();
    let mut seen = HashSet::new();
    let entries = read::all(children.take(|child| {
        let entry = read(reporter, child)?;
        if let Some(local) = pnp_local(&child.name)
            && !repeatable.contains(&local)
            && !seen.insert(local)
        {
            reporter.report(
                child.position,
                format!("{} allows at most one {local}", parent.qualified),
            );
        }
        Some(entry)
    }));
    for local in required {
        if !seen.contains(local) {
            reporter.add(parent.missing_child(local));
        }
    }
    entries
}

/// Binds an enum of the model, whose variants each hold one element of the
/// profile, to the elements: `choice!(Font { Name(name) = "font-name" })`.
/// The name between the parentheses stands for the [`SettingValue`] that the
/// variant holds; the element of a variant without them is empty.
///
/// `each` makes a list of them a field: it holds each element once at most,
/// but one marked `#[repeatable]`, and lacks none marked `#[required]`.
/// `checked by` names a function that looks at each value read and reports
/// what its type admits and the profile does not.
macro_rules! choice {
    (each $type:ident {
        $($variant:ident $(($held:ident))? = $name:literal $(#[$mark:ident])?,)+
    } $(checked by $check:ident)?) => {
        $crate::pnp::choice!($type { $($variant $(($held))? = $name,)+ } $(checked by $check)?);

        impl $crate::element::ChildField for Vec<$type> {
            fn read_from(
                reporter: &mut $crate::element::read::Reporter,
                children: &mut $crate::element::read::Children<'_>,
            ) -> $crate::element::read::Read<Self> {
                let marked = |wanted| {
                    [$(($name, concat!($(stringify!($mark))?)),)+]
                        .into_iter()
                        .filter_map(|(name, mark)| (mark == wanted).then_some(name))
                        .collect::<Vec<_>>()
                };
                let (repeatable, required) = (marked("repeatable"), marked("required"));
                $crate::pnp::unordered(reporter, children, &repeatable, &required, $type::read)
            }
        }
    };
    ($type:ident {
        $($variant:ident $(($held:ident))? = $name:literal,)+
    } $(checked by $check:ident)?) => {
        impl $type {
            /// Reads `element`, if it is one of them.
            fn read(
                reporter: &mut $crate::element::read::Reporter,
                element: &$crate::xml::Element,
            ) -> Option<$crate::element::read::Read<Self>> {
                let read = match $crate::pnp::pnp_local(&element.name)? {
                    $($name => $crate::pnp::choice!(
                        @read reporter, element, $type::$variant $(, $held)?
                    ),)+
                    _ => return None,
                };
                $(if let Ok(read) = &read {
                    $check(reporter, element, read);
                })?
                Some(read)
            }
        }

        impl $crate::element::write::WriteXml for $type {
            fn write(&self, writer: &mut $crate::element::write::Writer) {
                match self {
                    $($type::$variant $(($held))? => {
                        $crate::pnp::choice!(@write writer, $name $(, $held)?);
                    })+
                }
            }
        }
    };

    (@read $reporter:ident, $element:ident, $variant:expr, $held:ident) => {
        $crate::pnp::SettingValue::read($reporter, $element).map($variant)
    };
    (@read $reporter:ident, $element:ident, $variant:expr) => {{
        $crate::pnp::empty($reporter, $element);
        Ok($variant)
    }};
    (@write $writer:ident, $name:literal, $held:ident) => {
        $crate::pnp::SettingValue::write_as($held, $writer, $name)
    };
    (@write $writer:ident, $name:literal) => {
        $writer.empty($name, $crate::element::write::WrittenAttributes::new())
    };
}

pub(crate) use choice;

/// What the element of a setting holds: a value of a simple type; an
/// `Option` of one that has a default in the profile, which is `None` when
/// the element is empty; or what a type of its own states.
trait SettingValue: Sized {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self>;

    fn write_as(&self, writer: &mut Writer, name: &str);
}

impl<V: FromText + fmt::Display> SettingValue for V {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        read::simple_value(reporter, element)
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        writer.text_element(name, WrittenAttributes::new(), &self.to_string());
    }
}

impl<V: FromText + fmt::Display> SettingValue for Option<V> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        if element.content.is_empty() {
            Attributes::new(element).finish(reporter);
            return Ok(None);
        }
        SettingValue::read(reporter, element).map(Some)
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        match self {
            Some(value) => value.write_as(writer, name),
            None => writer.empty(name, WrittenAttributes::new()),
        }
    }
}

/// Reads an element whose type admits neither attributes nor content.
fn empty(reporter: &mut Reporter, element: &Element) {
    Attributes::new(element).finish(reporter);
    read::empty_content(reporter, element);
}
