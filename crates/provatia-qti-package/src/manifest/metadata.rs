//! The metadata of a manifest, of its resources, and of their files: what
//! the package holds and the QTI metadata of each resource, read into their
//! fields, and the other metadata of each, such as LOM, kept as written.

use std::iter::Peekable;

use provatia_qti::xml::{Element, Writer, WrittenAttributes};
use provatia_qti::{CappedList, Diagnostic, ExtensionElement, enumeration};

use super::qti_metadata::{QTI_METADATA_NAMESPACE, QtiMetadata};
use super::{
    MANIFEST_NAMESPACE, no_other_attribute, no_other_child, report_text, required_child, token,
};

/// The namespace of curriculum standards metadata, that of
/// `imsqtiv3p0_csmv1p1_v1p0.xsd`.
const CURRICULUM_STANDARDS_NAMESPACE: &str =
    "http://www.imsglobal.org/xsd/qti/qtiv3p0/imscsmd_v1p1";

/// The namespace of LOM, that of `imsmd_loose_v1p3p2.xsd`.
pub(crate) const LOM_NAMESPACE: &str = "http://ltsc.ieee.org/xsd/LOM";

/// The `schemaversion` of a manifest's metadata that the content package
/// schema admits, which is the one written.
const SCHEMA_VERSION: &str = "3.0.0";

/// The `schemaversion` that manifests of QTI 3.0.1 also name, read as
/// [`SCHEMA_VERSION`] (interpretation INT-092).
const LATER_SCHEMA_VERSION: &str = "3.0.1";

/// The `metadata` of a manifest: what the package holds, and its curriculum
/// standards and LOM metadata, kept as written. Its `schemaversion`, read as
/// `3.0.0` or `3.0.1`, is written as the `3.0.0` that the content package
/// schema fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestMetadata {
    /// `schema`: what the package holds.
    pub schema: PackageSchema,
    /// `csmd:curriculumStandardsMetadataSet`.
    pub curriculum_standards: Option<ExtensionElement>,
    /// `lom:lom`.
    pub lom: Option<ExtensionElement>,
}

impl ManifestMetadata {
    /// The metadata `element` holds, or `None` when its `schema` or
    /// `schemaversion` is missing or has a value that is not read, or when
    /// it holds an element where the content package schema does not admit
    /// it.
    pub(super) fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        no_other_attribute(element, &[], problems);
        let mut children = element.elements().peekable();
        let schema = required_child(element, &mut children, "schema", problems).and_then(|child| {
            let expected = "a schema of the content package schema";
            token(child, problems, PackageSchema::from_token, expected)
        });
        let version =
            required_child(element, &mut children, "schemaversion", problems).and_then(|child| {
                let version = |text: &str| {
                    [SCHEMA_VERSION, LATER_SCHEMA_VERSION]
                        .contains(&text)
                        .then_some(())
                };
                let expected = format!("{SCHEMA_VERSION} or {LATER_SCHEMA_VERSION}");
                token(child, problems, version, &expected)
            });
        let (curriculum_standards, lom) = kept_metadata(&mut children);
        let admitted = no_other_child(element, children, problems);
        version?;
        admitted.then_some(Self {
            schema: schema?,
            curriculum_standards,
            lom,
        })
    }

    /// Writes the metadata where `writer` is.
    pub(super) fn write(&self, writer: &mut Writer) {
        writer.elements("metadata", WrittenAttributes::new(), |writer| {
            writer.text_element("schema", WrittenAttributes::new(), self.schema.token());
            writer.text_element("schemaversion", WrittenAttributes::new(), SCHEMA_VERSION);
            write_kept(
                writer,
                self.curriculum_standards.as_ref(),
                self.lom.as_ref(),
            );
        });
    }
}

enumeration! {
    /// What a package holds, as the `schema` of its manifest's metadata
    /// names it in the content package schema; the QTI 3 Best Practices and
    /// Implementation Guide, section 6.1.1 "Manifest", calls `QTI Package`
    /// the usual value, which "can generally cover all of the use cases".
    pub PackageSchema {
        /// `QTI Package`.
        QtiPackage = "QTI Package",
        /// `QTI Test Bank`.
        QtiTestBank = "QTI Test Bank",
        /// `QTI Item Bank`.
        QtiItemBank = "QTI Item Bank",
        /// `QTI Object Bank`.
        QtiObjectBank = "QTI Object Bank",
        /// `QTI Test`.
        QtiTest = "QTI Test",
        /// `QTI Section`.
        QtiSection = "QTI Section",
        /// `QTI Item`.
        QtiItem = "QTI Item",
    }
}

/// The `metadata` of a resource: its QTI metadata, and its curriculum
/// standards and LOM metadata, kept as written.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ResourceMetadata {
    /// `imsqti:qtiMetadata`.
    pub qti: Option<QtiMetadata>,
    /// `csmd:curriculumStandardsMetadataSet`.
    pub curriculum_standards: Option<ExtensionElement>,
    /// `lom:lom`.
    pub lom: Option<ExtensionElement>,
}

impl ResourceMetadata {
    /// The metadata `element` holds, or `None` when it holds an element
    /// where the content package schema does not admit it, or invalid QTI
    /// metadata.
    pub(super) fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        no_other_attribute(element, &[], problems);
        let mut children = element.elements().peekable();
        let qti = children
            .next_if(|child| child.name.is(Some(QTI_METADATA_NAMESPACE), "qtiMetadata"))
            .map(|child| QtiMetadata::read(child, problems));
        let (curriculum_standards, lom) = kept_metadata(&mut children);
        let admitted = no_other_child(element, children, problems);
        let qti = match qti {
            Some(read) => Some(read?),
            None => None,
        };
        admitted.then_some(Self {
            qti,
            curriculum_standards,
            lom,
        })
    }

    /// Writes the metadata where `writer` is.
    pub(super) fn write(&self, writer: &mut Writer) {
        writer.elements("metadata", WrittenAttributes::new(), |writer| {
            if let Some(qti) = &self.qti {
                qti.write(writer);
            }
            write_kept(
                writer,
                self.curriculum_standards.as_ref(),
                self.lom.as_ref(),
            );
        });
    }
}

/// The `metadata` of a file of a resource: the elements of namespaces other
/// than the manifest's that `FileMetadata.Type` of the content package
/// schema admits, kept as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMetadata {
    /// The elements, in the order written.
    pub elements: Vec<ExtensionElement>,
}

impl FileMetadata {
    /// The metadata `element` holds, or `None` when it carries an
    /// attribute, or holds an element in no namespace or in the manifest's,
    /// which the content package schema does not admit there.
    pub(super) fn read(element: &Element, problems: &mut CappedList<Diagnostic>) -> Option<Self> {
        report_text(element, problems);
        let mut admitted = no_other_attribute(element, &[], problems);
        let mut elements = Vec::new();
        for child in element.elements() {
            match child.name.namespace.as_deref() {
                Some(namespace) if namespace != MANIFEST_NAMESPACE => {
                    elements.push(ExtensionElement::from_tree(child));
                }
                _ => {
                    problems.push(child.not_allowed_in(element));
                    admitted = false;
                }
            }
        }
        admitted.then_some(Self { elements })
    }

    /// Writes the metadata where `writer` is.
    pub(super) fn write(&self, writer: &mut Writer) {
        writer.elements("metadata", WrittenAttributes::new(), |writer| {
            for element in &self.elements {
                writer.extension_element(element);
            }
        });
    }
}

/// The curriculum standards and LOM metadata that come next in `children`,
/// in the order the content package schema admits them, each at most once.
fn kept_metadata<'e>(
    children: &mut Peekable<impl Iterator<Item = &'e Element>>,
) -> (Option<ExtensionElement>, Option<ExtensionElement>) {
    let mut kept = |namespace, local| {
        children
            .next_if(|child| child.name.is(Some(namespace), local))
            .map(ExtensionElement::from_tree)
    };
    let curriculum_standards = kept(
        CURRICULUM_STANDARDS_NAMESPACE,
        "curriculumStandardsMetadataSet",
    );
    let lom = kept(LOM_NAMESPACE, "lom");
    (curriculum_standards, lom)
}

/// Writes the curriculum standards and LOM metadata kept, as read.
fn write_kept(
    writer: &mut Writer,
    curriculum_standards: Option<&ExtensionElement>,
    lom: Option<&ExtensionElement>,
) {
    for element in [curriculum_standards, lom].into_iter().flatten() {
        writer.extension_element(element);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::manifest::{InteractionType, PortableCustomInteractionContext, ScoringMode};

    /// The metadata of a resource whose `metadata` element holds `content`,
    /// or the diagnostics reading it reports.
    fn read(content: &str) -> Result<ResourceMetadata, Vec<String>> {
        let element = provatia_qti::xml::parse(&format!(
            "<metadata xmlns=\"{MANIFEST_NAMESPACE}\" xmlns:imsqti=\"{QTI_METADATA_NAMESPACE}\" xmlns:imsmd=\"{LOM_NAMESPACE}\" xmlns:csmd=\"{CURRICULUM_STANDARDS_NAMESPACE}\">\n{content}\n</metadata>"
        ))
        .expect("the metadata parses");
        let mut problems = CappedList::new(10);
        let metadata = ResourceMetadata::read(&element, &mut problems);
        match metadata {
            Some(metadata) if problems.is_empty() => Ok(metadata),
            _ => Err(problems
                .into_iter()
                .map(|problem| problem.to_string())
                .collect()),
        }
    }

    /// `metadata` written in a resource and read back.
    fn written_and_read(metadata: &ResourceMetadata) -> ResourceMetadata {
        let text = Writer::document_in(MANIFEST_NAMESPACE, "", |writer| metadata.write(writer));
        let element = provatia_qti::xml::parse(&text).expect("the written metadata parses");
        let mut problems = CappedList::new(10);
        ResourceMetadata::read(&element, &mut problems).expect("the written metadata reads")
    }

    #[test]
    fn qti_metadata_is_read_into_its_fields_and_other_metadata_is_kept() {
        let metadata = read(
            "<imsqti:qtiMetadata>
               <imsqti:timeDependent> 1 </imsqti:timeDependent>
               <imsqti:interactionType>choiceInteraction</imsqti:interactionType>
               <imsqti:interactionType>portableCustomInteraction</imsqti:interactionType>
               <imsqti:portableCustomInteractionContext>
                 <imsqti:customTypeIdentifier>urn:example:orbit</imsqti:customTypeIdentifier>
                 <imsqti:interactionKind>drag\tand drop</imsqti:interactionKind>
               </imsqti:portableCustomInteractionContext>
               <imsqti:scoringMode>human</imsqti:scoringMode>
               <imsqti:toolName>Hand written</imsqti:toolName>
               <imsqti:toolVendor>Provatia</imsqti:toolVendor>
             </imsqti:qtiMetadata>
             <csmd:curriculumStandardsMetadataSet/>
             <imsmd:lom><imsmd:general/></imsmd:lom>",
        )
        .expect("the metadata reads");
        let expected = QtiMetadata {
            time_dependent: Some(true),
            interaction_types: vec![InteractionType::Choice, InteractionType::PortableCustom],
            portable_custom_interaction_context: Some(PortableCustomInteractionContext {
                custom_type_identifier: Some("urn:example:orbit".to_owned()),
                interaction_kind: Some("drag and drop".to_owned()),
            }),
            scoring_modes: vec![ScoringMode::Human],
            tool_name: Some("Hand written".to_owned()),
            tool_vendor: Some("Provatia".to_owned()),
            ..QtiMetadata::default()
        };
        assert_eq!(metadata.qti.as_ref(), Some(&expected));
        assert_eq!(
            metadata
                .curriculum_standards
                .as_ref()
                .map(|element| element.name.as_str()),
            Some("curriculumStandardsMetadataSet")
        );
        assert_eq!(
            metadata.lom.as_ref().map(|element| element.name.as_str()),
            Some("lom")
        );
        assert_eq!(written_and_read(&metadata), metadata);
    }

    #[test]
    fn every_invalid_value_and_misplaced_element_is_located() {
        assert_eq!(
            read(&format!(
                "<imsqti:qtiMetadata>
  <imsqti:composite>yes</imsqti:composite>
  <imsqti:interactionType>choice</imsqti:interactionType>
  <imsqti:feedbackType>none</imsqti:feedbackType>
  <imsqti:itemTemplate>true</imsqti:itemTemplate>
  <imsqti:toolVendor>{}</imsqti:toolVendor>
</imsqti:qtiMetadata>
<schema>QTI Package</schema>",
                "v".repeat(257)
            )),
            Err(vec![
                "3:3: imsqti:composite is \"yes\"; expected true, false, 1, or 0".to_owned(),
                "4:3: imsqti:interactionType is \"choice\"; expected an interaction type of the QTI metadata schema".to_owned(),
                "6:3: imsqti:itemTemplate is not allowed here in imsqti:qtiMetadata".to_owned(),
                "7:3: imsqti:toolVendor holds more than 256 characters".to_owned(),
                "9:1: schema is not allowed here in metadata".to_owned(),
            ])
        );
    }

    #[test]
    fn a_repeated_element_that_may_not_repeat_is_rejected() {
        assert_eq!(
            read(
                "<imsqti:qtiMetadata><imsqti:composite>true</imsqti:composite><imsqti:composite>false</imsqti:composite></imsqti:qtiMetadata>"
            ),
            Err(vec![
                "2:62: imsqti:composite is not allowed here in imsqti:qtiMetadata".to_owned()
            ])
        );
    }

    #[test]
    fn metadata_the_schema_does_not_admit_where_it_is_is_rejected() {
        assert_eq!(
            read(
                "<imsmd:lom/>\n<csmd:curriculumStandardsMetadataSet/>\n<v:notes xmlns:v=\"urn:example:vendor\"/>"
            ),
            Err(vec![
                "3:1: csmd:curriculumStandardsMetadataSet is not allowed here in metadata"
                    .to_owned(),
                "4:1: v:notes is not allowed here in metadata".to_owned(),
            ])
        );
    }

    /// The metadata of a manifest whose `metadata` element holds `content`,
    /// or the diagnostics reading it reports.
    fn read_manifest_metadata(content: &str) -> Result<ManifestMetadata, Vec<String>> {
        let element = provatia_qti::xml::parse(&format!(
            "<metadata xmlns=\"{MANIFEST_NAMESPACE}\">\n{content}\n</metadata>"
        ))
        .expect("the metadata parses");
        let mut problems = CappedList::new(10);
        let metadata = ManifestMetadata::read(&element, &mut problems);
        match metadata {
            Some(metadata) if problems.is_empty() => Ok(metadata),
            _ => Err(problems
                .into_iter()
                .map(|problem| problem.to_string())
                .collect()),
        }
    }

    #[test]
    fn the_schema_of_a_manifest_is_read_and_its_lom_kept() {
        let metadata = read_manifest_metadata(&format!(
            "<schema>QTI Test</schema><schemaversion>3.0.0</schemaversion><lom xmlns=\"{LOM_NAMESPACE}\"/>"
        ))
        .expect("the metadata reads");
        assert_eq!(metadata.schema, PackageSchema::QtiTest);
        assert!(metadata.curriculum_standards.is_none());
        assert!(metadata.lom.is_some());
    }

    #[test]
    fn a_manifest_schema_and_version_outside_the_schema_are_rejected() {
        assert_eq!(
            read_manifest_metadata(
                "<schema>QTI Bundle</schema>\n<schemaversion>2.2</schemaversion>\n<schema>QTI Item</schema>"
            ),
            Err(vec![
                "2:1: schema is \"QTI Bundle\"; expected a schema of the content package schema"
                    .to_owned(),
                "3:1: schemaversion is \"2.2\"; expected 3.0.0 or 3.0.1".to_owned(),
                "4:1: schema is not allowed here in metadata".to_owned(),
            ])
        );
        assert_eq!(
            read_manifest_metadata("<schema>QTI Item</schema>"),
            Err(vec![
                "1:1: metadata lacks the required element schemaversion".to_owned()
            ])
        );
    }
}
