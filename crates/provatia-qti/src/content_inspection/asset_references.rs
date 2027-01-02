//! The references from a document to the resources it loads: each URL of a
//! stimulus, a companion material, a stylesheet, or its content that names
//! a file or a module; and, in a document as a tree, each reference to a
//! file named from the document.

use crate::catalog::FileHref;
use crate::content::{
    Audio, BodyPartMut, Img, InteractionModule, MediaAttributes, Object, Source, TestRubricBlock,
    Track, Video, Walk,
};
use crate::diagnostics::Position;
use crate::element::read::Reporter;
use crate::extension::{ExtensionElement, ExtensionNode};
use crate::item::{
    AssessmentItem, AssessmentStimulus, AssessmentStimulusRef, Calculator, CompanionMaterialsInfo,
    FileInfo,
};
use crate::simple_types::srcset;
use crate::stylesheet::Stylesheet;
use crate::test::TestFeedback;
use crate::xml::{self, Element, Node, QTI, XLINK};

/// The attributes that hold a reference to an asset named from the document,
/// each with the element that carries it, of QTI, MathML, SSML, HTML, and SVG.
/// They count in every namespace and any case, since what a renderer makes of
/// content kept as written cannot be known. A `srcset` holds a reference in
/// each of its image candidates.
const ASSET_ATTRIBUTES: [(&str, &str); 18] = [
    ("audio", "src"),
    ("feImage", "href"),
    ("image", "href"),
    ("img", "src"),
    ("img", "srcset"),
    ("input", "src"),
    ("lexicon", "uri"),
    ("link", "href"),
    ("math", "altimg"),
    ("mglyph", "src"),
    ("object", "data"),
    ("qti-stylesheet", "href"),
    ("source", "src"),
    ("source", "srcset"),
    ("track", "src"),
    ("use", "href"),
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

/// The number of assets and stimuli a document may refer to, a reference
/// counted each time it is written, since whoever opens the content is sent
/// a URL for each. No document of the `qti-examples` corpus refers to more
/// than 35.
const MAX_ASSETS: usize = 1_000;

/// What an asset reference names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// A file named from the document: a shared stimulus, a companion
    /// material or its icon, a stylesheet, an image, a sound, a video, a text
    /// track, an object's data, or an image, a sound, or a video of a catalog
    /// card.
    File,
    /// A file of a catalog card that is of another media type, named from the
    /// document, such as braille, which a candidate saves under its name.
    Download,
    /// A module configuration of a portable custom interaction, named from the
    /// root of the package.
    ModuleConfiguration,
    /// A location from which a portable custom interaction loads a module,
    /// named from the root of the package, which may leave out the extension
    /// `.js` of its file. A module may name a fallback location, and content
    /// may write a location as an absolute URL, so a location need not name a
    /// file: "Portable custom interaction modules" and "Module locations are
    /// files of the package" in `specs/qti/content-packages` state when a
    /// module resolves.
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
    /// Rewrites each of the item's asset references, in document order, to
    /// what `rewrite` returns for it, given as written with what it names:
    /// those [`visit_asset_references`] meets and the `href` of each stimulus
    /// reference, named from the item; and the configurations and module paths
    /// of a portable custom interaction, named from the root of the package
    /// (interpretation INT-026 of the conformance suite).
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.stimulus_refs.rewrite(AssetKind::File, &mut rewrite);
        self.companion_materials_info
            .rewrite(AssetKind::File, &mut rewrite);
        self.walk_mut(&mut |part| rewrite_part(part, &mut rewrite));
    }
}

impl AssessmentStimulus {
    /// Rewrites each of the stimulus's asset references, as
    /// [`AssessmentItem::rewrite_asset_references`] does those of an item.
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
    /// let xml = stimulus.to_xml();
    /// assert!(xml.contains(r#"href="/assets/styles/passage.css""#), "{xml}");
    /// assert!(xml.contains(r#"src="/assets/images/mars.png""#), "{xml}");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn rewrite_asset_references(&mut self, mut rewrite: impl FnMut(AssetHref<'_>) -> String) {
        self.walk_mut(&mut |part| rewrite_part(part, &mut rewrite));
    }
}

impl TestRubricBlock {
    /// Rewrites each asset reference of the rubric block, of its stylesheets,
    /// its content, and its catalog, as
    /// [`AssessmentItem::rewrite_asset_references`] does those of an item.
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
    /// Rewrites each asset reference of the feedback, of its stylesheets, its
    /// content, and its catalog, as
    /// [`AssessmentItem::rewrite_asset_references`] does those of an item.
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
/// document as a tree, so that whoever moves it, or empties the `xml:base`
/// it stands under, can name from there the files it names; the elements
/// inside it are kept. The references of a document are those
/// [`visit_asset_references`] meets; the `href` of each stimulus, item, and
/// section reference and of the settings, usage data, and metadata of an
/// adaptive section; and the `template-location` of response processing. A
/// module location is named from the root of the package, as interpretation
/// INT-026 of the conformance suite reads it, and is kept.
pub fn rewrite_file_references(element: &mut Element, mut rewrite: impl FnMut(&str) -> String) {
    let Element {
        name,
        attributes,
        content,
        ..
    } = element;
    for attribute in attributes.iter_mut() {
        let xml::Name { namespace, local } = &attribute.name;
        if !holds_reference(&name.local, (namespace.as_deref(), local), &attribute.value) {
            continue;
        }
        attribute.value = if attribute.name.local == "srcset" {
            srcset::rewrite(&attribute.value, &mut rewrite)
        } else {
            rewrite_reference(&attribute.value, &mut rewrite)
        };
    }
    if !TEXT_REFERENCES.contains(&name.local.as_str()) {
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
/// inside it hold, with where it is written: the files and icons of companion
/// materials; the `href` of a stylesheet and of a card's file; the `src` of an
/// image, an audio, a video, a source, and a track, the URL of each image
/// candidate of the `srcset` of a source, the `poster` of a video, and the
/// `data` of an object; in MathML and SSML the image of a `math` and an
/// `mglyph`, the `src` of an `audio`, and the `uri` of a `lexicon`; and what
/// HTML and SVG kept as written load besides.
///
/// ```
/// use provatia_qti::{visit_asset_references, xml};
///
/// let stimulus = xml::parse(r#"
///     <qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="passage" title="The red planet">
///       <qti-stylesheet href="styles/passage.css" type="text/css"/>
///       <qti-stimulus-body><p><img src="images/mars.png" alt="Mars"/></p></qti-stimulus-body>
///     </qti-assessment-stimulus>"#)?;
/// let mut hrefs = Vec::new();
/// visit_asset_references(&stimulus, &mut |_, href| hrefs.push(href));
/// assert_eq!(hrefs, ["styles/passage.css", "images/mars.png"]);
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
pub fn visit_asset_references<'e>(element: &'e Element, visit: &mut impl FnMut(Position, &'e str)) {
    let Element {
        name,
        attributes,
        content,
        ..
    } = element;
    for attribute in attributes {
        let local = attribute.name.local.as_str();
        let named = (attribute.name.namespace.as_deref(), local);
        if holds_asset(&name.local, named, &attribute.value) {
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
    let is_text = TEXT_REFERENCES.contains(&name.local.as_str());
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

/// Reports the reference past [`MAX_ASSETS`] of the document whose root is
/// `root`, if there is one: to a stimulus, or to an asset that
/// [`visit_asset_references`] meets.
pub(crate) fn check_assets(reporter: &mut Reporter, root: &Element) {
    let mut count = 0;
    let mut refer = |position| {
        count += 1;
        if count == MAX_ASSETS + 1 {
            reporter.report(
                position,
                "the document refers to more than 1,000 assets and stimuli, \
                 each image of a srcset counted",
            );
        }
    };
    root.elements()
        .filter(|child| child.name.is(Some(QTI), "qti-assessment-stimulus-ref"))
        .for_each(|stimulus| refer(stimulus.position));
    visit_asset_references(root, &mut |position, _| refer(position));
}

/// A part of a model that holds asset references.
trait References {
    /// Replaces each reference, in document order and as naming `kind`, with
    /// what `rewrite` returns for it.
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String);
}

impl References for String {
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
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        if let Some(value) = self {
            value.rewrite(kind, rewrite);
        }
    }
}

impl<T: References> References for Vec<T> {
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        for value in self {
            value.rewrite(kind, rewrite);
        }
    }
}

/// Implements [`References`] for each struct named, by the fields named, in
/// document order.
macro_rules! references {
    ($($type:ident { $($field:ident),+ })+) => {
        $(impl References for $type {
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
    MediaAttributes { src }
    Object { data }
    Stylesheet { href }
    Track { src }
    Video { media, poster }
}

impl References for Source {
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        self.src.rewrite(kind, rewrite);
        if let Some(srcset) = &mut self.srcset {
            *srcset = srcset::rewrite(srcset, &mut |href| rewrite(AssetHref { href, kind }));
        }
    }
}

/// The references an element kept as written holds in its own attributes and
/// text, those of the elements inside it left out.
impl References for ExtensionElement {
    fn rewrite(&mut self, kind: AssetKind, rewrite: &mut impl FnMut(AssetHref<'_>) -> String) {
        for attribute in &mut self.attributes {
            let named = (attribute.namespace.as_deref(), attribute.name.as_str());
            if !holds_reference(&self.name, named, &attribute.value) {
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
        if TEXT_REFERENCES.contains(&self.name.as_str()) {
            for node in &mut self.content {
                if let ExtensionNode::Text(text) = node {
                    text.rewrite(kind, rewrite);
                }
            }
        }
    }
}

/// Replaces each reference of `tree`, a tree of MathML or SSML, with what
/// `rewrite` returns for it: a walk of the content meets the root of such a
/// tree alone.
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

/// What the file `card` of a catalog card is to whoever opens the document.
fn card_file(card: &FileHref) -> AssetKind {
    let media_type = card.mime_type.as_str();
    if ["image/", "audio/", "video/"]
        .iter()
        .any(|shown| media_type.starts_with(shown))
    {
        AssetKind::File
    } else {
        AssetKind::Download
    }
}

/// Replaces each asset reference `part` holds with what `rewrite` returns for
/// it. A part of another kind holds none: the parts inside it are met as parts
/// of their own.
pub(super) fn rewrite_part(
    part: BodyPartMut<'_>,
    rewrite: &mut impl FnMut(AssetHref<'_>) -> String,
) {
    let file = AssetKind::File;
    match part {
        BodyPartMut::Audio(audio) => audio.rewrite(file, rewrite),
        BodyPartMut::ExtensionElement(element) => element.rewrite(file, rewrite),
        BodyPartMut::FileHref(card) => card.rewrite(card_file(card), rewrite),
        BodyPartMut::Img(image) => image.rewrite(file, rewrite),
        BodyPartMut::InteractionModules(modules) => {
            let configuration = AssetKind::ModuleConfiguration;
            modules
                .primary_configuration
                .rewrite(configuration, rewrite);
            modules
                .secondary_configuration
                .rewrite(configuration, rewrite);
            modules.modules.rewrite(AssetKind::Module, rewrite);
        }
        BodyPartMut::Math(tree) | BodyPartMut::Ssml(tree) => rewrite_tree_references(tree, rewrite),
        BodyPartMut::Object(object) => object.rewrite(file, rewrite),
        BodyPartMut::Source(source) => source.rewrite(file, rewrite),
        BodyPartMut::Stylesheet(stylesheet) => stylesheet.rewrite(file, rewrite),
        BodyPartMut::Track(track) => track.rewrite(file, rewrite),
        BodyPartMut::Video(video) => video.rewrite(file, rewrite),
        _ => {}
    }
}

/// Whether an element named `element` may hold a reference to a file named
/// from the document, in any of its attributes.
pub(crate) fn carries_reference(element: &str) -> bool {
    ASSET_ATTRIBUTES
        .iter()
        .chain(&DOCUMENT_ATTRIBUTES)
        .any(|(carrier, _)| *carrier == element)
}

/// Whether the attribute `named`, by its namespace and its name, with `value`,
/// of an element named `element` holds a reference to a file named from the
/// document.
fn holds_reference(element: &str, named: (Option<&str>, &str), value: &str) -> bool {
    holds_asset(element, named, value)
        || named.0.is_none() && DOCUMENT_ATTRIBUTES.contains(&(element, named.1))
}

/// Whether the attribute `named`, by its namespace and its name, with `value`,
/// of an element named `element` holds a reference to an asset named from the
/// document.
fn holds_asset(element: &str, (namespace, name): (Option<&str>, &str), value: &str) -> bool {
    // As `<use href="#cap"/>` names a part of the drawing it stands in.
    let is_own_part = matches!(element, "feImage" | "use") && value.starts_with('#');
    let is_held = |(carrier, attribute): &(&str, &str)| {
        carrier.eq_ignore_ascii_case(element) && attribute.eq_ignore_ascii_case(name)
    };
    matches!(namespace, None | Some(XLINK)) && !is_own_part && ASSET_ATTRIBUTES.iter().any(is_held)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An item that holds each reference to a file named from it once, but
    /// for an image, and a module location, which is not one.
    const ITEM: &str = r##"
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
              <qti-interaction-markup><div class="gauge"/><template><img src="images/gauge.png" srcset="images/gauge-3.png 3x" alt="Gauge"/><picture><source srcset="images/gauge-2.png 2x"/></picture><input type="image" src="images/dial.png"/><link rel="stylesheet" href="styles/gauge.css"/><h:IMG xmlns:h="http://www.w3.org/1999/xhtml" SRC="images/scale.png"/><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><filter id="worn"><feImage href="images/scratches.png"/></filter><image xlink:href="images/needle.png"/><use href="images/parts.svg#cap"/><use href="#worn"/></svg></template></qti-interaction-markup>
            </qti-portable-custom-interaction>
          </qti-item-body>
          <qti-catalog-info>
            <qti-catalog id="mars">
              <qti-card support="spoken"><qti-file-href mime-type="audio/mpeg">audio/mars.mp3</qti-file-href></qti-card>
            </qti-catalog>
          </qti-catalog-info>
          <qti-response-processing template="https://example.org/fuel" template-location="templates/fuel.xml"/>
        </qti-assessment-item>"##;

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

    #[test]
    fn the_file_references_of_an_item_tree_are_those_of_the_model() {
        let mut item = AssessmentItem::read(ITEM).expect("the item reads");
        let mut modeled = Vec::new();
        item.rewrite_asset_references(|reference| {
            if reference.kind != AssetKind::Module {
                modeled.push(reference.href.to_owned());
            }
            reference.href.to_owned()
        });
        let processing = item.response_processing;
        modeled.extend(processing.and_then(|processing| processing.template_location));
        modeled.sort_unstable();
        assert_eq!(found(ITEM), modeled);
        assert!(
            modeled.contains(&"images/phobos-1280.png".to_owned()),
            "each image candidate is a reference"
        );
    }

    #[test]
    fn the_file_references_of_a_section_tree_are_its_images_members_and_adaptive_files() {
        assert_eq!(
            found(SECTION),
            [
                "images/moons.png",
                "items/phobos.xml",
                "sections/deimos.xml"
            ]
        );
        assert_eq!(
            found(ADAPTIVE_SECTION),
            [
                "cat/metadata.xml",
                "cat/settings.json",
                "cat/usage.xml",
                "items/titan.xml"
            ]
        );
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
        let mut listed = Vec::new();
        item.rewrite_asset_references(|reference| {
            listed.push(reference.href.to_owned());
            format!("mars/{}", reference.href)
        });
        assert_eq!(listed, ["images/mars.png", "braille/mars.brf"]);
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
        assert!(
            item.to_xml().contains("src=\" mars/images/mars.png \""),
            "the whitespace written around the reference is kept"
        );
    }

    #[test]
    fn every_place_that_holds_a_file_reference_is_met() {
        let met = found(ITEM).len() + found(SECTION).len() + found(ADAPTIVE_SECTION).len();
        // Each place holds one reference in the three documents, but for the
        // `src` of `img`, which holds five, the `srcset` of `source`, which
        // holds three, and the `href` of an item reference, the text of
        // `qti-file-href`, and the `src` of `audio`, which hold two each.
        let more = 4 + 2 + 1 + 1 + 1;
        assert_eq!(
            met,
            ASSET_ATTRIBUTES.len() + DOCUMENT_ATTRIBUTES.len() + TEXT_REFERENCES.len() + more
        );
    }
}
