//! The package manifest, `imsmanifest.xml`, of the QTI 3 profile of IMS
//! Content Packaging 1.2.

mod classification;
mod computed_metadata;
mod metadata;
mod qti_metadata;
mod resource;

pub use metadata::{FileMetadata, ManifestMetadata, PackageSchema, ResourceMetadata};
pub use qti_metadata::{
    FeedbackType, InteractionType, PortableCustomInteractionContext, QtiMetadata, ScoringMode,
};
pub use resource::{
    Resource, ResourceFile, ResourceIdentifier, ResourceType, Variant, VariantIdentifier,
};

pub(crate) use metadata::LOM_NAMESPACE;
pub(crate) use qti_metadata::QTI_METADATA_NAMESPACE;

use resource::variants;

use std::collections::BTreeSet;
use std::fmt;

use provatia_qti::xml::{self, Attribute, Children, Element, Writer, WrittenAttributes, XSI};
use provatia_qti::{
    CappedList, Diagnostic, DocumentError, Identifier, MAX_DIAGNOSTICS_REPORTED, excerpt,
};

use crate::path::Base;

/// The name of the manifest at the root of every package.
pub const MANIFEST: &str = "imsmanifest.xml";

/// The namespace of the manifest of a QTI 3 content package.
const MANIFEST_NAMESPACE: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1";

/// The `xsi:schemaLocation` written on a manifest: the content package
/// manifest XSD, and the QTI metadata, LOM, and curriculum standards
/// metadata XSDs it imports, for the metadata a manifest holds.
const SCHEMA_LOCATION: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd http://www.imsglobal.org/xsd/imsqti_metadata_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_metadatav3p0_v1p0.xsd http://ltsc.ieee.org/xsd/LOM https://purl.imsglobal.org/spec/md/v1p3/schema/xsd/imsmd_loose_v1p3p2.xsd http://www.imsglobal.org/xsd/qti/qtiv3p0/imscsmd_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_csmv1p1_v1p0.xsd";

/// The maximum number of elements and attributes of a manifest, which lists
/// every file of a package: ten times a document's, with which it declares
/// 25,000 items with metadata of 30 each.
pub const MAX_MANIFEST_NODES: usize = 1_000_000;

/// `xml:base`, which the content package schema declares on `manifest`,
/// `resources`, and `resource`.
const XML_BASE: (Option<&str>, &str) = (Some(xml::XML), "base");

/// The manifest: the package's identifier, its metadata, and its
/// resources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The package's identifier.
    pub identifier: ManifestIdentifier,
    /// The metadata of the package as a whole, which the content package
    /// schema requires.
    pub metadata: ManifestMetadata,
    /// The resources, in the order declared.
    pub resources: Vec<Resource>,
}

impl Manifest {
    /// Reads a manifest, resolving the `href` of each resource and file to a
    /// package path through the `xml:base` of each element that holds it.
    ///
    /// # Errors
    ///
    /// Rejects the manifest with every problem found, such as a root that is
    /// not a `manifest`, missing metadata, an invalid resource, an identifier
    /// an earlier resource has, or an `href` that resolves to no package
    /// path.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        let root = xml::parse_within(text, MAX_MANIFEST_NODES)?;
        let mut problems = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
        if !root.name.is(Some(MANIFEST_NAMESPACE), "manifest") {
            problems.push(match earlier_qti(&root) {
                Some(version) => Diagnostic::new(
                    root.position,
                    format!(
                        "this is a QTI {version} package, and Provatia reads QTI 3: convert it to QTI 3 first"
                    ),
                ),
                None => root.unexpected_root("manifest", MANIFEST_NAMESPACE),
            });
            return Err(DocumentError::new(problems));
        }
        // `xsi:schemaLocation` addresses a validator, and the manifest is
        // written with its own.
        let declared = [
            (None, "identifier"),
            XML_BASE,
            (Some(XSI), "schemaLocation"),
        ];
        no_other_attribute(&root, &declared, &mut problems);
        let identifier = required_identifier(&root, "identifier", &mut problems);
        let mut identifiers = BTreeSet::new();
        unique(&root, &mut identifiers, &mut problems);
        let mut children = Children::of(&root);
        let metadata = required_child(&mut children, "metadata", &mut problems)
            .and_then(|metadata| ManifestMetadata::read(metadata, &mut problems));
        if let Some(organizations) = required_child(&mut children, "organizations", &mut problems) {
            no_other_attribute(organizations, &[], &mut problems);
            no_other_child(Children::of(organizations), &mut problems);
        }
        let list = required_child(&mut children, "resources", &mut problems);
        no_other_child(children, &mut problems);
        let base = based(&root, Some(Base::root()), &mut problems);
        let mut resources = Vec::new();
        if let Some(list) = list {
            no_other_attribute(list, &[XML_BASE], &mut problems);
            let base = based(list, base, &mut problems);
            let mut children = Children::of(list);
            for element in named(&mut children, MANIFEST_NAMESPACE, "resource") {
                unique(element, &mut identifiers, &mut problems);
                for variant in variants(element) {
                    unique(variant, &mut identifiers, &mut problems);
                }
                resources.extend(Resource::read(element, base.as_ref(), &mut problems));
                // A manifest with a problem is refused, and keeps none.
                if !problems.is_empty() {
                    resources = Vec::new();
                }
            }
            no_other_child(children, &mut problems);
        }
        match (identifier, metadata) {
            (Some(identifier), Some(metadata)) if problems.is_empty() => Ok(Self {
                identifier: ManifestIdentifier(identifier),
                metadata,
                resources,
            }),
            _ => Err(DocumentError::new(problems)),
        }
    }

    /// The manifest as a document, which [`Manifest::read`] reads back to an
    /// equal manifest, and which validates against the content package
    /// manifest XSD.
    pub(crate) fn to_xml(&self) -> String {
        Writer::document_in(MANIFEST_NAMESPACE, SCHEMA_LOCATION, |writer| {
            let attributes = WrittenAttributes::new().with("identifier", &self.identifier);
            writer.elements("manifest", attributes, |writer| {
                self.metadata.write(writer);
                writer.empty("organizations", WrittenAttributes::new());
                writer.elements("resources", WrittenAttributes::new(), |writer| {
                    for resource in &self.resources {
                        resource.write(writer);
                    }
                });
            });
        })
    }
}

/// The version of QTI 1 or 2 of the package whose manifest is `root`: that
/// of the first of its resources whose type is one of QTI, such as
/// `imsqti_item_xmlv2p1`, or `imsqti_xmlv1p2/imscc_xmlv1p1/assessment` in a
/// Common Cartridge. The namespace does not tell it, since QTI 2 shares that
/// with every other use of content packaging.
fn earlier_qti(root: &Element) -> Option<&'static str> {
    let of_type = |resource: &Element| {
        let written = &resource.attribute(None, "type")?.value;
        let (_, version) = written.strip_prefix("imsqti_")?.split_once("xmlv")?;
        ["1.0", "1.1", "1.2", "2.0", "2.1", "2.2"]
            .into_iter()
            .find(|earlier| version.starts_with(&earlier.replace('.', "p")))
    };
    root.elements()
        .filter(|child| child.name.local == "resources")
        .flat_map(Element::elements)
        .find_map(of_type)
}

/// The identifier of a package, which its manifest declares: an `NCName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestIdentifier(pub(crate) Identifier);

impl ManifestIdentifier {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for ManifestIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Records the `identifier` of `element`, the manifest, a resource, or a
/// variant, among `identifiers`, the `xs:ID`s of the manifest, reporting one
/// that an earlier element has. An identifier that is not valid is reported
/// where the element is read.
fn unique(
    element: &Element,
    identifiers: &mut BTreeSet<Identifier>,
    problems: &mut CappedList<Diagnostic>,
) {
    if let Some(declared) = element.attribute(None, "identifier")
        && let Ok(identifier) = Identifier::from_xml(&declared.value)
        && !identifiers.insert(identifier.clone())
    {
        problems.push(Diagnostic::new(
            declared.position,
            format!(
                "{} identifier {identifier} is the identifier of the manifest or an earlier resource or variant",
                element.qualified
            ),
        ));
    }
}

/// The unqualified attribute `local` of `element`, an `xs:ID` or
/// `xs:IDREF`, reporting its absence and a value that is not an `NCName`.
fn required_identifier(
    element: &Element,
    local: &str,
    problems: &mut CappedList<Diagnostic>,
) -> Option<Identifier> {
    let attribute = required_attribute(element, local, problems)?;
    let identifier = Identifier::from_xml(&attribute.value).ok();
    if identifier.is_none() {
        problems.push(Diagnostic::new(
            attribute.position,
            format!(
                "attribute {local} of {} is \"{}\"; expected an NCName",
                element.qualified,
                excerpt(&attribute.value)
            ),
        ));
    }
    identifier
}

/// The unqualified attribute `local` of `element`, reporting its absence.
fn required_attribute<'e>(
    element: &'e Element,
    local: &str,
    problems: &mut CappedList<Diagnostic>,
) -> Option<&'e Attribute> {
    match element.required_attribute(local) {
        Ok(attribute) => Some(attribute),
        Err(diagnostic) => {
            problems.push(diagnostic);
            None
        }
    }
}

/// The base of the `href`s of `element` and what it holds: `base`, or what
/// its `xml:base` names against `base`. `None` when `base` is `None`, or
/// when the `xml:base` names no directory of the package, which is
/// reported.
fn based(
    element: &Element,
    base: Option<Base>,
    problems: &mut CappedList<Diagnostic>,
) -> Option<Base> {
    let Some(xml_base) = element.attribute(Some(xml::XML), "base") else {
        return base;
    };
    let based = base.as_ref()?.with_xml_base(&xml_base.value);
    if based.is_none() {
        problems.push(Diagnostic::new(
            xml_base.position,
            format!(
                "xml:base {} of {} names no directory of the package",
                excerpt(&xml_base.value),
                element.qualified
            ),
        ));
    }
    based
}

/// Reports any text but whitespace in `element`, whose content is elements
/// only.
fn report_text(element: &Element, problems: &mut CappedList<Diagnostic>) {
    element.stray_text().for_each(|text| problems.push(text));
}

/// Those of `children` that are the element `local` of `namespace`, a field
/// of their parent.
fn named<'e>(
    children: &mut Children<'e>,
    namespace: &'static str,
    local: &'static str,
) -> impl Iterator<Item = &'e Element> {
    children.take(move |child| child.name.is(Some(namespace), local).then_some(child))
}

/// What was `read` of each element of a list, or `None` when one of them is
/// invalid; each is read all the same, which reports what is wrong with it.
fn whole<T>(read: impl Iterator<Item = Option<T>>) -> Option<Vec<T>> {
    let mut whole = Some(Vec::new());
    for one in read {
        match (one, &mut whole) {
            (Some(one), Some(whole)) => whole.push(one),
            _ => whole = None,
        }
    }
    whole
}

/// The first of `children` that is the element `local` of the manifest's
/// namespace, which their parent requires, reporting its absence.
fn required_child<'e>(
    children: &mut Children<'e>,
    local: &'static str,
    problems: &mut CappedList<Diagnostic>,
) -> Option<&'e Element> {
    let child = named(children, MANIFEST_NAMESPACE, local).next();
    if child.is_none() {
        problems.push(children.parent().missing_child(local));
    }
    child
}

/// Reports any text but whitespace in the parent of `children`, and each of
/// them that is out of place once its fields have taken theirs, and returns
/// whether there is no such child.
fn no_other_child(children: Children<'_>, problems: &mut CappedList<Diagnostic>) -> bool {
    let parent = children.parent();
    report_text(parent, problems);
    let misplaced = children.misplaced();
    for child in &misplaced {
        problems.push(child.not_allowed_in(parent));
    }
    misplaced.is_empty()
}

/// Reports each attribute of `element` but those `declared`, by namespace
/// and local name, and returns whether there is no such attribute. The
/// content package, extension, and QTI metadata schemas admit no other, and
/// the manifest written would lack it.
fn no_other_attribute(
    element: &Element,
    declared: &[(Option<&str>, &str)],
    problems: &mut CappedList<Diagnostic>,
) -> bool {
    let mut none = true;
    for attribute in &element.attributes {
        if !declared
            .iter()
            .any(|&(namespace, local)| attribute.name.is(namespace, local))
        {
            problems.push(element.undeclared(attribute));
            none = false;
        }
    }
    none
}

/// The text `element` holds, or `None`, reported, when it holds an element
/// or an attribute, which none of the text-only elements of the content
/// package and QTI metadata schemas declares.
fn text(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<String> {
    if !no_other_attribute(element, &[], problems) {
        return None;
    }
    if let Some(stray) = element.stray_elements().next() {
        problems.push(stray);
        return None;
    }
    Some(element.text())
}

/// The value `element` holds, which `parse` reads from its text, and which
/// `expected` describes. The whitespace of an enumeration of `xs:string`
/// is part of its token.
fn token<T>(
    element: &Element,
    problems: &mut CappedList<Diagnostic>,
    parse: fn(&str) -> Option<T>,
    expected: &str,
) -> Option<T> {
    let text = text(element, problems)?;
    let value = parse(&text);
    if value.is_none() {
        problems.push(Diagnostic::new(
            element.position,
            format!(
                "{} is \"{}\"; expected {expected}",
                element.qualified,
                excerpt(&text)
            ),
        ));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::path::PackagePath;

    /// The metadata every manifest of these tests holds.
    const METADATA: &str =
        "<metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata>";

    fn diagnostics(text: &str) -> Vec<String> {
        Manifest::read(text)
            .expect_err("the manifest is rejected")
            .into_iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect()
    }

    fn paths(files: &[ResourceFile]) -> Vec<&str> {
        files.iter().map(|file| file.path.as_str()).collect()
    }

    #[test]
    fn a_written_manifest_reads_back_to_an_equal_one() {
        let manifest = Manifest::read(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" xmlns:imsqti="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0" identifier="m">
                 {METADATA}
                 <organizations/>
                 <resources>
                   <resource identifier="i" type="imsqti_item_xmlv3p0" href="items/red%20planet.xml">
                     <metadata>
                       <imsqti:qtiMetadata><imsqti:composite>false</imsqti:composite></imsqti:qtiMetadata>
                       <lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general/></lom>
                     </metadata>
                     <file href="items/red%20planet.xml">
                       <metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general/></lom></metadata>
                     </file>
                     <dependency identifierref="a"/>
                   </resource>
                   <resource identifier="a" type="webcontent"><file href="images/100%25.png"/></resource>
                 </resources>
               </manifest>"#
        ))
        .expect("the manifest reads");
        assert_eq!(Manifest::read(&manifest.to_xml()), Ok(manifest));
    }

    #[test]
    fn the_metadata_of_a_file_admits_only_elements_of_other_namespaces() {
        let problems = diagnostics(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m">
                 {METADATA}
                 <organizations/>
                 <resources>
                   <resource identifier="a" type="webcontent">
                     <file href="a.png"><metadata><schema>LOM</schema><general xmlns=""/></metadata></file>
                   </resource>
                 </resources>
               </manifest>"#
        ));
        assert_eq!(
            problems,
            [
                "6:51: schema is not allowed here in metadata",
                "6:71: general is not allowed here in metadata",
            ]
        );
    }

    #[test]
    fn reads_resources_files_and_dependencies() {
        let manifest = Manifest::read(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m">
                 {METADATA}
                 <organizations/>
                 <resources>
                   <resource identifier="t" type="imsqti_test_xmlv3p0" href="test.xml">
                     <file href="test.xml"/><dependency identifierref="i"/>
                   </resource>
                   <resource identifier="i" type="imsqti_item_xmlv3p0"><file href="item.xml"/></resource>
                 </resources>
               </manifest>"#
        ))
        .expect("the manifest reads");
        assert_eq!(manifest.identifier.as_str(), "m");
        assert_eq!(manifest.resources.len(), 2);
        assert_eq!(paths(&manifest.resources[0].files), ["test.xml"]);
        let dependencies: Vec<&str> = manifest.resources[0]
            .dependencies
            .iter()
            .map(ResourceIdentifier::as_str)
            .collect();
        assert_eq!(dependencies, ["i"]);
        assert_eq!(manifest.resources[1].resource_type, ResourceType::Item);
        assert_eq!(
            manifest.resources[1].main_file().map(PackagePath::as_str),
            Some("item.xml")
        );
    }

    #[test]
    fn hrefs_resolve_to_package_paths() {
        let manifest = Manifest::read(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m">{METADATA}<organizations/><resources>
                 <resource identifier="i" type="webcontent" href="./images/red%20planet.png"><file href="images/./red%20planet.png"/></resource>
               </resources></manifest>"#
        ))
        .expect("the manifest reads");
        let resource = &manifest.resources[0];
        assert_eq!(
            resource.href.as_ref().map(PackagePath::as_str),
            Some("images/red planet.png")
        );
        assert_eq!(paths(&resource.files), ["images/red planet.png"]);
    }

    #[test]
    fn hrefs_resolve_through_the_xml_base_of_each_element_that_holds_them() {
        let manifest = Manifest::read(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" xml:base="content/" identifier="m">{METADATA}<organizations/>
                 <resources xml:base="items/">
                   <resource identifier="i" type="imsqti_item_xmlv3p0" href="mars.xml"><file href="mars.xml"/></resource>
                   <resource identifier="a" type="webcontent" xml:base="../images/"><file href="mars.png"/></resource>
                 </resources>
               </manifest>"#
        ))
        .expect("the manifest reads");
        let resolved: Vec<(Option<&str>, Vec<&str>)> = manifest
            .resources
            .iter()
            .map(|resource| {
                (
                    resource.href.as_ref().map(PackagePath::as_str),
                    paths(&resource.files),
                )
            })
            .collect();
        assert_eq!(
            resolved,
            [
                (
                    Some("content/items/mars.xml"),
                    vec!["content/items/mars.xml"]
                ),
                (None, vec!["content/images/mars.png"]),
            ]
        );
    }

    #[test]
    fn an_xml_base_outside_the_package_is_reported_once() {
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"m\">{METADATA}<organizations/>\n  <resources xml:base=\"https://example.org/items/\">\n    <resource identifier=\"i\" type=\"webcontent\" href=\"mars.png\"><file href=\"mars.png\"/></resource>\n  </resources>\n</manifest>"
            )),
            [
                "2:14: xml:base https://example.org/items/ of resources names no directory of the package"
            ]
        );
    }

    #[test]
    fn a_manifest_without_metadata_is_rejected() {
        assert_eq!(
            diagnostics(&format!(
                r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m"><organizations/><resources/></manifest>"#
            )),
            ["1:1: manifest lacks the required element metadata"]
        );
    }

    #[test]
    fn a_document_of_another_namespace_is_not_a_manifest() {
        for (namespace, found) in [
            (r#" xmlns="urn:other""#, "in the namespace urn:other"),
            ("", "in no namespace"),
        ] {
            assert_eq!(
                diagnostics(&format!(r#"<manifest{namespace} identifier="m"/>"#)),
                [format!(
                    "1:1: the root element is manifest {found}; expected manifest in the namespace {MANIFEST_NAMESPACE}"
                )]
            );
        }
    }

    /// qti/content-packages#Package of QTI 2.1
    #[test]
    fn a_manifest_of_an_earlier_qti_is_refused_by_its_version() {
        let imscp = "http://www.imsglobal.org/xsd/imscp_v1p1";
        let cartridge = "http://www.imsglobal.org/xsd/imsccv1p1/imscp_v1p1";
        for (namespace, types, version) in [
            (imscp, "webcontent imsqti_item_xmlv2p1", "2.1"),
            (imscp, "imsqti_questestinterop_xmlv1p2", "1.2"),
            (imscp, "imsqti_xmlv1p1", "1.1"),
            (
                cartridge,
                "imsdt_xmlv1p1 imsqti_xmlv1p2/imscc_xmlv1p1/assessment",
                "1.2",
            ),
        ] {
            let resources = types
                .split(' ')
                .map(|written| format!(r#"<resource type="{written}"/>"#))
                .collect::<Vec<_>>()
                .concat();
            assert_eq!(
                diagnostics(&format!(
                    r#"<manifest xmlns="{namespace}"><metadata/><resources>{resources}</resources></manifest>"#
                )),
                [format!(
                    "1:1: this is a QTI {version} package, and Provatia reads QTI 3: convert it to QTI 3 first"
                )]
            );
        }
        let of_something_else = format!(
            r#"<manifest xmlns="{cartridge}"><resources><resource type="imsdt_xmlv1p1"/></resources></manifest>"#
        );
        assert_eq!(
            diagnostics(&of_something_else),
            [format!(
                "1:1: the root element is manifest in the namespace {cartridge}; expected manifest in the namespace {MANIFEST_NAMESPACE}"
            )]
        );
    }

    #[test]
    fn every_missing_or_invalid_attribute_is_located() {
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"m\">{METADATA}<organizations/>\n  <resources>\n    <resource type=\"imsqti_item_xmlv3p0\">\n      <file/>\n    </resource>\n    <resource identifier=\"i\" type=\"item\">\n      <file href=\"../a.xml\"/>\n      <dependency/>\n    </resource>\n    <resource identifier=\"i\" type=\"webcontent\" href=\"https://example.org/a.png\"/>\n  </resources>\n</manifest>"
            )),
            [
                "3:5: resource lacks the required attribute identifier",
                "4:7: file lacks the required attribute href",
                "6:30: attribute type of resource is \"item\"; expected one of imsqti_test_xmlv3p0, imsqti_section_xmlv3p0, imsqti_item_xmlv3p0, imsqti_resprocessing_xmlv3p0, imsqti_outcomes_xmlv3p0, imsqti_stimulus_xmlv3p0, imsqti_fragment_xmlv3p0, imsqti_rptemplate_xmlv3p0, associatedcontent/learning-application-resource, webcontent, controlfile, resourcemetadata/xml, resourceextmetadata/xml, qtiusagedata/xml, pls, css2, css3, or extension",
                "7:13: href ../a.xml of file does not resolve to a path in the package",
                "8:7: dependency lacks the required attribute identifierref",
                "10:5: resource lacks the required element file",
                "10:15: resource identifier i is the identifier of the manifest or an earlier resource or variant",
                "10:48: href https://example.org/a.png of resource does not resolve to a path in the package",
            ]
        );
    }

    #[test]
    fn a_repeated_identifier_is_quoted_without_the_whitespace_around_it() {
        let spaces = " ".repeat(100_000);
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"m\">{METADATA}<organizations/><resources>\n<resource identifier=\"{spaces}m\" type=\"webcontent\"><file href=\"a.png\"/></resource></resources></manifest>"
            )),
            [
                "2:11: resource identifier m is the identifier of the manifest or an earlier resource or variant"
            ]
        );
    }

    #[test]
    fn identifiers_and_references_are_ncnames() {
        let manifest = Manifest::read(&format!(
            "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\" m \">{METADATA}<organizations/><resources>
               <resource identifier=\"\ti\n\" type=\"webcontent\"><file href=\"a.png\"/><dependency identifierref=\" i\"/></resource>
             </resources></manifest>"
        ))
        .expect("whitespace around an identifier is not part of it");
        assert_eq!(manifest.identifier.as_str(), "m");
        assert_eq!(manifest.resources[0].identifier.as_str(), "i");
        assert_eq!(manifest.resources[0].dependencies[0].as_str(), "i");
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"1m\">{METADATA}<organizations/>\n  <resources>\n    <resource identifier=\"a:i\" type=\"webcontent\">\n      <file href=\"a.png\"/><dependency identifierref=\"i j\"/>\n    </resource>\n  </resources>\n</manifest>"
            )),
            [
                "1:71: attribute identifier of manifest is \"1m\"; expected an NCName",
                "3:15: attribute identifier of resource is \"a:i\"; expected an NCName",
                "4:39: attribute identifierref of dependency is \"i j\"; expected an NCName",
            ]
        );
    }

    #[test]
    fn a_manifest_reports_its_first_problems_and_counts_the_rest() {
        let resources = "<resource type=\"webcontent\"><file href=\"a.png\"/></resource>"
            .repeat(MAX_DIAGNOSTICS_REPORTED + 50);
        let error = Manifest::read(&format!(
            r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m">{METADATA}<organizations/><resources>{resources}</resources></manifest>"#
        ))
        .expect_err("no resource has an identifier");
        assert_eq!(
            (error.diagnostics().len(), error.omitted()),
            (MAX_DIAGNOSTICS_REPORTED, 50)
        );
    }

    #[test]
    fn an_element_out_of_the_sequence_of_the_schema_is_reported() {
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"m\">{METADATA}<organizations><organization/></organizations>\n  <resources>\n    <resource identifier=\"m\" type=\"webcontent\"><dependency identifierref=\"m\"/><file href=\"a.png\"/></resource>\n  </resources>\n  <resources/>\n  <manifest identifier=\"sub\"/>\n</manifest>"
            )),
            [
                "1:186: organization is not allowed here in organizations",
                "3:15: resource identifier m is the identifier of the manifest or an earlier resource or variant",
                "3:79: file is not allowed here in resource",
                "5:3: resources is not allowed here in manifest",
                "6:3: manifest is not allowed here in manifest",
            ]
        );
    }

    /// qti/content-packages#Metadata between the files of a resource
    /// qti/content-packages#Foreign element before the metadata of a manifest
    /// qti/content-packages#Last element of the QTI metadata first
    #[test]
    fn an_element_out_of_place_is_reported_alone() {
        let manifest = |first: &str, resource: &str| {
            diagnostics(&format!(
                r#"<manifest xmlns="{MANIFEST_NAMESPACE}" identifier="m">{first}{METADATA}<organizations/><resources><resource identifier="r" type="webcontent">{resource}</resource></resources></manifest>"#
            ))
        };
        let files = r#"<file href="b.png"/><file href="c.png"/>"#;
        assert_eq!(
            manifest("", &format!("<file href=\"a.png\"/>\n<metadata/>{files}")),
            ["2:1: metadata is not allowed here in resource"]
        );
        assert_eq!(
            manifest("\n<title/>", files),
            ["2:1: title is not allowed here in manifest"]
        );
        let described = format!(
            r#"<metadata><q:qtiMetadata xmlns:q="{QTI_METADATA_NAMESPACE}">{}<q:itemTemplate>false</q:itemTemplate><q:timeDependent>false</q:timeDependent><q:composite>false</q:composite></q:qtiMetadata></metadata>{files}"#,
            "\n<q:toolVendor>Provatia</q:toolVendor>"
        );
        assert_eq!(
            manifest("", &described),
            ["2:1: q:toolVendor is not allowed here in q:qtiMetadata"]
        );
    }

    #[test]
    fn a_variant_with_the_identifier_of_a_resource_is_reported() {
        let variant = r#"<cpx:variant identifier="a" identifierref="b"><cpx:metadata><drd:accessForAllResource/></cpx:metadata></cpx:variant>"#;
        assert_eq!(
            diagnostics(&format!(
                r#"<manifest xmlns="{MANIFEST_NAMESPACE}" xmlns:cpx="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2" xmlns:drd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0" identifier="m">{METADATA}<organizations/><resources>
<resource identifier="a" type="webcontent"><file href="a.png"/>
{variant}</resource>
<resource identifier="b" type="webcontent"><file href="b.png"/></resource></resources></manifest>"#
            )),
            [
                "3:14: cpx:variant identifier a is the identifier of the manifest or an earlier resource or variant"
            ]
        );
    }

    #[test]
    fn content_the_schema_gives_no_place_is_reported() {
        assert_eq!(
            diagnostics(&format!(
                r#"<manifest xmlns="{MANIFEST_NAMESPACE}" xmlns:cpx="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_extensionv1p2" xmlns:drd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0drd_v1p0" identifier="m">{METADATA}<organizations/><resources>
<resource identifier="a" type="webcontent">loose
<file href="a.png"><metadata/><metadata/></file>
<dependency identifierref="b"><file/></dependency>
<cpx:variant identifier="v" identifierref="b"><cpx:metadata><drd:accessForAllResource/><schema/></cpx:metadata><file/></cpx:variant>
</resource>
<resource identifier="b" type="webcontent"><file href="b.png"/></resource></resources></manifest>"#
            )),
            [
                "2:44: resource does not allow text content",
                "3:31: metadata is not allowed here in file",
                "4:31: file is not allowed here in dependency",
                "5:88: schema is not allowed here in cpx:metadata",
                "5:112: file is not allowed here in cpx:variant",
            ]
        );
    }

    /// qti/content-packages#Attribute no schema of the manifest declares
    #[test]
    fn an_attribute_no_schema_of_the_manifest_declares_is_rejected() {
        assert_eq!(
            diagnostics(&format!(
                r#"<manifest xmlns="{MANIFEST_NAMESPACE}" xmlns:imsqti="{QTI_METADATA_NAMESPACE}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="{MANIFEST_NAMESPACE} imscp.xsd" identifier="m"
version="1.2">{METADATA}<organizations/>
<resources><resource identifier="i" type="imsqti_item_xmlv3p0" version="1"><metadata>
<imsqti:qtiMetadata><imsqti:composite foo="bar">false</imsqti:composite></imsqti:qtiMetadata>
</metadata><file href="i.xml" xsi:schemaLocation="{MANIFEST_NAMESPACE} imscp.xsd"/>
<dependency identifierref="i" extension="x"/></resource></resources>
</manifest>"#
            )),
            [
                "2:1: manifest does not allow the attribute version",
                "3:64: resource does not allow the attribute version",
                "4:39: imsqti:composite does not allow the attribute foo",
                "5:31: file does not allow the attribute xsi:schemaLocation",
                "6:31: dependency does not allow the attribute extension",
            ]
        );
    }

    #[test]
    fn a_malformed_manifest_is_located() {
        assert_eq!(
            diagnostics(&format!(
                "<manifest xmlns=\"{MANIFEST_NAMESPACE}\" identifier=\"m\">\n  <resources/>\n</manifest>\n<manifest/>"
            )),
            ["4:1: the document is not well-formed XML: it has content after its root element"]
        );
    }
}
