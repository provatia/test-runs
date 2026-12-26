//! The conformance feature inventory: the feature identifiers of documents
//! of the `qti-examples` corpus and the conformance fixtures, and the
//! construct of each feature in a document written to hold it.

use std::collections::BTreeSet;

use provatia_qti::pnp::PnpDocument;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, Feature,
};

use crate::support;

/// The reading of a document of one kind, which gives the features it uses.
type Inventory = fn(&str) -> BTreeSet<Feature>;

/// Documents of the corpus, by their path below `conformance/sources/`,
/// with the reading of their kind and the identifiers of the features each
/// uses, in the order of the guide's Appendix A.
const CORPUS_FEATURES: [(&str, Inventory, &[&str]); 10] = [
    (
        "qti-examples/QTI3_BPIG_Examples/items/QTI3multiplechoice2.xml",
        item_features,
        &["I-0", "I-1", "I-2", "I-7", "I-9b", "Q-2"],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/rubric_block.xml",
        item_features,
        &[
            "I-0", "I-1", "I-2", "I-6", "I-7", "I-8", "I-9b", "I-11", "I-14", "I-20", "Q-2", "A-36",
        ],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/qti3-choice-aria-mathml-catalog.xml",
        item_features,
        &[
            "I-0", "I-1", "I-2", "I-7", "I-8", "I-9b", "I-14", "I-18", "I-19", "I-20", "Q-2",
            "A-1", "A-2a", "A-15", "A-24",
        ],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/ruby_default.xml",
        item_features,
        &[
            "I-0", "I-1", "I-2", "I-7", "I-8", "I-9b", "I-19", "Q-2", "A-4b",
        ],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/RTL_Hebrew.xml",
        item_features,
        &["I-0", "I-1", "I-2", "I-7", "I-8", "I-9b", "Q-2", "A-4a"],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/template_digging.xml",
        item_features,
        &[
            "I-0", "I-1", "I-2", "I-3", "I-5", "I-7", "I-8", "I-9b", "Q-20",
        ],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/items/Example01-modalFeedback.xml",
        item_features,
        &["I-0", "I-1", "I-2", "I-7", "I-9a", "I-10", "Q-2"],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/passages/unbelievableNight.xml",
        stimulus_features,
        &["I-6", "I-8", "I-14", "I-20", "A-1", "A-28"],
    ),
    (
        "qti-examples/qtiv3-examples/tests/complete.xml",
        test_features,
        &["T-1", "T-2", "T-4", "T-5", "T-6", "T-7", "S-7", "S-8"],
    ),
    (
        "qti-examples/QTI3_BPIG_Examples/BPIGtest.xml",
        test_features,
        &["T-4", "T-7", "T-11", "T-12", "S-5", "S-7", "I-8"],
    ),
];

/// The response declarations the interactions of [`in_body`] are bound to.
const DECLARATIONS: &str = r#"<qti-response-declaration identifier="CHOICE" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="CHOICE2" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="ORDER" cardinality="ordered" base-type="identifier"/>
  <qti-response-declaration identifier="PAIRS" cardinality="multiple" base-type="pair"/>
  <qti-response-declaration identifier="GAPS" cardinality="multiple" base-type="directedPair"/>
  <qti-response-declaration identifier="FILE" cardinality="single" base-type="file"/>
  <qti-response-declaration identifier="END" cardinality="single" base-type="boolean"/>
  <qti-response-declaration identifier="TEXT" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="NUMBER" cardinality="single" base-type="integer"/>
  <qti-response-declaration identifier="POINT" cardinality="single" base-type="point"/>"#;

/// A choice interaction bound to `CHOICE`.
const CHOICE: &str = r#"<qti-choice-interaction response-identifier="CHOICE"><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>"#;

/// A section that refers to an item, for a test of [`test`].
const ITEM_REF: &str = r#"<qti-assessment-item-ref identifier="I" href="i.xml"/>"#;

/// The declaration of the test outcome `LEVEL`, which test feedback names.
const LEVEL: &str =
    r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>"#;

/// A `spoken` support, of each setting the profile requires.
const SPOKEN: &str = "<spoken><reading-type>screen-reader</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>";

/// A MathML expression.
const MATH: &str = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mi>x</mi></math>"#;

/// The features of the item `text`.
fn item_features(text: &str) -> BTreeSet<Feature> {
    AssessmentItem::read(text)
        .unwrap_or_else(|error| panic!("{error}\n{text}"))
        .conformance_features()
}

/// The features of the shared stimulus `text`.
fn stimulus_features(text: &str) -> BTreeSet<Feature> {
    AssessmentStimulus::read(text)
        .unwrap_or_else(|error| panic!("{error}\n{text}"))
        .conformance_features()
}

/// The features of the test `text`.
fn test_features(text: &str) -> BTreeSet<Feature> {
    AssessmentTest::read(text)
        .unwrap_or_else(|error| panic!("{error}\n{text}"))
        .conformance_features()
}

/// The features of the section document `text`.
fn section_features(text: &str) -> BTreeSet<Feature> {
    AssessmentSection::read(text)
        .unwrap_or_else(|error| panic!("{error}\n{text}"))
        .conformance_features()
}

/// The features of the PNP document `text`.
fn pnp_features(text: &str) -> BTreeSet<Feature> {
    PnpDocument::read(text)
        .unwrap_or_else(|error| panic!("{error}\n{text}"))
        .conformance_features()
}

/// The identifiers of `features`, in the order of the guide's Appendix A.
fn identifiers(features: BTreeSet<Feature>) -> Vec<&'static str> {
    features.into_iter().map(Feature::token).collect()
}

/// An item holding `head` before its body, `body` in its body when it is
/// not empty, and `tail` after it.
fn item(head: &str, body: &str, tail: &str) -> String {
    let body = if body.is_empty() {
        String::new()
    } else {
        format!("<qti-item-body>{body}</qti-item-body>")
    };
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="mars" title="Mars" time-dependent="false">
  {head}
  {body}
  {tail}
</qti-assessment-item>"#
    )
}

/// A test of one part, holding `head` before the part, `part` in the part
/// before its section, `section` in the section, `after` after the
/// section, and `tail` after the part.
fn test(head: &str, part: &str, section: &str, after: &str, tail: &str) -> String {
    format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="planets" title="Planets">
  {head}
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">{part}<qti-assessment-section identifier="S" title="Planets" visible="true">{section}</qti-assessment-section>{after}</qti-test-part>
  {tail}
</qti-assessment-test>"#
    )
}

/// A section document holding `content`.
fn section(content: &str) -> String {
    format!(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true">{content}</qti-assessment-section>"#
    )
}

/// A shared stimulus whose body holds `body`.
fn stimulus(body: &str) -> String {
    format!(
        r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="The red planet"><qti-stimulus-body>{body}</qti-stimulus-body></qti-assessment-stimulus>"#
    )
}

/// A document that holds the construct of a feature, and one alike that
/// lacks it, unless the construct is the document itself.
struct Construct {
    features: BTreeSet<Feature>,
    without: BTreeSet<Feature>,
}

impl Construct {
    /// A construct whose features `read` takes from `with` and `without`.
    fn of(read: Inventory, with: &str, without: Option<&str>) -> Self {
        Self {
            features: read(with),
            without: without.map_or_else(BTreeSet::new, read),
        }
    }
}

/// `body` in the body of an item, against the body `<p>Mars</p>`.
fn in_body(body: &str) -> Construct {
    Construct::of(
        item_features,
        &item(DECLARATIONS, body, ""),
        Some(&item(DECLARATIONS, "<p>Mars</p>", "")),
    )
}

/// `head` before the body of an item, against the item without it.
fn in_item(head: &str, tail: &str) -> Construct {
    Construct::of(
        item_features,
        &item(head, "", tail),
        Some(&item("", "", "")),
    )
}

/// `body` in the body of a shared stimulus, against the body of a MathML
/// expression.
fn in_stimulus(body: &str) -> Construct {
    Construct::of(stimulus_features, &stimulus(body), Some(&stimulus(MATH)))
}

/// A test of [`test`], against the test whose section refers to one item.
fn in_test(head: &str, part: &str, section: &str, after: &str, tail: &str) -> Construct {
    Construct::of(
        test_features,
        &test(head, part, section, after, tail),
        Some(&test("", "", ITEM_REF, "", "")),
    )
}

/// `members` in the section of a test, against the section that refers to
/// one item.
fn in_section(members: &str) -> Construct {
    in_test("", "", members, "", "")
}

/// `support` named in an option set, against the set that names none.
fn in_set(support: &str) -> Construct {
    Construct::of(
        pnp_features,
        &support::pnp_document(&format!(
            "<activate-as-option-set>{support}</activate-as-option-set>"
        )),
        Some(&support::pnp_document("<activate-as-option-set/>")),
    )
}

/// The PNP document `with`, against `without`, or a document of no feature.
fn in_pnp(with: &str, without: &str) -> Construct {
    Construct::of(
        pnp_features,
        &support::pnp_document(with),
        Some(&support::pnp_document(without)),
    )
}

/// The construct of `feature`, and the other features that every construct
/// of it uses with it.
fn construct(feature: Feature) -> (Construct, &'static [Feature]) {
    test_construct(feature)
        .or_else(|| section_construct(feature))
        .or_else(|| item_construct(feature))
        .or_else(|| interaction_construct(feature))
        .or_else(|| content_construct(feature))
        .or_else(|| pnp_construct(feature))
        .unwrap_or_else(|| panic!("{feature} has a construct"))
}

/// `construct`, which brings no feature but its own.
fn alone(construct: Construct) -> (Construct, &'static [Feature]) {
    (construct, &[])
}

/// An item whose catalog holds a card for `support`, against the item
/// without it.
fn card(support: &str) -> Construct {
    in_item(
        "",
        &format!(
            r#"<qti-catalog-info><qti-catalog id="c"><qti-card support="{support}"><qti-html-content>Mars.</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"#
        ),
    )
}

/// The card of [`card`], which brings the catalog with it.
fn with_card(support: &str) -> (Construct, &'static [Feature]) {
    (card(support), &[Feature::CatalogResources])
}

/// The construct of `feature` when it is a feature of a test.
fn test_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::TestOutcomeDeclaration => alone(in_test(LEVEL, "", ITEM_REF, "", "")),
        Feature::TestTimeLimits => alone(in_test(
            r#"<qti-time-limits max-time="3600"/>"#,
            "",
            ITEM_REF,
            "",
            "",
        )),
        Feature::TestStylesheet => alone(in_test(
            r#"<qti-stylesheet href="test.css" type="text/css"/>"#,
            "",
            ITEM_REF,
            "",
            "",
        )),
        // Every test holds a test part, and every test part a section.
        Feature::TestPart => (
            Construct::of(test_features, &test("", "", "", "", ""), None),
            &[Feature::SectionsInTestPart],
        ),
        Feature::TestPartItemSessionControl => alone(in_test(
            "",
            r#"<qti-item-session-control max-attempts="2"/>"#,
            ITEM_REF,
            "",
            "",
        )),
        Feature::TestPartTimeLimits => alone(in_test(
            "",
            r#"<qti-time-limits max-time="600"/>"#,
            ITEM_REF,
            "",
            "",
        )),
        Feature::SectionsInTestPart => (
            Construct::of(test_features, &test("", "", "", "", ""), None),
            &[Feature::TestPart],
        ),
        Feature::TestPartFeedback => (
            in_test(
                LEVEL,
                "",
                ITEM_REF,
                r#"<qti-test-feedback access="atEnd" outcome-identifier="LEVEL" show-hide="show" identifier="DONE"><qti-content-body>Part done.</qti-content-body></qti-test-feedback>"#,
                "",
            ),
            &[Feature::TestOutcomeDeclaration],
        ),
        Feature::TestOutcomeProcessing => alone(in_test(
            "",
            "",
            ITEM_REF,
            "",
            "<qti-outcome-processing><qti-exit-test/></qti-outcome-processing>",
        )),
        Feature::TestFeedback => (
            in_test(
                LEVEL,
                "",
                ITEM_REF,
                "",
                r#"<qti-test-feedback access="atEnd" outcome-identifier="LEVEL" show-hide="show" identifier="DONE"><qti-content-body>Done.</qti-content-body></qti-test-feedback>"#,
            ),
            &[Feature::TestOutcomeDeclaration],
        ),
        Feature::MultipleTestParts => alone(in_test(
            "",
            "",
            ITEM_REF,
            "",
            r#"<qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S2" title="More" visible="true"/></qti-test-part>"#,
        )),
        Feature::MultipleSectionsInTestPart => alone(in_test(
            "",
            "",
            ITEM_REF,
            r#"<qti-assessment-section identifier="S2" title="More" visible="true"/>"#,
            "",
        )),
        Feature::TestRubricBlock => alone(in_test(
            r#"<qti-rubric-block view="candidate"><qti-content-body>Good luck.</qti-content-body></qti-rubric-block>"#,
            "",
            ITEM_REF,
            "",
            "",
        )),
        _ => return None,
    })
}

/// The construct of `feature` when it is a feature of a section.
fn section_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::SectionRoot => alone(Construct::of(section_features, &section(""), None)),
        Feature::SectionItemSessionControl => alone(in_section(&format!(
            r#"<qti-item-session-control max-attempts="2"/>{ITEM_REF}"#
        ))),
        Feature::SectionTimeLimits => alone(in_section(&format!(
            r#"<qti-time-limits max-time="600"/>{ITEM_REF}"#
        ))),
        Feature::Selection => alone(in_section(&format!(
            r#"<qti-selection select="1"/>{ITEM_REF}"#
        ))),
        Feature::Ordering => alone(in_section(&format!(
            r#"<qti-ordering shuffle="true"/>{ITEM_REF}"#
        ))),
        Feature::SectionRubricBlock => alone(in_section(&format!(
            r#"<qti-rubric-block view="candidate"><qti-content-body>Two moons.</qti-content-body></qti-rubric-block>{ITEM_REF}"#
        ))),
        Feature::SectionInclude => alone(in_section(&format!(
            r#"{ITEM_REF}<xi:include href="moons.xml"/>"#
        ))),
        Feature::ItemReference => alone(Construct::of(
            test_features,
            &test("", "", ITEM_REF, "", ""),
            Some(&test("", "", "", "", "")),
        )),
        Feature::NestedSection => alone(in_section(&format!(
            r#"{ITEM_REF}<qti-assessment-section identifier="S2" title="Moons" visible="true"/>"#
        ))),
        Feature::SectionReference => alone(in_section(&format!(
            r#"{ITEM_REF}<qti-assessment-section-ref identifier="R" href="moons.xml"/>"#
        ))),
        _ => return None,
    })
}

/// The construct of `feature` when it is a feature of an item other than an
/// interaction.
fn item_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::ItemRoot => alone(Construct::of(item_features, &item("", "", ""), None)),
        Feature::ResponseDeclaration => alone(in_item(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#,
            "",
        )),
        Feature::ItemOutcomeDeclaration => alone(in_item(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
            "",
        )),
        Feature::TemplateDeclaration => alone(in_item(
            r#"<qti-template-declaration identifier="RADIUS" cardinality="single" base-type="float"/>"#,
            "",
        )),
        Feature::StimulusReference => alone(in_item(
            r#"<qti-assessment-stimulus-ref identifier="passage" href="passage.xml"/>"#,
            "",
        )),
        Feature::TemplateProcessing => alone(in_item(
            "<qti-template-processing><qti-exit-template/></qti-template-processing>",
            "",
        )),
        Feature::ItemStylesheet => alone(in_item(
            r#"<qti-stylesheet href="item.css" type="text/css"/>"#,
            "",
        )),
        Feature::ItemBody => (
            Construct::of(item_features, &item("", MATH, ""), Some(&item("", "", ""))),
            &[Feature::MathMl],
        ),
        Feature::Html => alone(in_stimulus("<p>Mars</p>")),
        Feature::ResponseProcessingRules => alone(in_item(
            "",
            "<qti-response-processing><qti-exit-response/></qti-response-processing>",
        )),
        Feature::ResponseProcessingTemplate => alone(in_item(
            "",
            r#"<qti-response-processing template-location="scoring.xml"/>"#,
        )),
        Feature::ModalFeedback => (
            in_item(
                r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#,
                r#"<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="A"><qti-content-body>Well done.</qti-content-body></qti-modal-feedback>"#,
            ),
            &[Feature::ItemOutcomeDeclaration],
        ),
        Feature::ItemRubricBlock => alone(in_body(
            r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body>Read.</qti-content-body></qti-rubric-block><p>Mars</p>"#,
        )),
        Feature::ItemInclude => alone(in_body(r#"<p>Mars</p><xi:include href="intro.xml"/>"#)),
        Feature::CompanionMaterials => alone(in_item(
            "<qti-companion-materials-info><qti-calculator><qti-calculator-type>basic</qti-calculator-type><qti-description>A calculator</qti-description></qti-calculator></qti-companion-materials-info>",
            "",
        )),
        Feature::CatalogResources => alone(card("ext:example-hint")),
        Feature::ContextDeclaration => alone(in_item(
            r#"<qti-context-declaration identifier="QTI_CONTEXT" cardinality="record"/>"#,
            "",
        )),
        Feature::ItemTimeLimits => alone(Construct::of(
            test_features,
            &test(
                "",
                "",
                r#"<qti-assessment-item-ref identifier="I" href="i.xml"><qti-time-limits max-time="60"/></qti-assessment-item-ref>"#,
                "",
                "",
            ),
            Some(&test("", "", ITEM_REF, "", "")),
        )),
        Feature::CompositeItem => alone(Construct::of(
            item_features,
            &item(
                DECLARATIONS,
                &format!("{CHOICE}{}", CHOICE.replace(r#""CHOICE""#, r#""CHOICE2""#)),
                "",
            ),
            Some(&item(DECLARATIONS, CHOICE, "")),
        )),
        Feature::MathMl => alone(in_body(&format!("<p>Mars</p>{MATH}"))),
        Feature::SharedInteractionVocabulary => alone(Construct::of(
            item_features,
            &item(
                DECLARATIONS,
                &CHOICE.replace(
                    r#"response-identifier="CHOICE""#,
                    r#"response-identifier="CHOICE" class="qti-orientation-horizontal""#,
                ),
                "",
            ),
            Some(&item(DECLARATIONS, CHOICE, "")),
        )),
        Feature::SharedCssClasses => alone(in_body(r#"<p class="qti-well">Mars</p>"#)),
        _ => return None,
    })
}

/// The construct of `feature` when it is an interaction.
fn interaction_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::AssociateInteraction => alone(in_body(
            r#"<qti-associate-interaction response-identifier="PAIRS" max-associations="1"><qti-simple-associable-choice identifier="A" match-max="1">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="B" match-max="1">Venus</qti-simple-associable-choice></qti-associate-interaction>"#,
        )),
        Feature::ChoiceInteraction => alone(in_body(CHOICE)),
        Feature::DrawingInteraction => alone(in_body(
            r#"<qti-drawing-interaction response-identifier="FILE"><img src="crater.png" alt=""/></qti-drawing-interaction>"#,
        )),
        Feature::EndAttemptInteraction => alone(in_body(
            r#"<p><qti-end-attempt-interaction response-identifier="END" title="Done"/></p>"#,
        )),
        Feature::ExtendedTextInteraction => alone(in_body(
            r#"<qti-extended-text-interaction response-identifier="TEXT"/>"#,
        )),
        Feature::GapMatchInteraction => alone(in_body(
            r#"<qti-gap-match-interaction response-identifier="GAPS"><qti-gap-text identifier="W" match-max="1">red</qti-gap-text><p>Mars is <qti-gap identifier="G"/>.</p></qti-gap-match-interaction>"#,
        )),
        Feature::GraphicAssociateInteraction => alone(in_body(
            r#"<qti-graphic-associate-interaction response-identifier="PAIRS" max-associations="1"><img src="planets.png" alt=""/><qti-associable-hotspot identifier="A" shape="circle" coords="60,60,20" match-max="1"/><qti-associable-hotspot identifier="B" shape="circle" coords="120,60,15" match-max="1"/></qti-graphic-associate-interaction>"#,
        )),
        Feature::GraphicGapMatchInteraction => alone(in_body(
            r#"<qti-graphic-gap-match-interaction response-identifier="GAPS"><img src="planets.png" alt=""/><qti-gap-text identifier="Name" match-max="1">Mars</qti-gap-text><qti-associable-hotspot identifier="First" shape="rect" coords="0,0,50,50" match-max="1"/></qti-graphic-gap-match-interaction>"#,
        )),
        Feature::GraphicOrderInteraction => alone(in_body(
            r#"<qti-graphic-order-interaction response-identifier="ORDER"><img src="orbits.png" alt=""/><qti-hotspot-choice identifier="A" shape="rect" coords="10,10,30,30"/><qti-hotspot-choice identifier="B" shape="rect" coords="40,10,60,30"/></qti-graphic-order-interaction>"#,
        )),
        Feature::HotspotInteraction => alone(in_body(
            r#"<qti-hotspot-interaction response-identifier="CHOICE"><img src="system.png" alt=""/><qti-hotspot-choice identifier="A" shape="circle" coords="200,100,40"/></qti-hotspot-interaction>"#,
        )),
        Feature::HottextInteraction => alone(in_body(
            r#"<qti-hottext-interaction response-identifier="CHOICE"><p><qti-hottext identifier="A">Mars</qti-hottext> is red.</p></qti-hottext-interaction>"#,
        )),
        Feature::InlineChoiceInteraction => alone(in_body(
            r#"<p>Mars is <qti-inline-choice-interaction response-identifier="CHOICE"><qti-inline-choice identifier="A">red</qti-inline-choice></qti-inline-choice-interaction>.</p>"#,
        )),
        Feature::MatchInteraction => alone(in_body(
            r#"<qti-match-interaction response-identifier="GAPS"><qti-simple-match-set><qti-simple-associable-choice identifier="A" match-max="1">Phobos</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="B" match-max="1">Mars</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>"#,
        )),
        Feature::MediaInteraction => alone(in_body(
            r#"<qti-media-interaction response-identifier="NUMBER" autostart="false"><audio src="briefing.mp3"/></qti-media-interaction>"#,
        )),
        Feature::OrderInteraction => alone(in_body(
            r#"<qti-order-interaction response-identifier="ORDER"><qti-simple-choice identifier="A">Mercury</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-order-interaction>"#,
        )),
        Feature::PortableCustomInteraction => alone(in_body(
            r#"<qti-portable-custom-interaction response-identifier="TEXT" custom-interaction-type-identifier="urn:example:orbit" module="orbit"><qti-interaction-markup><p>Draw the orbit.</p></qti-interaction-markup></qti-portable-custom-interaction>"#,
        )),
        Feature::PositionObjectInteraction => alone(in_body(
            r#"<qti-position-object-stage><img src="surface.png" alt=""/><qti-position-object-interaction response-identifier="POINT"><img src="lander.png" alt="" width="30" height="60"/></qti-position-object-interaction></qti-position-object-stage>"#,
        )),
        Feature::SelectPointInteraction => alone(in_body(
            r#"<qti-select-point-interaction response-identifier="POINT" max-choices="1"><img src="moon.png" alt=""/></qti-select-point-interaction>"#,
        )),
        Feature::SliderInteraction => alone(in_body(
            r#"<qti-slider-interaction response-identifier="NUMBER" lower-bound="0" upper-bound="10"/>"#,
        )),
        Feature::TextEntryInteraction => alone(in_body(
            r#"<p>Mars has <qti-text-entry-interaction response-identifier="TEXT"/> moons.</p>"#,
        )),
        Feature::UploadInteraction => alone(in_body(
            r#"<qti-upload-interaction response-identifier="FILE"/>"#,
        )),
        Feature::CustomInteraction => alone(in_body(
            r#"<qti-custom-interaction response-identifier="TEXT" xmlns:v="urn:example:vendor"><v:canvas/></qti-custom-interaction>"#,
        )),
        _ => return None,
    })
}

/// The construct of `feature` when it is a feature of accessible content or
/// of a catalog card.
fn content_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::AlternativeTextForGraphics => {
            alone(in_body(r#"<p><img src="mars.png" alt="Mars"/></p>"#))
        }
        Feature::AriaSubset => alone(in_body(r#"<p aria-label="The red planet">Mars</p>"#)),
        Feature::AriaFull => alone(in_body(r#"<p aria-roledescription="planet">Mars</p>"#)),
        Feature::NamespacedSsml => alone(in_body(
            r#"<p xmlns:ssml="http://www.w3.org/2001/10/synthesis">Mars <ssml:emphasis>is</ssml:emphasis> red.</p>"#,
        )),
        Feature::JsonSsml => alone(in_body(
            r#"<p data-ssml='{"say-as":"characters"}'>Mars</p>"#,
        )),
        Feature::BidirectionalText => alone(in_body(r#"<p dir="ltr">Mars</p>"#)),
        Feature::Ruby => alone(in_body("<p><ruby>火星<rt>かせい</rt></ruby></p>")),
        Feature::AdditionalDirections => with_card("additional-directions"),
        Feature::AudioDescription => with_card("audio-description"),
        Feature::Braille => with_card("braille"),
        Feature::CaptionsTrack => alone(in_body(
            r#"<video src="mars.mp4"><track kind="captions" src="mars.vtt" srclang="en"/></video>"#,
        )),
        Feature::GlossaryOnScreen => with_card("glossary-on-screen"),
        Feature::HighContrast => with_card("high-contrast"),
        Feature::KeyboardDirections => with_card("keyboard-directions"),
        Feature::KeywordEmphasis => (
            in_body(r#"<p><span class="qti-keyword-emphasis">Red</span></p>"#),
            &[Feature::SharedCssClasses],
        ),
        Feature::KeywordTranslation => with_card("keyword-translation"),
        Feature::LinguisticGuidance => with_card("linguistic-guidance"),
        Feature::LongDescription => with_card("long-description"),
        Feature::SignLanguage => with_card("sign-language"),
        Feature::SimplifiedGraphics => with_card("simplified-graphics"),
        Feature::SimplifiedLanguagePortions => with_card("simplified-language-portions"),
        Feature::TextToSpeechSuppression => alone(in_body(
            r#"<p data-qti-suppress-tts="screen-reader">Mars</p>"#,
        )),
        Feature::Tactile => with_card("tactile"),
        Feature::Transcript => with_card("transcript"),
        _ => return None,
    })
}

/// The construct of `feature` when it is a feature of a PNP document.
fn pnp_construct(feature: Feature) -> Option<(Construct, &'static [Feature])> {
    Some(match feature {
        Feature::AdditionalTestingTime => alone(in_set("<additional-testing-time/>")),
        Feature::AlternativeText => alone(in_set("<alternative-text/>")),
        Feature::AnswerMasking => alone(in_set("<answer-masking/>")),
        Feature::BraillePreferences => {
            alone(in_pnp("<braille><grade>2</grade></braille>", "<braille/>"))
        }
        Feature::Breaks => alone(in_pnp(
            "<environment><breaks>true</breaks></environment>",
            "<environment><breaks>false</breaks></environment>",
        )),
        Feature::CalculatorOnScreen => alone(in_set("<calculator-on-screen/>")),
        Feature::CaptionsPreference => alone(in_set("<captions/>")),
        Feature::HazardAvoidance => {
            alone(in_pnp("<hazard-avoidance>flashing</hazard-avoidance>", ""))
        }
        Feature::HomophoneChecker => alone(in_set("<homophone-checker-on-screen/>")),
        Feature::InputRequirements => alone(in_set("<input-requirements/>")),
        Feature::InvertDisplayPolarity => alone(in_set("<invert-display-polarity/>")),
        Feature::ItemTranslation => alone(in_set("<item-translation/>")),
        Feature::LanguageOfInterface => alone(in_set("<language-of-interface/>")),
        Feature::LayoutSingleColumn => alone(in_set("<layout-single-column/>")),
        Feature::LineReader => alone(in_set("<line-reader/>")),
        Feature::Magnification => alone(in_set("<magnification/>")),
        Feature::MagnificationZoomAmount => alone(in_pnp(
            r#"<magnification><all-content zoom-amount="2"/></magnification>"#,
            "<magnification><all-content/></magnification>",
        )),
        Feature::NoteTaking => alone(in_set("<note-taking-on-screen/>")),
        Feature::Outliner => alone(in_set("<outliner-on-screen/>")),
        Feature::PeerInteraction => alone(in_set("<peer-interaction-on-screen/>")),
        Feature::ProhibitSet => alone(in_pnp("<prohibit-set><answer-masking/></prohibit-set>", "")),
        Feature::SpellChecker => alone(in_set("<spell-checker-on-screen/>")),
        Feature::SpokenScreenReader => alone(in_set("<spoken/>")),
        Feature::SpokenComputerReadAloud => alone(in_pnp(
            &SPOKEN.replace("screen-reader", "computer-read-aloud"),
            SPOKEN,
        )),
        Feature::SpokenRestriction => alone(in_pnp(
            &SPOKEN.replace(
                "</typing-echo>",
                "</typing-echo><restriction-type>word-by-word</restriction-type>",
            ),
            SPOKEN,
        )),
        // A `spoken` support requires a `link-indication` and a
        // `typing-echo` (interpretation INT-008 of the conformance suite).
        Feature::SpokenPreferences => (
            in_pnp(SPOKEN, ""),
            &[Feature::SpokenScreenReader, Feature::TypingEcho],
        ),
        Feature::TypingEcho => (
            in_pnp(SPOKEN, ""),
            &[Feature::SpokenScreenReader, Feature::SpokenPreferences],
        ),
        Feature::TextAppearanceColors => alone(in_set("<text-appearance/>")),
        Feature::TextAppearanceOther => alone(in_pnp(
            "<text-appearance><font-color>#000</font-color><line-spacing>1.5</line-spacing></text-appearance>",
            "<text-appearance><font-color>#000</font-color></text-appearance>",
        )),
        Feature::Thesaurus => alone(in_set("<thesaurus-on-screen/>")),
        Feature::VisualOrganizer => alone(in_set("<visual-organizer-on-screen/>")),
        Feature::ActivateAsOption => alone(in_pnp("<activate-as-option-set/>", "")),
        Feature::ActivateAtInitialization => alone(in_pnp("<activate-at-initialization-set/>", "")),
        _ => return None,
    })
}

/// qti/content-inspection#Choice item with a response processing template
#[test]
fn a_choice_item_scored_by_match_correct_uses_the_choice_interaction_and_a_template() {
    assert_eq!(
        identifiers(item_features(&support::document(
            "conformance/fixtures/runtime/choice/single-selection/item.xml",
        ))),
        ["I-0", "I-1", "I-2", "I-7", "I-9b", "Q-2"]
    );
}

/// The construct of each feature adds the feature to a document alike that
/// lacks it, with no other feature but those every construct of it brings,
/// so that the features beside it in the guide's order, such as `A-40b` for
/// `A-40a`, `I-9b` for `I-9a`, and `I-20` for `I-19`, are absent.
///
/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn the_construct_of_each_feature_uses_it_and_not_the_features_beside_it() {
    for (index, feature) in Feature::ALL.iter().copied().enumerate() {
        let (construct, brought) = construct(feature);
        let added: BTreeSet<Feature> = construct
            .features
            .difference(&construct.without)
            .copied()
            .collect();
        let expected: BTreeSet<Feature> = brought.iter().copied().chain([feature]).collect();
        assert_eq!(identifiers(added), identifiers(expected), "{feature}");
        let beside = [index.checked_sub(1), Some(index + 1)]
            .into_iter()
            .flatten()
            .filter_map(|position| Feature::ALL.get(position));
        for other in beside.filter(|other| !brought.contains(other)) {
            assert!(
                !construct.features.contains(other) || construct.without.contains(other),
                "the construct of {feature} uses {other}"
            );
        }
    }
}

/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn documents_of_the_corpus_use_the_features_listed() {
    for (path, features, expected) in CORPUS_FEATURES {
        let text = std::fs::read_to_string(support::source(path))
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(identifiers(features(&text)), expected, "{path}");
    }
}

/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn the_constructs_of_a_test_and_a_section_document_are_inventoried() {
    let test = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
  <qti-stylesheet href="test.css" type="text/css"/>
  <qti-rubric-block view="candidate"><qti-content-body><p class="qti-well">Good luck.</p></qti-content-body></qti-rubric-block>
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-item-session-control max-attempts="2"/>
      <qti-time-limits max-time="600"/>
      <qti-selection select="1"/>
      <qti-ordering shuffle="true"/>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-time-limits max-time="60"/>
      </qti-assessment-item-ref>
      <xi:include href="venus.xml"/>
    </qti-assessment-section>
    <qti-test-feedback access="atEnd" outcome-identifier="LEVEL" show-hide="show" identifier="DONE"><qti-content-body><p>Part done.</p></qti-content-body></qti-test-feedback>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-assessment-section-ref identifier="R1" href="moons.xml"/>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value>
  </qti-outcome-processing>
  <qti-test-feedback access="atEnd" outcome-identifier="LEVEL" show-hide="show" identifier="DONE"><qti-content-body><p>Done.</p></qti-content-body></qti-test-feedback>
</qti-assessment-test>"#;
    assert_eq!(
        identifiers(test_features(test)),
        [
            "T-1", "T-3", "T-4", "T-7", "T-8", "T-9", "T-10", "T-11", "T-13", "S-1", "S-2", "S-3",
            "S-4", "S-6", "S-7", "S-9", "I-8", "I-16", "I-20",
        ]
    );
    let section = r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true">
  <qti-rubric-block view="candidate"><qti-stylesheet href="moons.css" type="text/css"/><qti-content-body><p>Two moons.</p></qti-content-body></qti-rubric-block>
  <qti-assessment-section identifier="phobos" title="Phobos" visible="false">
    <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
  </qti-assessment-section>
</qti-assessment-section>"#;
    assert_eq!(
        identifiers(section_features(section)),
        ["T-3", "S-0", "S-5", "S-7", "S-8", "I-8"]
    );
}

#[test]
fn an_inclusion_in_a_rubric_block_is_one_inside_a_section_where_the_section_holds_it() {
    let rubric = r#"<qti-rubric-block view="candidate"><qti-content-body><xi:include href="intro.xml"/></qti-content-body></qti-rubric-block>"#;
    let item = r#"<qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>"#;
    for (text, in_section) in [
        (test("", "", &format!("{rubric}{item}"), "", ""), true),
        (test("", rubric, item, "", ""), false),
        (test(rubric, "", item, "", ""), false),
    ] {
        let used = test_features(&text);
        assert_eq!(
            used.contains(&Feature::SectionInclude),
            in_section,
            "{text}"
        );
    }
}

/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn the_constructs_of_an_item_are_inventoried() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" xmlns:ssml="http://www.w3.org/2001/10/synthesis" identifier="mars" title="Mars" time-dependent="false">
  <qti-context-declaration identifier="QTI_CONTEXT" cardinality="record"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="ORDER" cardinality="ordered" base-type="identifier"/>
  <qti-assessment-stimulus-ref identifier="passage" href="passage.xml"/>
  <qti-companion-materials-info><qti-calculator><qti-calculator-type>basic</qti-calculator-type><qti-description>A calculator</qti-description></qti-calculator></qti-companion-materials-info>
  <qti-item-body dir="ltr">
    <p aria-roledescription="planet" data-ssml='{"say-as":"characters"}' data-qti-suppress-tts="screen-reader">Mars <ssml:emphasis>is</ssml:emphasis> <bdi>red</bdi>.</p>
    <p><span class="qti-keyword-emphasis">Red</span></p>
    <video src="mars.mp4"><track kind="captions" src="mars.vtt" srclang="en"/></video>
    <xi:include href="intro.xml"/>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1" data-max-selections-message="One planet only">
      <qti-simple-choice identifier="MARS">Mars</qti-simple-choice>
    </qti-choice-interaction>
    <qti-order-interaction response-identifier="ORDER">
      <qti-simple-choice identifier="EARTH">Earth</qti-simple-choice>
      <qti-simple-choice identifier="VENUS">Venus</qti-simple-choice>
    </qti-order-interaction>
  </qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="cards">
      <qti-card support="additional-directions"><qti-html-content>Read slowly.</qti-html-content></qti-card>
      <qti-card support="spoken"><qti-html-content>Mars is red.</qti-html-content></qti-card>
    </qti-catalog>
  </qti-catalog-info>
</qti-assessment-item>"#;
    assert_eq!(
        identifiers(item_features(item)),
        [
            "I-0", "I-1", "I-4", "I-7", "I-8", "I-12", "I-13", "I-14", "I-15", "I-17", "I-19",
            "I-20", "Q-2", "Q-15", "A-2b", "A-3a", "A-3b", "A-4a", "A-5", "A-13b", "A-23", "A-40f",
        ]
    );
}

#[test]
fn text_isolated_from_its_direction_is_bidirectional() {
    for text in ["<bdi>Mars</bdi>", r#"<bdo dir="rtl">Mars</bdo>"#] {
        let used = item_features(&item("", &format!("<p>{text}</p>"), ""));
        assert!(used.contains(&Feature::BidirectionalText), "{text}");
    }
}

#[test]
fn an_inclusion_among_the_rules_of_an_item_is_one_of_the_item() {
    let rules = r#"<qti-response-processing><xi:include href="score.xml"/><qti-exit-response/></qti-response-processing>"#;
    assert!(item_features(&item("", "<p>Mars</p>", rules)).contains(&Feature::ItemInclude));
}

#[test]
fn a_qti_class_is_interaction_vocabulary_inside_an_interaction_and_a_shared_class_after_it() {
    let interaction = |within: &str, after: &str| {
        let body = format!(
            r#"<qti-choice-interaction response-identifier="RESPONSE"><qti-prompt>Which?</qti-prompt><qti-simple-choice identifier="A"><p{within}>Mars</p></qti-simple-choice></qti-choice-interaction><p{after}>Two moons.</p>"#
        );
        let head = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#;
        identifiers(item_features(&item(head, &body, "")))
    };
    let class = r#" class="qti-align-center""#;
    let neither = ["I-0", "I-1", "I-7", "I-8", "Q-2"];
    assert_eq!(interaction("", ""), neither);
    assert_eq!(
        interaction(class, ""),
        ["I-0", "I-1", "I-7", "I-8", "I-19", "Q-2"]
    );
    assert_eq!(
        interaction("", class),
        ["I-0", "I-1", "I-7", "I-8", "I-20", "Q-2"]
    );
}

/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn the_supports_of_a_pnp_document_are_inventoried() {
    let pnp = support::pnp_document(
        r#"  <braille><grade>2</grade></braille>
  <environment><breaks>true</breaks></environment>
  <magnification><all-content zoom-amount="2"/></magnification>
  <spoken><reading-type/><link-indication>none</link-indication><typing-echo>characters</typing-echo></spoken>
  <text-appearance><font-color>#000000</font-color></text-appearance>
  <dictionary-on-screen/>
  <activate-at-initialization-set><sign-language/><braille/></activate-at-initialization-set>
  <activate-as-option-set><magnification/></activate-as-option-set>
  <prohibit-set><answer-masking/></prohibit-set>"#,
    );
    assert_eq!(
        identifiers(pnp_features(&pnp)),
        [
            "A-10a", "A-10b", "A-11", "A-30a", "A-30b", "A-34", "A-36", "A-40a", "A-40d", "A-40e",
            "A-42a", "A-46", "A-47",
        ]
    );
}

/// The test of interpretation INT-024 of the conformance suite.
#[test]
fn spoken_named_in_a_set_takes_the_reading_type_of_the_spoken_support_assigned() {
    let assigned = SPOKEN.replace("screen-reader", "computer-read-aloud");
    let set = "<activate-at-initialization-set><spoken/></activate-at-initialization-set>";
    assert_eq!(
        identifiers(pnp_features(&support::pnp_document(&format!(
            "{assigned}{set}"
        )))),
        ["A-40b", "A-40d", "A-40e", "A-47"]
    );
    assert_eq!(
        identifiers(pnp_features(&support::pnp_document(set))),
        ["A-40a", "A-47"]
    );
}
