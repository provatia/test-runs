//! The resources of a manifest: their files, the resources they depend on,
//! and their variants.

use std::fmt;

use provatia_qti::xml::{Attribute, Element, Writer, WrittenAttributes};
use provatia_qti::{CappedList, Diagnostic, ExtensionElement, Identifier, enumeration, excerpt};

use super::metadata::{FileMetadata, ResourceMetadata};
use super::{
    MANIFEST_NAMESPACE, XML_BASE, based, no_other_attribute, no_other_child, required_attribute,
    required_identifier,
};
use crate::path::{self, Base, PackagePath};

/// The namespace of the QTI 3 profile of the content packaging extension,
/// that of `imsqtiv3p0_cpextv1p2_v1p0.xsd`, which declares `variant`.
const EXTENSION_NAMESPACE: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2";

/// The prefix the elements of the extension namespace are written with,
/// the one the QTI 3 Best Practices and Implementation Guide uses.
const EXTENSION_PREFIX: &str = "cpx";

/// The namespace of the AccessForAll DRD schema the extension imports,
/// `imsqtiv3p0_afa3p0drd_v1p0.xsd`.
const DRD_NAMESPACE: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0";

/// One resource of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// The resource's identifier, unique in the manifest.
    pub identifier: ResourceIdentifier,
    /// The kind of resource, from the `type` attribute.
    pub resource_type: ResourceType,
    /// The package path of its main file, as its `href` gives it.
    pub href: Option<PackagePath>,
    /// Its metadata.
    pub metadata: Option<ResourceMetadata>,
    /// Its files.
    pub files: Vec<ResourceFile>,
    /// The identifiers of the resources it depends on.
    pub dependencies: Vec<ResourceIdentifier>,
    /// Its variants, `cpx:variant`: the alternative resources it has.
    pub variants: Vec<Variant>,
}

impl Resource {
    /// The package path of the resource's main file: its `href`, or, when
    /// it has none, the one file it declares (interpretation INT-037 of the
    /// conformance suite); `None` when it has no `href` and declares
    /// several files.
    #[must_use]
    pub fn main_file(&self) -> Option<&PackagePath> {
        match (&self.href, self.files.as_slice()) {
            (Some(href), _) => Some(href),
            (None, [file]) => Some(&file.path),
            (None, _) => None,
        }
    }

    /// The resource a `resource` element declares, its `href`s resolved
    /// against `base` and its own `xml:base`, or `None` when it lacks a
    /// required attribute, holds one that is invalid, or an `href` that
    /// resolves to no package path. A `base` of `None`, which an `xml:base`
    /// that names no directory of the package leaves, resolves nothing and
    /// was reported.
    pub(super) fn read(
        element: &Element,
        base: Option<&Base>,
        problems: &mut CappedList<Diagnostic>,
    ) -> Option<Self> {
        let declared = [
            (None, "identifier"),
            (None, "type"),
            (None, "href"),
            XML_BASE,
        ];
        no_other_attribute(element, &declared, problems);
        let identifier = required_identifier(element, "identifier", problems);
        let resource_type = required_attribute(element, "type", problems).and_then(|attribute| {
            let resource_type = ResourceType::from_token(&attribute.value);
            if resource_type.is_none() {
                problems.push(Diagnostic::new(
                    attribute.position,
                    format!(
                        "attribute type of resource is \"{}\"; expected a resource type of the content package schema",
                        excerpt(&attribute.value)
                    ),
                ));
            }
            resource_type
        });
        let base = based(element, base.cloned(), problems);
        let href = element
            .attribute(None, "href")
            .map(|attribute| resolved_href(element, attribute, base.as_ref(), problems));
        let mut children = element.elements().peekable();
        let metadata = children
            .next_if(|child| child.name.is(Some(MANIFEST_NAMESPACE), "metadata"))
            .map(|metadata| ResourceMetadata::read(metadata, problems));
        let files: Vec<Option<ResourceFile>> = std::iter::from_fn(|| {
            children.next_if(|child| child.name.is(Some(MANIFEST_NAMESPACE), "file"))
        })
        .map(|file| ResourceFile::read(file, base.as_ref(), problems))
        .collect();
        if files.is_empty() {
            problems.push(Diagnostic::new(
                element.position,
                format!("{} lacks its file", element.qualified),
            ));
        }
        let dependencies: Vec<Option<Identifier>> = std::iter::from_fn(|| {
            children.next_if(|child| child.name.is(Some(MANIFEST_NAMESPACE), "dependency"))
        })
        .map(|dependency| {
            no_other_attribute(dependency, &[(None, "identifierref")], problems);
            no_other_child(dependency, dependency.elements(), problems);
            required_identifier(dependency, "identifierref", problems)
        })
        .collect();
        let variants: Vec<Option<Variant>> = std::iter::from_fn(|| {
            children.next_if(|child| child.name.is(Some(EXTENSION_NAMESPACE), "variant"))
        })
        .map(|variant| Variant::read(variant, problems))
        .collect();
        let admitted = no_other_child(element, children, problems);
        if files.is_empty() || !admitted {
            return None;
        }
        Some(Self {
            identifier: ResourceIdentifier(identifier?),
            resource_type: resource_type?,
            href: match href {
                Some(resolved) => Some(resolved?),
                None => None,
            },
            metadata: match metadata {
                Some(read) => Some(read?),
                None => None,
            },
            files: files.into_iter().collect::<Option<_>>()?,
            dependencies: dependencies
                .into_iter()
                .map(|dependency| dependency.map(ResourceIdentifier))
                .collect::<Option<_>>()?,
            variants: variants.into_iter().collect::<Option<_>>()?,
        })
    }

    /// Writes the resource where `writer` is, each `href` a path from the
    /// root of the package.
    pub(super) fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("type", &self.resource_type)
            .with_optional("href", self.href.as_ref().map(path::href));
        writer.elements("resource", attributes, |writer| {
            if let Some(metadata) = &self.metadata {
                metadata.write(writer);
            }
            for file in &self.files {
                file.write(writer);
            }
            for dependency in &self.dependencies {
                let attributes = WrittenAttributes::new().with("identifierref", dependency);
                writer.empty("dependency", attributes);
            }
            for variant in &self.variants {
                variant.write(writer);
            }
        });
    }
}

/// A file of a resource, `file`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceFile {
    /// The file's package path, as its `href` gives it.
    pub path: PackagePath,
    /// Its metadata.
    pub metadata: Option<FileMetadata>,
}

impl ResourceFile {
    /// The file a `file` element declares, its `href` resolved against
    /// `base`, or `None` when it lacks its `href`, the `href` resolves to no
    /// package path, or its metadata holds an element the content package
    /// schema does not admit there. A `base` of `None` resolves nothing and
    /// was reported.
    fn read(
        element: &Element,
        base: Option<&Base>,
        problems: &mut CappedList<Diagnostic>,
    ) -> Option<Self> {
        no_other_attribute(element, &[(None, "href")], problems);
        let path = required_attribute(element, "href", problems)
            .and_then(|attribute| resolved_href(element, attribute, base, problems));
        let mut children = element.elements().peekable();
        let metadata = children
            .next_if(|child| child.name.is(Some(MANIFEST_NAMESPACE), "metadata"))
            .map(|metadata| FileMetadata::read(metadata, problems));
        no_other_child(element, children, problems);
        Some(Self {
            path: path?,
            metadata: match metadata {
                Some(read) => Some(read?),
                None => None,
            },
        })
    }

    /// Writes the file where `writer` is, its `href` a path from the root of
    /// the package.
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().with("href", &path::href(&self.path));
        match &self.metadata {
            Some(metadata) => writer.elements("file", attributes, |writer| metadata.write(writer)),
            None => writer.empty("file", attributes),
        }
    }
}

/// A variant of a resource, `cpx:variant`: another resource that is an
/// alternative form of it, such as an item in another language, with the
/// metadata that states when the alternative is used (QTI 3 Best Practices
/// and Implementation Guide, section 6.6 "Packaging Variants").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// The variant's identifier, unique among the identifiers of the
    /// manifest.
    pub identifier: VariantIdentifier,
    /// The resource that is the alternative, its `identifierref`.
    pub resource: ResourceIdentifier,
    /// When the alternative is used: the `drd:accessForAllResource` of its
    /// `cpx:metadata`, kept as written.
    pub access_for_all: ExtensionElement,
}

impl Variant {
    /// The variant `element` declares, or `None` when it lacks a required
    /// attribute or its metadata, or holds an attribute that is invalid.
    fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        let declared = [(None, "identifier"), (None, "identifierref")];
        no_other_attribute(element, &declared, problems);
        let identifier = required_identifier(element, "identifier", problems);
        let resource = required_identifier(element, "identifierref", problems);
        let mut children = element.elements().peekable();
        let metadata =
            children.next_if(|child| child.name.is(Some(EXTENSION_NAMESPACE), "metadata"));
        let access_for_all = metadata.and_then(|metadata| {
            no_other_attribute(metadata, &[], problems);
            let mut children = metadata.elements().peekable();
            let resource = children
                .next_if(|child| child.name.is(Some(DRD_NAMESPACE), "accessForAllResource"));
            no_other_child(metadata, children, problems);
            resource
        });
        no_other_child(element, children, problems);
        if access_for_all.is_none() {
            problems.push(Diagnostic::new(
                metadata.map_or(element.position, |metadata| metadata.position),
                format!(
                    "{} lacks the metadata drd:accessForAllResource",
                    element.qualified
                ),
            ));
        }
        Some(Self {
            identifier: VariantIdentifier(identifier?),
            resource: ResourceIdentifier(resource?),
            access_for_all: ExtensionElement::from_tree(access_for_all?),
        })
    }

    /// Writes the variant where `writer` is.
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .binding(Some(EXTENSION_PREFIX), EXTENSION_NAMESPACE)
            .with("identifier", &self.identifier)
            .with("identifierref", &self.resource);
        let name = format!("{EXTENSION_PREFIX}:variant");
        writer.elements(&name, attributes, |writer| {
            let name = format!("{EXTENSION_PREFIX}:metadata");
            writer.elements(&name, WrittenAttributes::new(), |writer| {
                writer.extension_element(&self.access_for_all);
            });
        });
    }
}

/// The identifier of a variant of a resource: an `NCName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantIdentifier(pub(crate) Identifier);

impl VariantIdentifier {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for VariantIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The identifier of a resource of the manifest: an `NCName`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceIdentifier(pub(crate) Identifier);

impl ResourceIdentifier {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for ResourceIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

enumeration! {
    /// The type of a resource: the `ResourceType` enumeration of the content
    /// package schema, `imsqtiv3p0_imscpv1p2_v1p0.xsd`, whose token is the
    /// value of the `type` attribute.
    pub ResourceType {
        /// `imsqti_test_xmlv3p0`: an assessment test.
        Test = "imsqti_test_xmlv3p0",
        /// `imsqti_section_xmlv3p0`: an assessment section.
        Section = "imsqti_section_xmlv3p0",
        /// `imsqti_item_xmlv3p0`: an assessment item.
        Item = "imsqti_item_xmlv3p0",
        /// `imsqti_resprocessing_xmlv3p0`: response processing, read as a
        /// response processing template (interpretation INT-027 of the
        /// conformance suite).
        ResponseProcessing = "imsqti_resprocessing_xmlv3p0",
        /// `imsqti_outcomes_xmlv3p0`: an outcome declaration.
        OutcomeDeclaration = "imsqti_outcomes_xmlv3p0",
        /// `imsqti_stimulus_xmlv3p0`: an assessment stimulus.
        Stimulus = "imsqti_stimulus_xmlv3p0",
        /// `imsqti_fragment_xmlv3p0`: a fragment of a QTI document.
        Fragment = "imsqti_fragment_xmlv3p0",
        /// `imsqti_rptemplate_xmlv3p0`: a response processing template.
        ResponseProcessingTemplate = "imsqti_rptemplate_xmlv3p0",
        /// `associatedcontent/learning-application-resource`.
        LearningApplicationResource = "associatedcontent/learning-application-resource",
        /// `webcontent`: a file that content refers to, such as an image or a
        /// stylesheet.
        WebContent = "webcontent",
        /// `imsbasiclti_xmlv1p3`: a Basic LTI link.
        BasicLti = "imsbasiclti_xmlv1p3",
        /// `controlfile`.
        ControlFile = "controlfile",
        /// `resourcemetadata/xml`.
        ResourceMetadata = "resourcemetadata/xml",
        /// `resourceextmetadata/xml`.
        ResourceExtensionMetadata = "resourceextmetadata/xml",
        /// `qtiusagedata/xml`: usage data.
        UsageData = "qtiusagedata/xml",
        /// `pls`: a pronunciation lexicon.
        Pls = "pls",
        /// `css2`: a CSS 2 stylesheet.
        Css2 = "css2",
        /// `css3`: a CSS 3 stylesheet.
        Css3 = "css3",
        /// `extension`.
        Extension = "extension",
    }
}

/// The `cpx:variant` children of `resource`.
pub(super) fn variants(resource: &Element) -> impl Iterator<Item = &Element> {
    resource
        .elements()
        .filter(|child| child.name.is(Some(EXTENSION_NAMESPACE), "variant"))
}

/// The package path `attribute`, the `href` of `element`, resolves to
/// against `base`, reporting an `href` that resolves to none. It is an
/// `xs:anyURI`, so whitespace around it is no part of it. A `base` of `None`
/// resolves nothing, and was reported.
fn resolved_href(
    element: &Element,
    attribute: &Attribute,
    base: Option<&Base>,
    problems: &mut CappedList<Diagnostic>,
) -> Option<PackagePath> {
    let base = base?;
    if let Some(resolved) = base.resolve(attribute.value.trim_matches([' ', '\t', '\r', '\n'])) {
        return Some(resolved);
    }
    problems.push(Diagnostic::new(
        attribute.position,
        format!(
            "href {} of {} does not resolve to a path in the package",
            excerpt(&attribute.value),
            element.qualified
        ),
    ));
    None
}
