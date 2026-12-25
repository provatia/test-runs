//! Interactions: items written to carry every attribute of the interactions
//! pass the round-trip check; each kind is described; and content an
//! interaction may not hold where it stands is rejected.

use provatia_qti::content::BodyPart;
use provatia_qti::{AssessmentItem, ExtensionNode, InteractionKind};

use crate::support;

/// An item holding each simple and text-based interaction, with every
/// attribute the QTI 3.0.1 XSD declares for the interactions and their
/// choices.
const SIMPLE_AND_TEXT_BASED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="The planets" time-dependent="false">
  <qti-response-declaration identifier="RIVALS" cardinality="multiple" base-type="pair"/>
  <qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="directedPair"/>
  <qti-response-declaration identifier="GAPS" cardinality="multiple" base-type="directedPair"/>
  <qti-response-declaration identifier="ERROR" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="DISTANCE" cardinality="ordered" base-type="identifier"/>
  <qti-response-declaration identifier="ESSAY" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="COUNT" cardinality="single" base-type="integer"/>
  <qti-response-declaration identifier="ESSAY_TEXT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="COUNT_TEXT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="COLOR" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="SHOWN" cardinality="multiple" base-type="identifier"/>
  <qti-item-body>
    <qti-associate-interaction response-identifier="RIVALS" shuffle="true" max-associations="2" min-associations="1" id="rivals" class="pairs">
      <qti-prompt>Pair the planets of similar size.</qti-prompt>
      <qti-simple-associable-choice identifier="Earth" fixed="false" template-identifier="SHOWN" show-hide="hide" match-group="Venus Mars" match-max="1" match-min="1">Earth</qti-simple-associable-choice>
      <qti-simple-associable-choice identifier="Venus" match-max="1">Venus</qti-simple-associable-choice>
    </qti-associate-interaction>
    <qti-match-interaction response-identifier="MOONS" shuffle="false" max-associations="0" min-associations="2" data-min-selections-message="Match two moons" data-max-selections-message="Too many" data-first-column-header="Moon">
      <qti-simple-match-set id="moons" data-kind="moon">
        <qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice>
        <qti-simple-associable-choice identifier="Io" match-max="1">Io</qti-simple-associable-choice>
      </qti-simple-match-set>
      <qti-simple-match-set>
        <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
        <qti-simple-associable-choice identifier="Jupiter" match-max="0">Jupiter</qti-simple-associable-choice>
      </qti-simple-match-set>
    </qti-match-interaction>
    <qti-gap-match-interaction response-identifier="GAPS" shuffle="true" min-associations="1" max-associations="2" data-min-selections-message="Fill a gap" data-max-selections-message="Two gaps only" data-choices-container-width="200">
      <qti-gap-text identifier="Red" template-identifier="SHOWN" show-hide="show" match-group="G1" match-max="1" match-min="0">red</qti-gap-text>
      <qti-gap-img identifier="Rings" match-max="1" match-min="0" match-group="G2" object-label="Saturn's rings" top="10" left="20"><img src="rings.png" alt="Rings"/></qti-gap-img>
      <p>Mars is the <qti-gap identifier="G1" template-identifier="SHOWN" show-hide="hide" match-group="Red" required="true"/> planet; Saturn has <qti-gap identifier="G2"/>.</p>
    </qti-gap-match-interaction>
    <qti-hottext-interaction response-identifier="ERROR" max-choices="1" min-choices="1" data-min-selections-message="Select the error" data-max-selections-message="Select one">
      <p>Jupiter <qti-hottext identifier="Wrong" template-identifier="SHOWN" show-hide="show">are</qti-hottext> the largest planet.</p>
    </qti-hottext-interaction>
    <qti-order-interaction response-identifier="DISTANCE" shuffle="true" min-choices="2" max-choices="3" orientation="vertical" data-min-selections-message="Order two" data-max-selections-message="Order three" data-choices-container-width="100">
      <qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice>
      <qti-simple-choice identifier="Venus" fixed="true">Venus</qti-simple-choice>
      <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
    </qti-order-interaction>
    <qti-extended-text-interaction response-identifier="ESSAY" base="10" string-identifier="ESSAY_TEXT" expected-length="400" pattern-mask="[A-Za-z ]+" placeholder-text="Your answer" max-strings="1" min-strings="1" expected-lines="5" format="preformatted" data-patternmask-message="Letters only">
      <qti-prompt>Describe the surface of Mars.</qti-prompt>
    </qti-extended-text-interaction>
    <p>Mars has <qti-text-entry-interaction response-identifier="COUNT" base="10" string-identifier="COUNT_TEXT" expected-length="2" pattern-mask="[0-9]+" placeholder-text="number" format="plain" data-patternmask-message="Digits only"/> moons and is <qti-inline-choice-interaction response-identifier="COLOR" shuffle="true" required="true" min-choices="1" data-min-selections-message="Choose a color" data-prompt="Select"><qti-label>colour</qti-label><qti-inline-choice identifier="Red" fixed="true" template-identifier="SHOWN" show-hide="show">red</qti-inline-choice><qti-inline-choice identifier="Blue">blue</qti-inline-choice></qti-inline-choice-interaction>.</p>
  </qti-item-body>
</qti-assessment-item>
"#;

/// An item holding each graphic interaction, with every attribute the QTI
/// 3.0.1 XSD declares for the interactions, their hotspots, and the stage.
const GRAPHIC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="solar-system" title="The solar system" time-dependent="false">
  <qti-response-declaration identifier="PLANET" cardinality="multiple" base-type="identifier"/>
  <qti-response-declaration identifier="CRATER" cardinality="multiple" base-type="point"/>
  <qti-response-declaration identifier="ORBITS" cardinality="ordered" base-type="identifier"/>
  <qti-response-declaration identifier="NEIGHBOURS" cardinality="multiple" base-type="pair"/>
  <qti-response-declaration identifier="LABELS" cardinality="multiple" base-type="directedPair"/>
  <qti-response-declaration identifier="LANDING" cardinality="multiple" base-type="point"/>
  <qti-template-declaration identifier="SHOWN" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-hotspot-interaction response-identifier="PLANET" min-choices="1" max-choices="2" data-min-selections-message="Select a planet" data-max-selections-message="Two planets only" class="map">
      <qti-prompt>Select the gas giants.</qti-prompt>
      <img src="system.png" alt="The solar system" width="400" height="200"/>
      <qti-hotspot-choice identifier="Jupiter" template-identifier="SHOWN" show-hide="hide" shape="circle" coords="200,100,40" hotspot-label="Jupiter"/>
      <qti-hotspot-choice identifier="Saturn" shape="poly" coords="250,80,290,80,290,120,250,120"/>
      <qti-hotspot-choice identifier="Elsewhere" shape="default" coords="0,0,400,200"/>
    </qti-hotspot-interaction>
    <qti-select-point-interaction response-identifier="CRATER" min-choices="1" max-choices="3">
      <qti-prompt>Mark the largest craters.</qti-prompt>
      <img src="moon.png" alt="The Moon"/>
    </qti-select-point-interaction>
    <qti-graphic-order-interaction response-identifier="ORBITS" min-choices="2" max-choices="2">
      <qti-prompt>Order the planets by distance from the Sun.</qti-prompt>
      <img src="orbits.png" alt="Orbits"/>
      <qti-hotspot-choice identifier="Mercury" shape="rect" coords="10,10,30,30"/>
      <qti-hotspot-choice identifier="Venus" shape="ellipse" coords="50,20,10%,5%"/>
    </qti-graphic-order-interaction>
    <qti-graphic-associate-interaction response-identifier="NEIGHBOURS" min-associations="1" max-associations="2">
      <img src="planets.png" alt="Planets"/>
      <qti-associable-hotspot identifier="Earth" template-identifier="SHOWN" show-hide="show" match-group="Mars Venus" shape="circle" coords="60,60,20" hotspot-label="Earth" match-max="2" match-min="1"/>
      <qti-associable-hotspot identifier="Mars" shape="circle" coords="120,60,15" match-max="1"/>
    </qti-graphic-associate-interaction>
    <qti-graphic-gap-match-interaction response-identifier="LABELS" min-associations="1" max-associations="2" data-min-selections-message="Label a planet" data-max-selections-message="Two labels only" data-choices-container-width="120">
      <qti-prompt>Label the planets.</qti-prompt>
      <img src="unlabelled.png" alt="Unlabelled planets"/>
      <qti-gap-text identifier="Name" match-max="1">Mars</qti-gap-text>
      <qti-gap-img identifier="Flag" match-max="1"><img src="flag.png" alt="A flag"/></qti-gap-img>
      <qti-associable-hotspot identifier="First" shape="rect" coords="0,0,50,50" match-max="1"/>
    </qti-graphic-gap-match-interaction>
    <qti-position-object-stage id="stage" data-scale="1:1000">
      <img src="mars-surface.png" alt="The surface of Mars"/>
      <qti-position-object-interaction response-identifier="LANDING" center-point="15 30" min-choices="1" max-choices="2">
        <img src="lander.png" alt="A lander" width="30" height="60"/>
      </qti-position-object-interaction>
    </qti-position-object-stage>
  </qti-item-body>
</qti-assessment-item>
"#;

/// An item holding a slider, a media, a drawing, an upload, an end attempt,
/// a portable custom, and a custom interaction, with every attribute the QTI
/// 3.0.1 XSD declares for them and the elements of the portable custom
/// interaction.
const OTHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars-mission" title="A mission to Mars" time-dependent="false">
  <qti-response-declaration identifier="DEPTH" cardinality="single" base-type="float"/>
  <qti-response-declaration identifier="BRIEFING" cardinality="single" base-type="integer"/>
  <qti-response-declaration identifier="ROUTE" cardinality="single" base-type="file"/>
  <qti-response-declaration identifier="REPORT" cardinality="single" base-type="file"/>
  <qti-response-declaration identifier="HINT" cardinality="single" base-type="boolean"/>
  <qti-response-declaration identifier="FUEL" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="ORBIT" cardinality="single" base-type="string"/>
  <qti-template-declaration identifier="CAPACITY" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-slider-interaction response-identifier="DEPTH" lower-bound="0" upper-bound="7.5" step="0.5" step-label="true" orientation="vertical" reverse="true">
      <qti-prompt>How deep, in kilometres, is Valles Marineris?</qti-prompt>
    </qti-slider-interaction>
    <qti-media-interaction response-identifier="BRIEFING" autostart="false" min-plays="1" max-plays="2" loop="false" coords="0,0,320,240">
      <qti-prompt>Watch the mission briefing.</qti-prompt>
      <video width="320" height="240"><source src="briefing.mp4" type="video/mp4"/></video>
    </qti-media-interaction>
    <qti-drawing-interaction response-identifier="ROUTE">
      <qti-prompt>Draw the rover's route.</qti-prompt>
      <img src="crater.png" alt="Jezero crater"/>
    </qti-drawing-interaction>
    <qti-upload-interaction response-identifier="REPORT" type="application/pdf text/plain">
      <qti-prompt>Upload your mission report.</qti-prompt>
    </qti-upload-interaction>
    <p>Stuck? <qti-end-attempt-interaction response-identifier="HINT" title="Hint" count-attempt="false"/></p>
    <qti-portable-custom-interaction response-identifier="FUEL" custom-interaction-type-identifier="urn:fdc:example.org:pci:fuel-gauge" module="fuelGauge" data-capacity="100">
      <qti-prompt>Set the fuel for the return journey.</qti-prompt>
      <qti-interaction-modules primary-configuration="modules/module_resolution.js" secondary-configuration="modules/fallback_module_resolution.js">
        <qti-interaction-module id="fuelGauge" primary-path="modules/fuel-gauge.js" fallback-path="modules/fuel-gauge-fallback.js"/>
      </qti-interaction-modules>
      <qti-interaction-markup>
        <div class="gauge"><p>Fuel: <em>0</em> tonnes</p></div>
        <template><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 10"><rect width="100" height="10"/></svg></template>
      </qti-interaction-markup>
      <qti-template-variable template-identifier="CAPACITY"/>
      <qti-context-variable identifier="QTI_CONTEXT"/>
      <qti-stylesheet href="styles/fuel-gauge.css" type="text/css"/>
      <qti-catalog-info><qti-catalog id="fuel"><qti-card support="spoken"><qti-html-content>Set the fuel gauge.</qti-html-content></qti-card></qti-catalog></qti-catalog-info>
    </qti-portable-custom-interaction>
    <qti-custom-interaction response-identifier="ORBIT" xmlns:v="urn:example:vendor" data-engine="orbit-2">
      <v:orbit-plotter planet="Mars"><v:hint>Plot the transfer orbit.</v:hint></v:orbit-plotter>
    </qti-custom-interaction>
  </qti-item-body>
</qti-assessment-item>
"#;

/// The start of an item document that declares the response variable
/// `RESPONSE`, on one line, up to the content of its body.
const DECLARING_RESPONSE: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/><qti-item-body>"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn every_attribute_of_the_simple_and_text_based_interactions_round_trips() {
    let written = support::round_trip(
        "the item of simple and text-based interactions",
        SIMPLE_AND_TEXT_BASED,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item of simple and text-based interactions", written)]);
}

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn every_attribute_of_the_graphic_interactions_round_trips() {
    let written = support::round_trip(
        "the item of graphic interactions",
        GRAPHIC,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item of graphic interactions", written)]);
}

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn every_attribute_of_the_other_interactions_round_trips() {
    let written = support::round_trip(
        "the item of other interactions",
        OTHER,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item of other interactions", written)]);
}

#[test]
fn each_kind_of_interaction_is_described_in_order_of_first_use() {
    let item = AssessmentItem::read(SIMPLE_AND_TEXT_BASED).expect("the item reads");
    assert_eq!(
        support::kinds(&item.describe()),
        [
            InteractionKind::Associate,
            InteractionKind::Match,
            InteractionKind::GapMatch,
            InteractionKind::Hottext,
            InteractionKind::Order,
            InteractionKind::ExtendedText,
            InteractionKind::TextEntry,
            InteractionKind::InlineChoice,
        ]
    );
    let item = AssessmentItem::read(GRAPHIC).expect("the item reads");
    assert_eq!(
        support::kinds(&item.describe()),
        [
            InteractionKind::Hotspot,
            InteractionKind::SelectPoint,
            InteractionKind::GraphicOrder,
            InteractionKind::GraphicAssociate,
            InteractionKind::GraphicGapMatch,
            InteractionKind::PositionObject,
        ]
    );
    let item = AssessmentItem::read(OTHER).expect("the item reads");
    assert_eq!(
        support::kinds(&item.describe()),
        [
            InteractionKind::Slider,
            InteractionKind::Media,
            InteractionKind::Drawing,
            InteractionKind::Upload,
            InteractionKind::EndAttempt,
            InteractionKind::PortableCustom,
            InteractionKind::Custom,
        ]
    );
}

/// qti/content-inspection#Portable custom interactions of two types
#[test]
fn portable_custom_interactions_are_described_by_their_types() {
    let gauge = |response: &str, of_type: &str| {
        format!(
            r#"<qti-portable-custom-interaction response-identifier="{response}" custom-interaction-type-identifier="urn:fdc:example.org:{of_type}" module="gauge"><qti-interaction-markup/></qti-portable-custom-interaction>"#
        )
    };
    let body = [
        gauge("FUEL", "fuel"),
        gauge("HEAT", "heat"),
        gauge("RESERVE", "fuel"),
    ]
    .concat();
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="gauges" title="Gauges" time-dependent="false">
  <qti-response-declaration identifier="FUEL" cardinality="single" base-type="float"/>
  <qti-response-declaration identifier="HEAT" cardinality="single" base-type="float"/>
  <qti-response-declaration identifier="RESERVE" cardinality="single" base-type="float"/>
  <qti-item-body>{body}</qti-item-body>
</qti-assessment-item>"#
    ))
    .expect("the item reads");

    let interactions = item.describe().interactions;

    assert_eq!(
        interactions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [
            "qti-portable-custom-interaction:urn:fdc:example.org:fuel",
            "qti-portable-custom-interaction:urn:fdc:example.org:heat",
        ]
    );
}

/// qti/content-model#Vendor-defined construct
#[test]
fn a_custom_interaction_keeps_its_vendor_defined_content() {
    let item = AssessmentItem::read(OTHER).expect("the item reads");
    let mut contents = Vec::new();
    item.item_body
        .as_ref()
        .expect("the item has a body")
        .visit(|part| {
            if let BodyPart::CustomInteraction(interaction) = part {
                contents.push(&interaction.content);
            }
        });
    let [content] = contents[..] else {
        panic!("the item has one custom interaction")
    };
    let plotter = &content[0];
    assert_eq!(
        (plotter.namespace.as_deref(), plotter.name.as_str()),
        (Some("urn:example:vendor"), "orbit-plotter")
    );
    let ExtensionNode::Element(hint) = &plotter.content[0] else {
        panic!("the plotter holds a hint")
    };
    assert_eq!(
        hint.content,
        [ExtensionNode::Text("Plot the transfer orbit.".to_owned())]
    );
}

#[test]
fn a_slider_bound_below_zero_is_rejected() {
    let body = r#"<qti-slider-interaction response-identifier="RESPONSE" lower-bound="-1" upper-bound="10"/>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            support::column(body, "lower-bound"),
            r#"attribute lower-bound of qti-slider-interaction is "-1"; expected a number of at least 0"#.to_owned()
        )]
    );
}

#[test]
fn a_portable_custom_interaction_needs_its_markup() {
    let body = r#"<qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:gauge" module="gauge"/>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            1,
            "qti-portable-custom-interaction lacks the required element qti-interaction-markup"
                .to_owned()
        )]
    );
}

/// The test of interpretation INT-003 of the conformance suite.
#[test]
fn a_module_with_a_scripting_url_is_rejected() {
    let body = r#"<qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:gauge"><qti-interaction-modules><qti-interaction-module id="gauge" primary-path="javascript:alert(1)"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            support::column(body, "primary-path"),
            r#"attribute primary-path of qti-interaction-module is "javascript:alert(1)"; expected a URL whose scheme is not javascript or vbscript"#.to_owned()
        )]
    );
}

#[test]
fn a_graphic_interaction_needs_its_image() {
    let body = r#"<qti-hotspot-interaction response-identifier="RESPONSE"><qti-hotspot-choice identifier="A" shape="circle" coords="1,2,3"/></qti-hotspot-interaction>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            1,
            "qti-hotspot-interaction needs an img, an object, or a picture".to_owned()
        )]
    );
}

#[test]
fn a_match_interaction_needs_two_sets() {
    let body = r#"<qti-match-interaction response-identifier="RESPONSE"><qti-simple-match-set/></qti-match-interaction>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            1,
            "qti-match-interaction needs two qti-simple-match-set; it holds 1".to_owned()
        )]
    );
}

#[test]
fn a_gap_outside_the_text_of_a_paragraph_is_rejected() {
    let body = r#"<qti-gap-match-interaction response-identifier="RESPONSE"><qti-gap-text identifier="Red" match-max="1">red</qti-gap-text><div><qti-gap identifier="G1"/></div></qti-gap-match-interaction>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            support::column(body, "<qti-gap "),
            "qti-gap is not allowed here in div".to_owned()
        )]
    );
}

#[test]
fn an_inline_interaction_is_rejected_where_only_blocks_may_stand() {
    let body = r#"<qti-text-entry-interaction response-identifier="RESPONSE"/>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            1,
            "qti-text-entry-interaction is not allowed here in qti-item-body".to_owned()
        )]
    );
}

#[test]
fn a_choice_made_of_a_run_of_text_holds_no_interaction() {
    let body = r#"<p><qti-inline-choice-interaction response-identifier="RESPONSE"><qti-inline-choice identifier="Red"><qti-text-entry-interaction response-identifier="RESPONSE"/></qti-inline-choice></qti-inline-choice-interaction></p>"#;
    assert_eq!(
        support::body_diagnostics(DECLARING_RESPONSE, body),
        [(
            support::column(body, "<qti-text-entry-interaction"),
            "qti-text-entry-interaction is not allowed here in qti-inline-choice".to_owned()
        )]
    );
}

/// What `of` reads from the parts of the body `body` of an item whose
/// response `RESPONSE` has the cardinality and base type `declared`.
fn read_from<T>(declared: &str, body: &str, of: fn(BodyPart<'_>) -> Option<T>) -> Vec<T> {
    let (cardinality, base_type) = declared.split_once(' ').expect("both are given");
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="{base_type}"/><qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
    ))
    .unwrap_or_else(|error| panic!("{body}: {error}"));
    let mut read = Vec::new();
    item.item_body
        .expect("the item has a body")
        .visit(|part| read.extend(of(part)));
    read
}

const CHOICE: &str = r#"<qti-simple-choice identifier="Mars">Mars</qti-simple-choice>"#;
const ASSOCIABLE: &str = r#"<qti-simple-associable-choice identifier="Mars" match-max="1">Mars</qti-simple-associable-choice>"#;
const IMAGE: &str = r#"<img src="orbits.png" alt="Orbits"/>"#;
const AREA: &str = r#"<qti-hotspot-choice identifier="Mars" shape="circle" coords="5,5,1"/>"#;
const HOTSPOT: &str =
    r#"<qti-associable-hotspot identifier="Mars" match-max="1" shape="circle" coords="5,5,1"/>"#;
const HOTTEXT: &str = r#"<p><qti-hottext identifier="Mars">Mars</qti-hottext></p>"#;
const GAP_TEXT: &str = r#"<qti-gap-text identifier="Red" match-max="1">red</qti-gap-text><p><qti-gap identifier="G"/></p>"#;

/// The maximum of choices, associations, or plays of `part`, an interaction
/// with one.
fn maximum(part: BodyPart<'_>) -> Option<u64> {
    Some(match part {
        BodyPart::ChoiceInteraction(interaction) => interaction.max_choices(),
        BodyPart::OrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::HottextInteraction(interaction) => interaction.max_choices(),
        BodyPart::HotspotInteraction(interaction) => interaction.max_choices(),
        BodyPart::SelectPointInteraction(interaction) => interaction.max_choices(),
        BodyPart::GraphicOrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::PositionObjectInteraction(interaction) => interaction.max_choices(),
        BodyPart::AssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::MatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::GapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicAssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicGapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::MediaInteraction(interaction) => interaction.max_plays(),
        _ => return None,
    })
}

/// QTI 3.0.1 information model: the default of each maximum, 0 being no
/// limit, and that of an ordering, which counts beside a minimum only.
#[test]
fn a_maximum_is_the_one_written_or_the_default_of_its_interaction() {
    let choices = format!("{CHOICE}{}", CHOICE.replace("Mars", "Venus"));
    let areas = format!("{IMAGE}{AREA}{}", AREA.replace("Mars", "Venus"));
    let hotspots = format!("{IMAGE}{HOTSPOT}");
    let gap_images = format!(
        r#"{IMAGE}<qti-gap-img identifier="Ring" match-max="1">{IMAGE}</qti-gap-img>{HOTSPOT}"#
    );
    let sets =
        format!("<qti-simple-match-set>{ASSOCIABLE}</qti-simple-match-set><qti-simple-match-set/>");
    for (declared, element, content, attribute, default) in [
        ("multiple identifier", "choice", CHOICE, "max-choices", 1),
        ("ordered identifier", "order", &choices, "max-choices", 0),
        ("multiple identifier", "hottext", HOTTEXT, "max-choices", 1),
        ("multiple identifier", "hotspot", &areas, "max-choices", 1),
        ("multiple point", "select-point", IMAGE, "max-choices", 0),
        (
            "ordered identifier",
            "graphic-order",
            &areas,
            "max-choices",
            0,
        ),
        ("multiple point", "position-object", IMAGE, "max-choices", 1),
        (
            "multiple pair",
            "associate",
            ASSOCIABLE,
            "max-associations",
            1,
        ),
        (
            "multiple directedPair",
            "match",
            &sets,
            "max-associations",
            1,
        ),
        (
            "multiple directedPair",
            "gap-match",
            GAP_TEXT,
            "max-associations",
            1,
        ),
        (
            "multiple pair",
            "graphic-associate",
            &hotspots,
            "max-associations",
            1,
        ),
        (
            "multiple directedPair",
            "graphic-gap-match",
            &gap_images,
            "max-associations",
            1,
        ),
        (
            "single integer",
            "media",
            r#"<audio src="briefing.mp3"/>"#,
            "max-plays",
            0,
        ),
    ] {
        let with = |attributes: &str| {
            let autostart = if element == "media" {
                r#" autostart="false""#
            } else {
                ""
            };
            let interaction = format!(
                r#"<qti-{element}-interaction response-identifier="RESPONSE"{autostart}{attributes}>{content}</qti-{element}-interaction>"#
            );
            let body = if element == "position-object" {
                format!(
                    "<qti-position-object-stage>{IMAGE}{interaction}</qti-position-object-stage>"
                )
            } else {
                interaction
            };
            read_from(declared, &body, maximum)
        };
        assert_eq!(with(""), [default], "{element} without {attribute}");
        let written = format!(r#" {attribute}="2""#);
        if element.ends_with("order") {
            assert_eq!(with(&written), [0], "{element} without a minimum");
            assert_eq!(
                with(&format!(r#" min-choices="1"{written}"#)),
                [2],
                "{element}"
            );
        } else {
            assert_eq!(with(&written), [2], "{element} with {attribute}");
        }
    }
}

#[test]
fn choices_are_shuffled_and_one_is_fixed_where_written() {
    let shuffles = |part: BodyPart<'_>| {
        Some(match part {
            BodyPart::ChoiceInteraction(interaction) => interaction.shuffles(),
            BodyPart::OrderInteraction(interaction) => interaction.shuffles(),
            BodyPart::AssociateInteraction(interaction) => interaction.shuffles(),
            BodyPart::MatchInteraction(interaction) => interaction.shuffles(),
            BodyPart::GapMatchInteraction(interaction) => interaction.shuffles(),
            BodyPart::InlineChoiceInteraction(interaction) => interaction.shuffles(),
            BodyPart::SimpleChoice(choice) => choice.is_fixed(),
            BodyPart::SimpleAssociableChoice(choice) => choice.is_fixed(),
            BodyPart::InlineChoice(choice) => choice.is_fixed(),
            _ => return None,
        })
    };
    let inline = r#"<qti-inline-choice identifier="Mars">Mars</qti-inline-choice>"#;
    let sets =
        format!("<qti-simple-match-set>{ASSOCIABLE}</qti-simple-match-set><qti-simple-match-set/>");
    for (declared, element, content) in [
        ("single identifier", "choice", CHOICE),
        ("ordered identifier", "order", CHOICE),
        ("single pair", "associate", ASSOCIABLE),
        ("single directedPair", "match", &sets),
        ("single directedPair", "gap-match", GAP_TEXT),
        ("single identifier", "inline-choice", inline),
    ] {
        let with = |shuffle: &str, content: &str| {
            let interaction = format!(
                r#"<qti-{element}-interaction response-identifier="RESPONSE"{shuffle}>{content}</qti-{element}-interaction>"#
            );
            let body = if element == "inline-choice" {
                format!("<p>{interaction}</p>")
            } else {
                interaction
            };
            read_from(declared, &body, shuffles)
        };
        // A gap match interaction has no choice that can be fixed.
        let choices = usize::from(element != "gap-match");
        assert_eq!(with("", content), vec![false; 1 + choices], "{element}");
        let fixed = content.replace(r#"identifier="Mars""#, r#"identifier="Mars" fixed="true""#);
        assert_eq!(
            with(r#" shuffle="true""#, &fixed),
            vec![true; 1 + choices],
            "{element}"
        );
    }
}

#[test]
fn the_hottexts_of_a_passage_are_in_document_order() {
    let passage = r#"<qti-hottext-interaction response-identifier="RESPONSE"><div><p><qti-hottext identifier="Mars">Mars</qti-hottext>, <em><qti-hottext identifier="Venus">Venus</qti-hottext></em></p></div><p><qti-hottext identifier="Earth">Earth</qti-hottext></p></qti-hottext-interaction>"#;
    let identifiers = read_from("single identifier", passage, |part| match part {
        BodyPart::HottextInteraction(interaction) => Some(
            interaction
                .hottexts()
                .iter()
                .map(|hottext| hottext.choice.identifier.to_string())
                .collect::<Vec<_>>(),
        ),
        _ => None,
    });
    assert_eq!(identifiers, [["Mars", "Venus", "Earth"]]);
}
