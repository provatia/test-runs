//! The references from a document to the resources it loads: each URL of a
//! stimulus, a companion material, a stylesheet, or its content that names
//! a file or a module; and, in a document as a tree, each reference to a
//! file named from the document.

use super::Content;
use crate::catalog::FileHref;
use crate::content::{
    Audio, BodyPart, BodyPartMut, Img, InteractionModule, InteractionModules, MATHML,
    MediaAttributes, Object, SSML, Source, TestRubricBlock, Track, Video, Walk,
};
use crate::diagnostics::Position;
use crate::extension::{ExtensionElement, ExtensionNode};
use crate::item::{
    AssessmentItem, AssessmentStimulus, AssessmentStimulusRef, Calculator, CompanionMaterialsInfo,
    FileInfo,
};
use crate::simple_types::srcset;
use crate::stylesheet::Stylesheet;
use crate::test::{AssessmentSection, AssessmentTest, TestFeedback};
use crate::xml::{self, Element, Name, Node, QTI};

/// The attributes of a QTI document that hold a reference to an asset named
/// from the document, each with the element that carries it, which
/// [`AssessmentItem::asset_references`] lists as [`AssetKind::File`]. A
/// `srcset` holds one in each of its image candidates.
const ASSET_ATTRIBUTES: [(&str, &str); 9] = [
    ("audio", "src"),
    ("img", "src"),
    ("object", "data"),
    ("qti-stylesheet", "href"),
    ("source", "src"),
    ("source", "srcset"),
    ("track", "src"),
    ("video", "poster"),
    ("video", "src"),
];

/// The attributes of a QTI document that hold a reference to another
/// document named from it, each with the element that carries it: to a
/// stimulus, an item, a section, the files of an adaptive section, and a
/// response processing template.
const DOCUMENT_ATTRIBUTES: [(&str, &str); 7] = [
    ("qti-adaptive-settings-ref", "href"),
    ("qti-assessment-item-ref", "href"),
    ("qti-assessment-section-ref", "href"),
    ("qti-assessment-stimulus-ref", "href"),
    ("qti-metadata-ref", "href"),
    ("qti-response-processing", "template-location"),
    ("qti-usagedata-ref", "href"),
];

/// The elements of a QTI document whose text is a reference to a file named
/// from the document: the file of a companion material or a catalog card,
/// and the icon of a companion material.
const TEXT_REFERENCES: [&str; 2] = ["qti-file-href", "qti-resource-icon"];

/// The attributes of MathML and SSML that hold a reference to a file named
/// from the document, each with the namespace and the element that carries
/// it: an image of an expression and of a symbol, a recording, and a
/// pronunciation lexicon.
const VOCABULARY_REFERENCES: [(&str, &str, &str); 4] = [
    (MATHML, "math", "altimg"),
    (MATHML, "mglyph", "src"),
    (SSML, "audio", "src"),
    (SSML, "lexicon", "uri"),
];

/// What an asset reference names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// A shared stimulus an item presents with itself: a document of its
    /// own, read with the item.
    Stimulus,
    /// A file loaded as the reference names it: a companion material or its
    /// icon, a stylesheet, an image, a sound, a video, a text track, an
    /// object's data, or a file of a catalog card.
    File,
    /// A location from which a portable custom interaction loads a module
    /// or a module configuration. A module may name a fallback location,
    /// and content may write a location as an absolute URL, so a location
    /// need not name a file: "Portable custom interaction modules" and
    /// "Module locations are files of the package" in
    /// `specs/qti/content-packages` state when a module resolves.
    Module,
}

/// A reference from a document to a resource it loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetHref<'a> {
    /// The URL, without the whitespace written around it, which is no
    /// part of the value of an `xs:anyURI`.
    pub href: &'a str,
    /// What it names.
    pub kind: AssetKind,
}

impl AssessmentItem {
    /// The item's asset references, in document order: the `href` of each
    /// stimulus reference, the files and icons of its companion materials, the
    /// `href` of each stylesheet, then each URL that loads a resource in its
    /// body, its catalogs, and its modal feedback. In content, those are the
    /// `src` of an image, an audio, a video, a source, and a track, the URL of
    /// each image candidate of the `srcset` of a source, the `poster` of a
    /// video, the `data` of an object, the `href` of a stylesheet and of a
    /// card's file, the configurations and module paths of a portable custom
    /// interaction, and, in the trees of MathML and SSML, the image of a
    /// `math` and an `mglyph`, the `src` of an SSML `audio`, and the `uri`
    /// of a `lexicon`. Content kept as written, such as a `template` of a
    /// portable custom interaction, holds them in the same attributes.
    #[must_use]
    pub fn asset_references(&self) -> Vec<AssetHref<'_>> {
        let mut references = Vec::new();
        let mut collect = |reference| references.push(reference);
        self.stimulus_refs.each(AssetKind::Stimulus, &mut collect);
        self.companion_materials_info
            .each(AssetKind::File, &mut collect);
        self.stylesheets.each(AssetKind::File, &mut collect);
        self.visit_parts(&mut |part| part_references(part, &mut collect));
        references
    }

    /// Rewrites each of the item's asset references, in the order of
    /// [`AssessmentItem::asset_references`], to what `rewrite` returns for
    /// it, given as written with what it names: a module location is named
    /// from the root of the package (interpretation INT-026 of the
    /// conformance suite), and every other reference from the item.
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.stimulus_refs
            .rewrite(AssetKind::Stimulus, &mut rewrite);
        self.companion_materials_info
            .rewrite(AssetKind::File, &mut rewrite);
        self.stylesheets.rewrite(AssetKind::File, &mut rewrite);
        let mut rewrite_part = |part: BodyPartMut<'_>| rewrite_part(part, &mut rewrite);
        if let Some(body) = &mut self.item_body {
            body.visit_mut(&mut rewrite_part);
        }
        self.catalog_info.walk_mut(&mut rewrite_part);
        self.modal_feedbacks.walk_mut(&mut rewrite_part);
    }
}

impl AssessmentStimulus {
    /// The stimulus's asset references, in document order: the `href` of
    /// each stylesheet, then each URL that loads a resource in its body and
    /// its catalogs, as [`AssessmentItem::asset_references`] lists those of
    /// an item.
    ///
    /// ```
    /// use provatia_qti::AssessmentStimulus;
    ///
    /// let stimulus = AssessmentStimulus::read(r#"
    ///     <qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="passage" title="The red planet">
    ///       <qti-stylesheet href="styles/passage.css" type="text/css"/>
    ///       <qti-stimulus-body><p><img src="images/mars.png" alt="Mars"/></p></qti-stimulus-body>
    ///     </qti-assessment-stimulus>"#)?;
    /// let hrefs: Vec<&str> = stimulus.asset_references().iter().map(|asset| asset.href).collect();
    /// assert_eq!(hrefs, ["styles/passage.css", "images/mars.png"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn asset_references(&self) -> Vec<AssetHref<'_>> {
        let mut references = Vec::new();
        let mut collect = |reference| references.push(reference);
        self.stylesheets.each(AssetKind::File, &mut collect);
        self.visit_parts(&mut |part| part_references(part, &mut collect));
        references
    }

    /// Rewrites each of the stimulus's asset references, in the order of
    /// [`AssessmentStimulus::asset_references`], to what `rewrite` returns
    /// for it.
    ///
    /// ```
    /// use provatia_qti::AssessmentStimulus;
    ///
    /// let mut stimulus = AssessmentStimulus::read(r#"
    ///     <qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="passage" title="The red planet">
    ///       <qti-stylesheet href="../styles/passage.css" type="text/css"/>
    ///       <qti-stimulus-body><p><img src="../images/mars.png" alt="Mars"/></p></qti-stimulus-body>
    ///     </qti-assessment-stimulus>"#)?;
    /// stimulus.rewrite_asset_references(|reference| reference.href.replacen("../", "/assets/", 1));
    /// let hrefs: Vec<&str> = stimulus.asset_references().iter().map(|asset| asset.href).collect();
    /// assert_eq!(hrefs, ["/assets/styles/passage.css", "/assets/images/mars.png"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.stylesheets.rewrite(AssetKind::File, &mut rewrite);
        let mut rewrite_part = |part: BodyPartMut<'_>| rewrite_part(part, &mut rewrite);
        self.stimulus_body.content.walk_mut(&mut rewrite_part);
        self.catalog_info.walk_mut(&mut rewrite_part);
    }
}

impl AssessmentTest {
    /// The test's asset references, in document order: the `href` of each
    /// stylesheet, then each URL that loads a resource in the content of its
    /// rubric blocks and feedback, those of the sections its parts define
    /// included, as [`AssessmentItem::asset_references`] lists those of an
    /// item.
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    ///
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let text = text.replace(
    ///     "<qti-test-part ",
    ///     r#"<qti-rubric-block view="candidate"><qti-content-body><p><img src="images/solar-system.png" alt="The solar system"/></p></qti-content-body></qti-rubric-block><qti-test-part "#,
    /// );
    /// let test = AssessmentTest::read(&text)?;
    /// let hrefs: Vec<&str> = test.asset_references().iter().map(|asset| asset.href).collect();
    /// assert_eq!(hrefs, ["images/solar-system.png"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn asset_references(&self) -> Vec<AssetHref<'_>> {
        let mut references = Vec::new();
        let mut collect = |reference| references.push(reference);
        self.stylesheets.each(AssetKind::File, &mut collect);
        self.visit_parts(&mut |part| part_references(part, &mut collect));
        references
    }
}

impl AssessmentSection {
    /// The section document's asset references, in document order: each
    /// URL that loads a resource in the content of the rubric blocks of the
    /// section and of the sections inside it, as
    /// [`AssessmentItem::asset_references`] lists those of an item.
    #[must_use]
    pub fn asset_references(&self) -> Vec<AssetHref<'_>> {
        let mut references = Vec::new();
        let mut collect = |reference| references.push(reference);
        self.visit_parts(&mut |part| part_references(part, &mut collect));
        references
    }
}

impl TestRubricBlock {
    /// Rewrites each asset reference of the rubric block, the `href` of each
    /// of its stylesheets and each URL that loads a resource in its content
    /// and its catalog, as [`AssessmentItem::asset_references`] lists those
    /// of an item, to what `rewrite` returns for it.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-rubric-block view="candidate">
    ///         <qti-stylesheet href="styles/moons.css" type="text/css"/>
    ///         <qti-content-body><p><img src="images/phobos.png" alt="Phobos"/></p></qti-content-body>
    ///       </qti-rubric-block>
    ///       <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let mut block = section.rubric_blocks[0].clone();
    /// block.rewrite_asset_references(|reference| format!("/assets/{}", reference.href));
    /// let xml = block.to_xml();
    /// assert!(xml.contains(r#"href="/assets/styles/moons.css""#), "{xml}");
    /// assert!(xml.contains(r#"src="/assets/images/phobos.png""#), "{xml}");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.walk_mut(&mut |part| rewrite_part(part, &mut rewrite));
    }
}

impl TestFeedback {
    /// Rewrites each asset reference of the feedback, the `href` of each of
    /// its stylesheets and each URL that loads a resource in its content and
    /// its catalog, as [`AssessmentItem::asset_references`] lists those of
    /// an item, to what `rewrite` returns for it.
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    ///
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let text = text.replace(
    ///     "</qti-test-part>",
    ///     r#"<qti-test-feedback access="atEnd" outcome-identifier="FEEDBACK" show-hide="show" identifier="done"><qti-content-body><p><img src="images/trophy.png" alt="A trophy"/></p></qti-content-body></qti-test-feedback></qti-test-part>"#,
    /// ).replace(
    ///     "<qti-test-part ",
    ///     r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/><qti-test-part "#,
    /// );
    /// let test = AssessmentTest::read(&text)?;
    /// let mut feedback = test.test_parts[0].test_feedbacks[0].clone();
    /// feedback.rewrite_asset_references(|reference| format!("/assets/{}", reference.href));
    /// let xml = feedback.to_xml();
    /// assert!(xml.contains(r#"src="/assets/images/trophy.png""#), "{xml}");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.walk_mut(&mut |part| rewrite_part(part, &mut rewrite));
    }
}

/// Rewrites to what `rewrite` returns for it each reference to a file named
/// from the document that `element` holds itself, an element of a QTI
/// document as a tree, so that whoever moves it to another document, as an
/// inclusion does, can name from there the files it names; the elements
/// inside it are kept. The references of a document are those
/// [`AssessmentItem::asset_references`] lists as [`AssetKind::File`] or
/// [`AssetKind::Stimulus`], each URL of a `srcset` on its own; the `href` of
/// each item and section reference and of the settings, usage data, and
/// metadata of an adaptive section; and the `template-location` of response
/// processing. A module location is named from the root of the package, as
/// interpretation INT-026 of the conformance suite reads it, and is kept.
pub fn rewrite_file_references(element: &mut Element, mut rewrite: impl FnMut(&str) -> String) {
    let Element {
        name,
        attributes,
        content,
        ..
    } = element;
    for attribute in attributes.iter_mut() {
        if attribute.name.namespace.is_some()
            || !holds_reference(
                name.namespace.as_deref(),
                &name.local,
                &attribute.name.local,
            )
        {
            continue;
        }
        attribute.value = if attribute.name.local == "srcset" {
            srcset::rewrite(&attribute.value, &mut rewrite)
        } else {
            rewrite_reference(&attribute.value, &mut rewrite)
        };
    }
    if !TEXT_REFERENCES
        .iter()
        .any(|&local| name.is(Some(QTI), local))
    {
        return;
    }
    for node in content {
        if let Node::Text { text, .. } = node {
            *text = rewrite_reference(text, &mut rewrite);
        }
    }
}

/// Passes to `visit`, in document order, each reference to an asset that
/// `element`, an element of a QTI document as a tree, and the elements
/// inside it hold, with where it is written: those
/// [`AssessmentItem::asset_references`] lists as [`AssetKind::File`].
pub fn visit_asset_references<'e>(element: &'e Element, visit: &mut impl FnMut(Position, &'e str)) {
    let Element {
        name,
        attributes,
        content,
        ..
    } = element;
    for attribute in attributes {
        let local = attribute.name.local.as_str();
        if attribute.name.namespace.is_none()
            && holds_asset(name.namespace.as_deref(), &name.local, local)
        {
            if local == "srcset" {
                srcset::urls(&attribute.value).for_each(|url| visit(attribute.position, url));
            } else {
                visit(
                    attribute.position,
                    attribute.value.trim_matches(xml::is_whitespace),
                );
            }
        }
    }
    let is_text = TEXT_REFERENCES
        .iter()
        .any(|&local| name.is(Some(QTI), local));
    for node in content {
        match node {
            Node::Text { text, position } if is_text => {
                visit(*position, text.trim_matches(xml::is_whitespace));
            }
            Node::Element(element) => visit_asset_references(element, visit),
            Node::Text { .. } => {}
        }
    }
}

/// A part of a model that holds asset references, in document order.
trait References {
    /// Passes each reference to `collect`, as naming `kind`.
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>));

    /// Replaces each reference, as naming `kind`, with what `rewrite`
    /// returns for it.
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String);
}

impl References for String {
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
        collect(AssetHref {
            href: self.trim_matches(xml::is_whitespace),
            kind,
        });
    }

    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        *self = rewrite_reference(self, |href| rewrite(AssetHref { href, kind }));
    }
}

/// `written`, a reference, with the reference replaced by what `rewrite`
/// returns for it, and the XML whitespace around it kept. The value of an
/// `xs:anyURI` is the text written with its whitespace collapsed, so that
/// "leading and trailing #x20's are removed" (XML Schema Part 2, section
/// 4.3.6).
fn rewrite_reference(written: &str, rewrite: impl FnOnce(&str) -> String) -> String {
    let href = written.trim_matches(xml::is_whitespace);
    let start = written.len() - written.trim_start_matches(xml::is_whitespace).len();
    let end = start + href.len();
    format!("{}{}{}", &written[..start], rewrite(href), &written[end..])
}

impl<T: References> References for Option<T> {
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
        if let Some(value) = self {
            value.each(kind, collect);
        }
    }

    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        if let Some(value) = self {
            value.rewrite(kind, rewrite);
        }
    }
}

impl<T: References> References for Vec<T> {
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
        for value in self {
            value.each(kind, collect);
        }
    }

    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        for value in self {
            value.rewrite(kind, rewrite);
        }
    }
}

/// Implements [`References`] for each struct named, by the fields named,
/// in document order.
macro_rules! references {
    ($($type:ident { $($field:ident),+ })+) => {
        $(impl References for $type {
            fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
                $(self.$field.each(kind, collect);)+
            }

            fn rewrite(
                &mut self,
                kind: AssetKind,
                rewrite: &mut impl FnMut(AssetHref<'_>) -> String,
            ) {
                $(self.$field.rewrite(kind, rewrite);)+
            }
        })+
    };
}

references! {
    AssessmentStimulusRef { href }
    Audio { media }
    Calculator { info }
    CompanionMaterialsInfo { calculators, digital_materials }
    FileHref { href }
    FileInfo { file_href, resource_icon }
    Img { src }
    InteractionModule { primary_path, fallback_path }
    InteractionModules { primary_configuration, secondary_configuration, modules }
    MediaAttributes { src }
    Object { data }
    Stylesheet { href }
    Track { src }
    Video { media, poster }
}

impl References for Source {
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
        self.src.each(kind, collect);
        for href in self.srcset.iter().flat_map(|srcset| srcset::urls(srcset)) {
            collect(AssetHref { href, kind });
        }
    }

    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        self.src.rewrite(kind, rewrite);
        if let Some(srcset) = &mut self.srcset {
            *srcset = srcset::rewrite(srcset, &mut |href| rewrite(AssetHref { href, kind }));
        }
    }
}

/// The references an element kept as written holds in its own attributes,
/// those of the elements inside it left out.
impl References for ExtensionElement {
    fn each<'a>(&'a self, kind: AssetKind, collect: &mut impl FnMut(AssetHref<'a>)) {
        let namespace = self.namespace.as_deref();
        for attribute in &self.attributes {
            if attribute.namespace.is_some()
                || !holds_reference(namespace, &self.name, &attribute.name)
            {
                continue;
            }
            if attribute.name == "srcset" {
                for href in srcset::urls(&attribute.value) {
                    collect(AssetHref { href, kind });
                }
            } else {
                attribute.value.each(kind, collect);
            }
        }
    }

    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        let namespace = self.namespace.as_deref();
        for attribute in &mut self.attributes {
            if attribute.namespace.is_some()
                || !holds_reference(namespace, &self.name, &attribute.name)
            {
                continue;
            }
            if attribute.name == "srcset" {
                attribute.value = srcset::rewrite(&attribute.value, &mut |href| {
                    rewrite(AssetHref { href, kind })
                });
            } else {
                attribute.value.rewrite(kind, rewrite);
            }
        }
    }
}

/// Passes each reference of `tree`, a tree of MathML or SSML, to `collect`:
/// a walk of the content meets the root of such a tree alone.
fn tree_references<'a>(tree: &'a ExtensionElement, collect: &mut impl FnMut(AssetHref<'a>)) {
    tree.each(AssetKind::File, collect);
    for node in &tree.content {
        if let ExtensionNode::Element(element) = node {
            tree_references(element, collect);
        }
    }
}

/// Replaces each reference of `tree`, a tree of MathML or SSML, with what
/// `rewrite` returns for it.
fn rewrite_tree_references(
    tree: &mut ExtensionElement,
    rewrite: &mut impl FnMut(AssetHref<'_>) -> String,
) {
    tree.rewrite(AssetKind::File, rewrite);
    for node in &mut tree.content {
        if let ExtensionNode::Element(element) = node {
            rewrite_tree_references(element, rewrite);
        }
    }
}

/// Defines [`part_references`] and [`rewrite_part`] over the parts of a
/// body that hold asset references, each with the kind its references
/// name. Every other part holds none: the parts inside it are met as parts
/// of their own.
macro_rules! asset_parts {
    ($($part:ident: $kind:ident,)+) => {
        /// Passes each asset reference `part` holds to `collect`.
        fn part_references<'a>(part: BodyPart<'a>, collect: &mut impl FnMut(AssetHref<'a>)) {
            match part {
                $(BodyPart::$part(part) => part.each(AssetKind::$kind, collect),)+
                BodyPart::Math(tree) | BodyPart::Ssml(tree) => tree_references(tree, collect),
                _ => {}
            }
        }

        /// Replaces each asset reference `part` holds with what `rewrite`
        /// returns for it.
        fn rewrite_part(part: BodyPartMut<'_>, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
            match part {
                $(BodyPartMut::$part(part) => part.rewrite(AssetKind::$kind, rewrite),)+
                BodyPartMut::Math(tree) | BodyPartMut::Ssml(tree) => {
                    rewrite_tree_references(tree, rewrite);
                }
                _ => {}
            }
        }
    };
}

asset_parts! {
    Audio: File,
    ExtensionElement: File,
    FileHref: File,
    Img: File,
    InteractionModules: Module,
    Object: File,
    Source: File,
    Stylesheet: File,
    Track: File,
    Video: File,
}

/// Whether the element `element` may hold a reference to a file named from
/// the document, in any of its attributes.
pub(crate) fn carries_reference(element: &Name) -> bool {
    ASSET_ATTRIBUTES
        .iter()
        .chain(&DOCUMENT_ATTRIBUTES)
        .any(|&(carrier, _)| element.is(Some(QTI), carrier))
}

/// Whether the attribute `attribute`, in no namespace, of the element `local`
/// in `namespace` holds a reference to a file named from the document.
fn holds_reference(namespace: Option<&str>, local: &str, attribute: &str) -> bool {
    holds_asset(namespace, local, attribute)
        || namespace == Some(QTI) && DOCUMENT_ATTRIBUTES.contains(&(local, attribute))
}

/// Whether the attribute `attribute`, in no namespace, of the element `local`
/// in `namespace` holds a reference to an asset named from the document.
fn holds_asset(namespace: Option<&str>, local: &str, attribute: &str) -> bool {
    match namespace {
        Some(QTI) => ASSET_ATTRIBUTES.contains(&(local, attribute)),
        Some(namespace) => VOCABULARY_REFERENCES.contains(&(namespace, local, attribute)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test::{SectionAssembly, SectionMember};

    /// An item that holds each reference to a file named from it once, but
    /// for an image, and a module location, which is not one.
    const ITEM: &str = r#"
        <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="mars" title="Mars" time-dependent="false">
          <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
          <qti-assessment-stimulus-ref identifier="passage" href="passages/mars.xml"/>
          <qti-companion-materials-info>
            <qti-digital-material><qti-file-href>maps/mars.png</qti-file-href><qti-resource-icon>maps/icon.svg</qti-resource-icon></qti-digital-material>
          </qti-companion-materials-info>
          <qti-stylesheet href="styles/item.css" type="text/css"/>
          <qti-item-body>
            <p><img src="images/phobos.png" alt="Phobos"/></p>
            <audio src="sounds/phobos.mp3"/>
            <video poster="images/deimos.png" src="video/deimos.mp4"><track src="text/deimos.vtt" kind="captions" srclang="en"/></video>
            <video><source src="video/phobos.webm"/></video>
            <p><picture><source srcset="images/phobos-640.png 640w, images/phobos-1280.png 1280w"/><img src="images/phobos-narrow.png" alt="Phobos"/></picture></p>
            <p><object data="images/orbits.svg" type="image/svg+xml"/></p>
            <p><m3:math xmlns:m3="http://www.w3.org/1998/Math/MathML" altimg="images/kepler.png"><m3:mi><m3:mglyph src="images/earth.png" alt="Earth"/></m3:mi></m3:math></p>
            <p><ssml:speak xmlns:ssml="http://www.w3.org/2001/10/synthesis" version="1.1" xml:lang="en"><ssml:lexicon uri="speech/moons.pls" xml:id="moons"/><ssml:audio src="speech/phobos.wav">Phobos</ssml:audio></ssml:speak></p>
            <qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge">
              <qti-interaction-modules>
                <qti-interaction-module id="fuelGauge" primary-path="modules/fuel-gauge.js"/>
              </qti-interaction-modules>
              <qti-interaction-markup><div class="gauge"/><template><img src="images/gauge.png" alt="Gauge"/><picture><source srcset="images/gauge-2.png 2x"/></picture></template></qti-interaction-markup>
            </qti-portable-custom-interaction>
          </qti-item-body>
          <qti-catalog-info>
            <qti-catalog id="mars">
              <qti-card support="spoken"><qti-file-href mime-type="audio/mpeg">audio/mars.mp3</qti-file-href></qti-card>
            </qti-catalog>
          </qti-catalog-info>
          <qti-response-processing template="https://example.org/fuel" template-location="templates/fuel.xml"/>
        </qti-assessment-item>"#;

    /// A section document that holds a reference to a file named from it in
    /// each place a section can: its rubric block, an item reference, a
    /// section reference, and the files of an adaptive section inside it.
    const SECTION: &str = r#"
        <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="moons" title="Moons" visible="true">
          <qti-rubric-block view="candidate">
            <qti-content-body><p><img src="images/moons.png" alt="Moons"/></p></qti-content-body>
          </qti-rubric-block>
          <qti-assessment-item-ref identifier="I1" href="items/phobos.xml"/>
          <qti-assessment-section-ref identifier="S2" href="sections/deimos.xml"/>
        </qti-assessment-section>"#;

    /// An adaptive section document, which holds item references alone.
    const ADAPTIVE_SECTION: &str = r#"
        <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="S3" title="Adaptive" visible="true">
          <qti-adaptive-selection>
            <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
            <qti-adaptive-settings-ref identifier="settings" href="cat/settings.json"/>
            <qti-usagedata-ref identifier="usage" href="cat/usage.xml"/>
            <qti-metadata-ref identifier="metadata" href="cat/metadata.xml"/>
          </qti-adaptive-selection>
          <qti-assessment-item-ref identifier="I2" href="items/titan.xml"/>
        </qti-assessment-section>"#;

    /// Rewrites the references of `element` and of the elements inside it.
    fn rewrite_tree(element: &mut Element, rewrite: &mut impl FnMut(&str) -> String) {
        rewrite_file_references(element, &mut *rewrite);
        for node in &mut element.content {
            if let Node::Element(child) = node {
                rewrite_tree(child, rewrite);
            }
        }
    }

    /// The references [`rewrite_file_references`] finds in `text`, sorted.
    fn found(text: &str) -> Vec<String> {
        let mut tree = xml::parse(text).expect("the document parses");
        let mut references = Vec::new();
        rewrite_tree(&mut tree, &mut |reference| {
            references.push(reference.to_owned());
            reference.to_owned()
        });
        references.sort_unstable();
        references
    }

    /// The references of `section`, and of the sections inside it, to an
    /// item, a section, or a file of an adaptive section.
    fn member_references<'s>(section: &'s AssessmentSection, references: &mut Vec<&'s str>) {
        if let SectionAssembly::Adaptive(selection) = &section.assembly {
            let files = [
                &selection.adaptive_settings_ref,
                &selection.usagedata_ref,
                &selection.metadata_ref,
            ];
            references.extend(files.into_iter().flatten().map(|file| file.href.as_str()));
        }
        for member in &section.members {
            match member {
                SectionMember::ItemRef(item_ref) => references.push(&item_ref.href),
                SectionMember::SectionRef(section_ref) => references.push(&section_ref.href),
                SectionMember::Section(inner) => member_references(inner, references),
                SectionMember::Include(_) => {}
            }
        }
    }

    #[test]
    fn the_file_references_of_an_item_tree_are_those_of_the_model() {
        let item = AssessmentItem::read(ITEM).expect("the item reads");
        let mut modeled: Vec<&str> = item
            .asset_references()
            .iter()
            .filter(|reference| reference.kind != AssetKind::Module)
            .map(|reference| reference.href)
            .collect();
        let processing = item.response_processing.as_ref();
        modeled.extend(processing.and_then(|processing| processing.template_location.as_deref()));
        modeled.sort_unstable();
        assert_eq!(found(ITEM), modeled);
        assert!(
            modeled.contains(&"images/phobos-1280.png"),
            "each image candidate is a reference"
        );
    }

    #[test]
    fn the_file_references_of_a_section_tree_are_those_of_the_model() {
        for text in [SECTION, ADAPTIVE_SECTION] {
            let section = AssessmentSection::read(text).expect("the section reads");
            let mut modeled: Vec<&str> = section
                .asset_references()
                .iter()
                .map(|reference| reference.href)
                .collect();
            member_references(&section, &mut modeled);
            modeled.sort_unstable();
            assert_eq!(found(text), modeled);
        }
    }

    #[test]
    fn the_whitespace_around_a_reference_is_kept_outside_it() {
        let text = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
          <qti-item-body><p><img src=" images/mars.png " alt="Mars"/></p></qti-item-body>
          <qti-catalog-info>
            <qti-catalog id="mars">
              <qti-card support="braille"><qti-file-href mime-type="text/plain">
                braille/mars.brf
              </qti-file-href></qti-card>
            </qti-catalog>
          </qti-catalog-info>
        </qti-assessment-item>"#;
        let mut item = AssessmentItem::read(text).expect("the item reads");
        let listed: Vec<String> = item
            .asset_references()
            .iter()
            .map(|reference| reference.href.to_owned())
            .collect();
        assert_eq!(listed, ["images/mars.png", "braille/mars.brf"]);
        item.rewrite_asset_references(|reference| format!("mars/{}", reference.href));
        let mut tree = xml::parse(text).expect("the item is well-formed");
        let mut met = Vec::new();
        rewrite_tree(&mut tree, &mut |reference| {
            met.push(reference.to_owned());
            format!("mars/{reference}")
        });
        assert_eq!(met, listed);
        let body = tree.elements().next().expect("the item has a body");
        let img = body
            .elements()
            .flat_map(Element::elements)
            .next()
            .expect("the paragraph holds an image");
        let src = img.attribute(None, "src").map(|src| src.value.as_str());
        assert_eq!(src, Some(" mars/images/mars.png "));
        let hrefs: Vec<String> = item
            .asset_references()
            .iter()
            .map(|reference| reference.href.to_owned())
            .collect();
        assert_eq!(hrefs, ["mars/images/mars.png", "mars/braille/mars.brf"]);
        assert!(
            item.to_xml().contains("src=\" mars/images/mars.png \""),
            "the whitespace written around the reference is kept"
        );
    }

    #[test]
    fn every_place_that_holds_a_file_reference_is_met() {
        let met = found(ITEM).len() + found(SECTION).len() + found(ADAPTIVE_SECTION).len();
        // Each place holds one reference in the three documents, but for the
        // `src` of `img`, which holds four, a `srcset`, which holds three, and
        // the `href` of an item reference and the text of `qti-file-href`,
        // which hold two each.
        let more = 3 + 2 + 1 + 1;
        assert_eq!(
            met,
            ASSET_ATTRIBUTES.len()
                + DOCUMENT_ATTRIBUTES.len()
                + TEXT_REFERENCES.len()
                + VOCABULARY_REFERENCES.len()
                + more
        );
    }
}
