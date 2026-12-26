//! Asset references: every URL by which an item loads a file or a module is
//! listed and rewritten, wherever the item holds it.

use provatia_qti::{AssessmentItem, AssetKind};

use crate::catalog::CATALOG;
use crate::content::FEEDBACK;

/// An item that refers to a resource through each field that names one: a
/// stimulus, companion materials, a vendor's element among them, a
/// stylesheet, an audio with a source and a track, a picture, a media
/// interaction's video, a graphic interaction's object, a portable custom
/// interaction's modules, a recording and a braille file of a catalog, and an
/// image of modal feedback.
const ASSETS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="assets" title="Mars" time-dependent="false">
  <qti-response-declaration identifier="BRIEFING" cardinality="single" base-type="integer"/>
  <qti-response-declaration identifier="MOON" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-assessment-stimulus-ref identifier="passage" href="passages/mars.xml"/>
  <qti-companion-materials-info>
    <qti-calculator>
      <qti-calculator-type>basic</qti-calculator-type>
      <qti-description>A calculator</qti-description>
      <qti-calculator-info><qti-file-href>tools/calculator.html</qti-file-href></qti-calculator-info>
    </qti-calculator>
    <qti-digital-material><qti-file-href>maps/mars.png</qti-file-href><qti-resource-icon>maps/icon.svg</qti-resource-icon></qti-digital-material>
    <v:globe xmlns:v="urn:example:vendor"><img src="maps/globe.png" alt="A globe"/><qti-file-href>maps/globe.glb</qti-file-href></v:globe>
  </qti-companion-materials-info>
  <qti-stylesheet href="styles/item.css" type="text/css"/>
  <qti-item-body>
    <div><audio src="audio/intro.mp3"><source src="audio/intro.ogg" type="audio/ogg"/><track src="audio/intro.vtt"/></audio></div>
    <p><picture><source srcset="images/mars-large.png"/><img src="images/mars.png" alt="Mars"/></picture></p>
    <qti-media-interaction response-identifier="BRIEFING" autostart="false">
      <video poster="images/briefing.png" width="320" height="240"><source src="video/briefing.mp4" type="video/mp4"/></video>
    </qti-media-interaction>
    <qti-hotspot-interaction response-identifier="MOON">
      <object data="images/moons.svg" type="image/svg+xml"/>
      <qti-hotspot-choice identifier="PHOBOS" shape="circle" coords="10,10,5"/>
    </qti-hotspot-interaction>
    <qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge">
      <qti-interaction-modules primary-configuration="modules/module_resolution.js">
        <qti-interaction-module id="fuelGauge" primary-path="modules/fuel-gauge.js" fallback-path="https://example.org/fuel-gauge"/>
      </qti-interaction-modules>
      <qti-interaction-markup><div class="gauge"/></qti-interaction-markup>
    </qti-portable-custom-interaction>
  </qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="mars">
      <qti-card support="spoken"><qti-file-href mime-type="audio/mpeg">audio/mars.mp3</qti-file-href></qti-card>
      <qti-card support="braille"><qti-file-href mime-type="text/plain">braille/mars.brf</qti-file-href></qti-card>
    </qti-catalog>
  </qti-catalog-info>
  <qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="A">
    <qti-content-body><img src="images/well-done.png" alt="Well done"/></qti-content-body>
  </qti-modal-feedback>
</qti-assessment-item>
"#;

/// Each asset reference of `item` with what it names, in order.
fn references(item: &AssessmentItem) -> Vec<(String, AssetKind)> {
    let mut met = Vec::new();
    item.clone().rewrite_asset_references(|reference| {
        met.push((reference.href.to_owned(), reference.kind));
        reference.href.to_owned()
    });
    met
}

/// qti/content-model#Too many assets
#[test]
fn a_document_refers_to_at_most_1000_assets_and_stimuli() {
    let item = |images: usize| {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-assessment-stimulus-ref identifier="s" href="s.xml"/><qti-item-body><p><picture><source srcset="{}"/>
<img src="mars.png" alt="Mars"/></picture></p></qti-item-body></qti-assessment-item>"#,
            vec!["mars.png"; images].join(", ")
        ))
    };
    item(998).expect("the stimulus, the images of the srcset, and the img are 1,000");
    assert_eq!(
        item(999).expect_err("one more is refused").to_string(),
        "2:6: the document refers to more than 1,000 assets and stimuli, each image of a srcset counted"
    );
}

/// The URL of each asset reference of `item`, in order.
fn hrefs(item: &AssessmentItem) -> Vec<String> {
    references(item).into_iter().map(|(href, _)| href).collect()
}

#[test]
fn every_field_that_loads_a_resource_is_an_asset_reference() {
    let mut item = AssessmentItem::read(ASSETS).expect("the item reads");
    let of = |kind| move |href: &str| (href.to_owned(), kind);
    let (file, module) = (of(AssetKind::File), of(AssetKind::Module));
    let written = [
        file("passages/mars.xml"),
        file("tools/calculator.html"),
        file("maps/mars.png"),
        file("maps/icon.svg"),
        file("maps/globe.png"),
        file("maps/globe.glb"),
        of(AssetKind::Stylesheet)("styles/item.css"),
        file("audio/intro.mp3"),
        file("audio/intro.ogg"),
        file("audio/intro.vtt"),
        file("images/mars-large.png"),
        file("images/mars.png"),
        file("images/briefing.png"),
        file("video/briefing.mp4"),
        file("images/moons.svg"),
        of(AssetKind::ModuleConfiguration)("modules/module_resolution.js"),
        module("modules/fuel-gauge.js"),
        module("https://example.org/fuel-gauge"),
        file("audio/mars.mp3"),
        of(AssetKind::Download)("braille/mars.brf"),
        file("images/well-done.png"),
    ];
    assert_eq!(references(&item), written);
    item.rewrite_asset_references(|reference| format!("/assets/{}", reference.href));
    let rewritten = written.map(|(href, kind)| (format!("/assets/{href}"), kind));
    assert_eq!(references(&item), rewritten);
}

#[test]
fn each_image_candidate_of_a_srcset_is_an_asset_reference_of_its_own() {
    let mut item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
  <qti-item-body>
    <p><picture>
      <source srcset="images/mars-640.png 640w, images/mars-1280.png 1280w" sizes="50vw"/>
      <source srcset="images/mars.png 1x, images/mars@2x.png 2x" media="(orientation: portrait)"/>
      <img src="images/mars.png" alt="Mars"/>
    </picture></p>
  </qti-item-body>
</qti-assessment-item>"#,
    )
    .expect("the item reads");
    assert_eq!(
        hrefs(&item),
        [
            "images/mars-640.png",
            "images/mars-1280.png",
            "images/mars.png",
            "images/mars@2x.png",
            "images/mars.png",
        ]
    );
    item.rewrite_asset_references(|reference| format!("/assets/{}", reference.href));
    let written = item.to_xml();
    for srcset in [
        r#"srcset="/assets/images/mars-640.png 640w, /assets/images/mars-1280.png 1280w""#,
        r#"srcset="/assets/images/mars.png 1x, /assets/images/mars@2x.png 2x""#,
    ] {
        assert!(written.contains(srcset), "{written}");
    }
}

#[test]
fn the_stylesheets_and_images_of_feedback_and_rubric_blocks_are_asset_references() {
    let mut item = AssessmentItem::read(FEEDBACK).expect("the item reads");
    let references = [
        "rubric.css",
        "feedback.css",
        "orbit.png",
        "template.css",
        "modal.css",
        "mars.png",
    ];
    assert_eq!(hrefs(&item), references);
    item.rewrite_asset_references(|reference| format!("assets/{}", reference.href));
    let rewritten: Vec<String> = references
        .iter()
        .map(|reference| format!("assets/{reference}"))
        .collect();
    assert_eq!(hrefs(&item), rewritten);
}

#[test]
fn the_files_of_the_catalogs_of_feedback_and_template_blocks_are_asset_references() {
    let catalog = |name: &str| {
        format!(
            r#"<qti-catalog-info><qti-catalog id="{name}"><qti-card support="spoken"><qti-file-href mime-type="audio/mpeg">audio/{name}.mp3</qti-file-href></qti-card></qti-catalog></qti-catalog-info>"#
        )
    };
    let mut item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="UNIT" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="RIGHT" show-hide="show"><qti-content-body><p data-catalog-idref="feedback">Right.</p></qti-content-body>{feedback}</qti-feedback-block>
    <qti-template-block template-identifier="UNIT" identifier="KM" show-hide="show"><qti-content-body><p data-catalog-idref="template">In kilometres.</p></qti-content-body>{template}</qti-template-block>
  </qti-item-body>
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="RIGHT" show-hide="show"><qti-content-body><p data-catalog-idref="modal">Well done.</p></qti-content-body>{modal}</qti-modal-feedback>
</qti-assessment-item>"#,
        feedback = catalog("feedback"),
        template = catalog("template"),
        modal = catalog("modal"),
    ))
    .expect("the item reads");
    let references = [
        "audio/feedback.mp3",
        "audio/template.mp3",
        "audio/modal.mp3",
    ];
    assert_eq!(hrefs(&item), references);
    item.rewrite_asset_references(|reference| format!("/assets/{}", reference.href));
    let rewritten: Vec<String> = references
        .iter()
        .map(|reference| format!("/assets/{reference}"))
        .collect();
    assert_eq!(hrefs(&item), rewritten);
}

#[test]
fn the_files_of_a_catalog_are_asset_references() {
    let item = AssessmentItem::read(CATALOG).expect("the item reads");
    assert_eq!(
        hrefs(&item),
        [
            "mars-asl.mp4",
            "mars-asl.png",
            "mars-asl.mp4",
            "mars-de.mp3"
        ]
    );
}
