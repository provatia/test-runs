//! PNP documents: the examples of the QTI 3 Best Practices and
//! Implementation Guide, and documents written for one check, read, written,
//! and validated against the profile's XSD.

use std::fs;

use provatia_qti::pnp::{
    AdditionalTestingTime, DeclaredTime, PnpDocument, PnpEntry, Support, TimeMultiplier,
};
use provatia_qti::{ExtensionAttribute, ExtensionElement, ExtensionNode, Lexical, Location};

use crate::support;

const PNP_XSD: &str = "imsqtiv3p0_afa3p0pnp_v1p0.xsd";

/// The namespace the examples of the guide are written in.
const GUIDE_NAMESPACE: &str = "http://www.imsglobal.org/xsd/qtiv3p0/imsafa3p0pnp_v1p0";

/// What reading an example of the guide gives.
enum Outcome {
    /// The example passes the round-trip check, and its output validates
    /// against the profile's XSD. These supports, which it assigns in no
    /// support set, are active from the start, and no other is named.
    Valid(&'static [&'static str]),
    /// As [`Outcome::Valid`], but for the validation: the example holds an
    /// extension element, which the profile's XSD validates strictly, and
    /// the schema of its namespace is not among the fetched sources.
    Extended(&'static [&'static str]),
    /// The example is rejected with these diagnostics, each as its line,
    /// its column, and its message.
    Rejected(&'static [&'static str]),
    /// The example is not well-formed XML, and is rejected at this position.
    Malformed(&'static str),
}

/// An example of the guide: the section of the QTI 3 Best Practices and
/// Implementation Guide it stands in, numbered as the guide numbers it, and
/// what reading it gives once its namespace is the profile's
/// (interpretation INT-007).
struct GuideExample {
    section: &'static str,
    outcome: Outcome,
}

/// The PNP examples of the guide, in the order of its page, from which
/// `conformance/fetch-sources.sh` extracts them.
const GUIDE_EXAMPLES: [GuideExample; 42] = [
    GuideExample {
        section: "5. Accessibility and Accommodations",
        outcome: Outcome::Valid(&["linguistic-guidance"]),
    },
    GuideExample {
        section: "5. Accessibility and Accommodations",
        outcome: Outcome::Malformed("10:6"),
    },
    GuideExample {
        section: "5.1.1 Alternative Text",
        outcome: Outcome::Valid(&["alternative-text"]),
    },
    GuideExample {
        section: "5.1.2 Long Description",
        outcome: Outcome::Valid(&["long-description"]),
    },
    GuideExample {
        section: "5.1.3 Captions",
        outcome: Outcome::Valid(&["captions"]),
    },
    GuideExample {
        section: "5.1.4 Audio Descriptions of Video",
        outcome: Outcome::Valid(&["audio-description"]),
    },
    GuideExample {
        section: "5.1.5 Transcript",
        outcome: Outcome::Valid(&["transcript"]),
    },
    GuideExample {
        section: "5.2.1 Spoken",
        outcome: Outcome::Rejected(&[
            "6:5: spoken lacks the required element link-indication",
            "6:5: spoken lacks the required element typing-echo",
        ]),
    },
    GuideExample {
        section: "5.2.1.2 Spoken: Restriction-type",
        outcome: Outcome::Rejected(&[
            "7:5: spoken lacks the required element link-indication",
            "7:5: spoken lacks the required element typing-echo",
        ]),
    },
    GuideExample {
        section: "5.2.1.2 Spoken: Restriction-type",
        outcome: Outcome::Rejected(&[
            "7:5: spoken lacks the required element link-indication",
            "7:5: spoken lacks the required element typing-echo",
            "9:7: restriction-type is \"ext:iowa-reading\"; expected a value of the vocabulary, \
             or ext: followed by letters, ., _, or |",
        ]),
    },
    GuideExample {
        section: "5.2.1.3 Spoken: Typing Echo",
        outcome: Outcome::Rejected(&["7:6: spoken lacks the required element link-indication"]),
    },
    GuideExample {
        section: "5.2.1.7 Spoken: link-indication",
        outcome: Outcome::Valid(&["spoken", "additional-testing-time"]),
    },
    GuideExample {
        section: "5.2.4 Additional Testing Time",
        outcome: Outcome::Valid(&["additional-testing-time"]),
    },
    GuideExample {
        section: "5.2.4 Additional Testing Time",
        outcome: Outcome::Valid(&["additional-testing-time"]),
    },
    GuideExample {
        section: "5.2.4 Additional Testing Time",
        outcome: Outcome::Valid(&["additional-testing-time"]),
    },
    GuideExample {
        section: "5.2.5 Hazard Avoidance",
        outcome: Outcome::Valid(&[]),
    },
    GuideExample {
        section: "5.2.6.1 Item Translation",
        outcome: Outcome::Valid(&["item-translation"]),
    },
    GuideExample {
        section: "5.2.6.2 Keyword Translation",
        outcome: Outcome::Valid(&["keyword-translation"]),
    },
    GuideExample {
        section: "5.2.6.3 Language of Interface",
        outcome: Outcome::Valid(&["language-of-interface"]),
    },
    GuideExample {
        section: "5.1.2.4 Sign Language",
        outcome: Outcome::Valid(&["sign-language"]),
    },
    GuideExample {
        section: "5.2.7.1 Additional Directions",
        outcome: Outcome::Valid(&["additional-directions"]),
    },
    GuideExample {
        section: "5.2.7.2 Braille Supplemental Content",
        outcome: Outcome::Rejected(&[
            "8:5: braille-type is \"ubae\"; expected a value of the vocabulary, \
             or ext: followed by letters, ., _, or |",
        ]),
    },
    GuideExample {
        section: "5.2.7.3 Glossary",
        outcome: Outcome::Valid(&["glossary-on-screen"]),
    },
    GuideExample {
        section: "5.2.7.4 Keyboard Directions",
        outcome: Outcome::Valid(&["keyboard-directions"]),
    },
    GuideExample {
        section: "5.2.7.5 Linguistic Guidance",
        outcome: Outcome::Valid(&["linguistic-guidance"]),
    },
    GuideExample {
        section: "5.2.8.1 Simplified Graphics",
        outcome: Outcome::Valid(&["simplified-graphics"]),
    },
    GuideExample {
        section: "5.2.8.2 Simplified Language Portions",
        outcome: Outcome::Valid(&["simplified-language-portions"]),
    },
    GuideExample {
        section: "5.2.8.4 Tactile (file)",
        outcome: Outcome::Rejected(&[
            "9:5: braille-type is \"ubae\"; expected a value of the vocabulary, \
             or ext: followed by letters, ., _, or |",
        ]),
    },
    GuideExample {
        section: "5.2.9.1 High Contrast",
        outcome: Outcome::Valid(&["high-contrast"]),
    },
    GuideExample {
        section: "5.2.9.2 Input Requirements Specific to the Candidate",
        outcome: Outcome::Valid(&["input-requirements"]),
    },
    GuideExample {
        section: "5.2.9.3 Keyword Emphasis",
        outcome: Outcome::Valid(&["keyword-emphasis"]),
    },
    GuideExample {
        section: "5.2.9.4 Answer Masking",
        outcome: Outcome::Valid(&["answer-masking"]),
    },
    GuideExample {
        section: "5.12.9.5 Layout Single Column",
        outcome: Outcome::Valid(&["layout-single-column"]),
    },
    GuideExample {
        section: "5.2.9.7 Text Appearance",
        outcome: Outcome::Valid(&["text-appearance"]),
    },
    GuideExample {
        section: "5.2.10 On-screen Tools",
        outcome: Outcome::Valid(&["dictionary-on-screen", "thesaurus-on-screen"]),
    },
    GuideExample {
        section: "5.2.11 Physical Environment Supports",
        outcome: Outcome::Valid(&[]),
    },
    GuideExample {
        section: "5.3.1 Activate-as-option-set",
        outcome: Outcome::Malformed("16:1"),
    },
    GuideExample {
        section: "5.3.2 Activate-at-initialization-set",
        outcome: Outcome::Malformed("16:1"),
    },
    GuideExample {
        section: "5.3.3 Prohibit-set",
        outcome: Outcome::Malformed("15:1"),
    },
    GuideExample {
        section: "5.4 Custom Supports: Extending PNP",
        outcome: Outcome::Extended(&["ext:kxztesting-illustrated-glossary-on-screen"]),
    },
    GuideExample {
        section: "5.5 Bulk PNP Files",
        outcome: Outcome::Malformed("26:9"),
    },
    GuideExample {
        section: "5.5 Bulk PNP Files",
        outcome: Outcome::Rejected(&[
            "2:1: the root element is access-for-all-pnp-records; expected access-for-all-pnp \
             in the namespace http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0",
        ]),
    },
];

/// A document that holds every element and attribute of the profile but
/// `all-content`, the other amounts of additional testing time, and
/// extension elements, each written where the profile lets it stand last
/// at least once.
const EVERY_ELEMENT: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
  <hazard-avoidance>flashing</hazard-avoidance>
  <hazard-avoidance>motion-simulation</hazard-avoidance>
  <hazard-avoidance>ext:strobe</hazard-avoidance>
  <input-requirements>full-mouse-control</input-requirements>
  <language-of-interface xml:lang="id"/>
  <language-of-interface xml:lang="en-GB"><replace-access-mode-textual/></language-of-interface>
  <linguistic-guidance>
    <replace-access-mode-visual/>
    <replace-access-mode-auditory/>
    <replace-access-mode-color/>
    <replace-access-mode-item-size/>
    <replace-access-mode-olfactory/>
    <replace-access-mode-orientation/>
    <replace-access-mode-position/>
    <replace-access-mode-tactile/>
    <replace-access-mode-text-on-image/>
    <replace-access-mode-textual/>
  </linguistic-guidance>
  <keyword-emphasis/>
  <keyword-translation xml:lang="es"/>
  <simplified-language-portions/>
  <simplified-graphics><replace-access-mode-visual/></simplified-graphics>
  <item-translation xml:lang="ko"/>
  <sign-language xml:lang="ase"/>
  <encouragement/>
  <additional-testing-time>
    <replace-access-mode-visual/>
    <time-multiplier>1.5</time-multiplier>
  </additional-testing-time>
  <line-reader highlight-color="#336699"/>
  <invert-display-polarity foreground="#fff" background="#000000"/>
  <magnification><text zoom-amount="1.5"/><non-text zoom-amount="2"/></magnification>
  <spoken>
    <replace-access-mode-visual/>
    <typing-echo>characters-and-words</typing-echo>
    <reading-type>computer-read-aloud</reading-type>
    <restriction-type>skip-math-equations</restriction-type>
    <restriction-type>ext:iowa_reading</restriction-type>
    <restriction-type/>
    <speech-rate>200</speech-rate>
    <pitch>0.6</pitch>
    <volume>1.0</volume>
    <link-indication>sound-effect</link-indication>
  </spoken>
  <tactile/>
  <braille xml:lang="en">
    <replace-access-mode-visual/>
    <grade>3</grade>
    <delivery-mode>embossed</delivery-mode>
    <braille-type>ueb</braille-type>
    <math-type>ext:chemistry</math-type>
  </braille>
  <answer-masking/>
  <keyboard-directions/>
  <additional-directions/>
  <long-description hide-visually="false"/>
  <captions/>
  <environment>
    <medical>Candidate brings an inhaler.</medical>
    <description>A quiet room with low lighting.</description>
    <software>A screen magnifier.</software>
    <hardware>A large monitor.</hardware>
    <breaks>1</breaks>
  </environment>
  <transcript/>
  <alternative-text/>
  <audio-description/>
  <high-contrast/>
  <layout-single-column/>
  <text-appearance>
    <font-face>
      <font-name>Atkinson Hyperlegible</font-name>
      <generic-font-face>sans serif</generic-font-face>
      <font-name>Verdana</font-name>
    </font-face>
    <background-color>#FFFFCC</background-color>
    <font-color>#000</font-color>
    <font-size/>
    <line-spacing>1.5</line-spacing>
    <line-height>2</line-height>
    <letter-spacing>0.12</letter-spacing>
    <uniform-font-sizing/>
    <word-spacing>0.16</word-spacing>
    <word-wrapping/>
  </text-appearance>
  <calculator-on-screen calculator-type="scientific"/>
  <dictionary-on-screen/>
  <glossary-on-screen/>
  <thesaurus-on-screen/>
  <homophone-checker-on-screen/>
  <note-taking-on-screen/>
  <visual-organizer-on-screen/>
  <outliner-on-screen/>
  <peer-interaction-on-screen/>
  <spell-checker-on-screen/>
  <activate-at-initialization-set>
    <spoken/>
    <additional-testing-time/>
    <linguistic-guidance/>
    <keyword-emphasis/>
    <keyword-translation/>
    <simplified-language-portions/>
    <simplified-graphics/>
    <item-translation/>
    <sign-language/>
    <encouragement/>
    <line-reader/>
    <invert-display-polarity/>
    <magnification/>
  </activate-at-initialization-set>
  <activate-as-option-set>
    <tactile/>
    <braille/>
    <answer-masking/>
    <keyboard-directions/>
    <additional-directions/>
    <long-description/>
    <captions/>
    <transcript/>
    <alternative-text/>
    <audio-description/>
    <high-contrast/>
    <input-requirements/>
    <language-of-interface/>
  </activate-as-option-set>
  <prohibit-set>
    <layout-single-column/>
    <text-appearance/>
    <calculator-on-screen/>
    <dictionary-on-screen/>
    <glossary-on-screen/>
    <thesaurus-on-screen/>
    <homophone-checker-on-screen/>
    <note-taking-on-screen/>
    <visual-organizer-on-screen/>
    <outliner-on-screen/>
    <peer-interaction-on-screen/>
    <spell-checker-on-screen/>
  </prohibit-set>
  <hazard-avoidance>flashing</hazard-avoidance>
</access-for-all-pnp>
"##;

/// A document whose magnification applies to all content, and whose
/// settings are empty where the profile gives them a default.
const DEFAULTS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
  <magnification><replace-access-mode-item-size/><all-content zoom-amount="3"/></magnification>
  <spoken>
    <reading-type/>
    <speech-rate/>
    <pitch/>
    <volume/>
    <link-indication>none</link-indication>
    <typing-echo>none</typing-echo>
  </spoken>
  <braille><delivery-mode/><grade/></braille>
</access-for-all-pnp>
"#;

fn guide_example(number: usize) -> String {
    let path = support::source(&format!("pnp-examples/{number:02}.xml"));
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The supports that `document`, the text of a PNP document, makes active,
/// offers, and prohibits, by their names.
fn named(document: &str) -> [Vec<String>; 3] {
    fn names<T: ToString>(supports: &[T]) -> Vec<String> {
        supports.iter().map(ToString::to_string).collect()
    }
    let document = PnpDocument::read(document).expect("the document reads");
    let supports = document.named_supports();
    [
        names(&supports.active),
        names(&supports.offered),
        names(&supports.prohibited),
    ]
}

/// The test of interpretation INT-007 of the conformance suite.
/// The test of interpretation INT-008 of the conformance suite.
/// The test of interpretation INT-023 of the conformance suite.
/// The test of interpretation INT-025 of the conformance suite.
/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn the_pnp_examples_of_the_guide_read_as_their_table_states() {
    let extracted = fs::read_dir(support::source("pnp-examples"))
        .expect("the examples' directory reads")
        .count();
    assert_eq!(
        extracted,
        GUIDE_EXAMPLES.len(),
        "the guide holds another number of examples"
    );
    let mut written = Vec::new();
    for (index, example) in GUIDE_EXAMPLES.iter().enumerate() {
        let number = index + 1;
        let name = format!(
            "example {number} of the guide's section {}",
            example.section
        );
        let input = guide_example(number).replace(GUIDE_NAMESPACE, support::PNP);
        match example.outcome {
            Outcome::Valid(active) => {
                let output =
                    support::round_trip(&name, &input, PnpDocument::read, PnpDocument::to_xml);
                assert_eq!(named(&input), [active, &[], &[]], "{name}");
                written.push((name, output));
            }
            Outcome::Extended(active) => {
                support::round_trip(&name, &input, PnpDocument::read, PnpDocument::to_xml);
                assert_eq!(named(&input), [active, &[], &[]], "{name}");
            }
            Outcome::Rejected(expected) => {
                assert_eq!(
                    support::diagnostics(PnpDocument::read(&input)),
                    expected,
                    "{name}"
                );
            }
            Outcome::Malformed(position) => {
                let prefix = format!("{position}: the document is not well-formed XML: ");
                let diagnostics = support::diagnostics(PnpDocument::read(&input));
                assert!(
                    matches!(&diagnostics[..], [malformed] if malformed.starts_with(&prefix)),
                    "{name}: {diagnostics:?}"
                );
            }
        }
    }
    let written: Vec<(&str, String)> = written
        .iter()
        .map(|(name, output)| (name.as_str(), output.clone()))
        .collect();
    support::validate_against(PNP_XSD, &written);
}

/// The test of interpretation INT-007 of the conformance suite.
#[test]
fn a_document_in_the_namespace_of_the_guides_examples_is_rejected() {
    assert_eq!(
        support::diagnostics(PnpDocument::read(&guide_example(1))),
        [format!(
            "2:1: the root element is access-for-all-pnp in the namespace \
             http://www.imsglobal.org/xsd/qtiv3p0/imsafa3p0pnp_v1p0; expected access-for-all-pnp \
             in the namespace {}",
            support::PNP
        )]
    );
}

/// qti/content-inspection#Interface language prohibited
#[test]
fn a_prohibited_interface_language_is_not_given() {
    let languages = |set: &str| {
        let named =
            r#"<language-of-interface xml:lang="jv"/><language-of-interface xml:lang="id"/>"#;
        let pnp = PnpDocument::read(&support::pnp_document(&format!("{named}{set}")))
            .expect("the document reads");
        let given = pnp.interface_languages().map(str::to_owned);
        given.collect::<Vec<_>>()
    };
    assert_eq!(languages(""), ["jv", "id"]);
    assert_eq!(
        languages("<prohibit-set><language-of-interface/></prohibit-set>"),
        [""; 0]
    );
}

/// qti/content-model#Additional testing time
#[test]
fn additional_testing_time_holds_its_time_multiplier() {
    let pnp = PnpDocument::read(&support::pnp_document(
        "  <additional-testing-time><time-multiplier>2</time-multiplier></additional-testing-time>",
    ))
    .expect("the document reads");
    assert_eq!(
        pnp.content,
        [PnpEntry::Support(Support::AdditionalTestingTime(
            AdditionalTestingTime {
                replaces: Vec::new(),
                time: DeclaredTime::Multiplier(Lexical::new(2.0)),
            }
        ))]
    );
}

/// The test of interpretation INT-010 of the conformance suite.
/// qti/content-model#Element outside the profile
#[test]
fn an_element_outside_the_profile_is_rejected_where_it_is() {
    let document = support::pnp_document(
        "  <text-appearance>\n    <color-theme>yellow-blue</color-theme>\n  </text-appearance>\n  <glossary/>\n  <unqualified xmlns=\"\"/>",
    );
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "3:5: color-theme is not allowed here in text-appearance",
            "5:3: glossary is not allowed here in access-for-all-pnp",
            "6:3: unqualified is not allowed here in access-for-all-pnp",
        ]
    );
}

#[test]
fn every_element_and_attribute_of_the_profile_round_trips() {
    let written: Vec<(&str, String)> = [
        ("the document of every element", EVERY_ELEMENT),
        ("the document of defaults", DEFAULTS),
    ]
    .into_iter()
    .map(|(name, document)| {
        (
            name,
            support::round_trip(name, document, PnpDocument::read, PnpDocument::to_xml),
        )
    })
    .collect();
    support::validate_against(PNP_XSD, &written);
}

#[test]
fn extension_elements_are_kept_as_written() {
    let document = support::pnp_document(concat!(
        "  <x:ruler xmlns:x=\"urn:example:pnp\" x:unit=\"cm\" length=\"30\">Ruler, <x:mark>30 cm</x:mark>",
        " long<plain xmlns=\"\"/></x:ruler>\n",
        "  <prohibit-set><x:ruler xmlns:x=\"urn:example:pnp\"/><spoken/></prohibit-set>",
    ));
    support::round_trip(
        "the document of extension elements",
        &document,
        PnpDocument::read,
        PnpDocument::to_xml,
    );
    let element = |namespace: Option<&str>, name: &str, content| ExtensionElement {
        namespace: namespace.map(Into::into),
        name: name.to_owned(),
        attributes: Vec::new(),
        content,
        location: Location::default(),
    };
    let text = |text: &str| ExtensionNode::Text(text.to_owned());
    let ruler = ExtensionElement {
        attributes: vec![
            ExtensionAttribute {
                namespace: Some("urn:example:pnp".into()),
                name: "unit".to_owned(),
                value: "cm".to_owned(),
            },
            ExtensionAttribute {
                namespace: None,
                name: "length".to_owned(),
                value: "30".to_owned(),
            },
        ],
        ..element(
            Some("urn:example:pnp"),
            "ruler",
            vec![
                text("Ruler, "),
                ExtensionNode::Element(element(
                    Some("urn:example:pnp"),
                    "mark",
                    vec![text("30 cm")],
                )),
                text(" long"),
                ExtensionNode::Element(element(None, "plain", Vec::new())),
            ],
        )
    };
    let read = PnpDocument::read(&document).expect("the document reads");
    assert_eq!(read.content[0], PnpEntry::Extension(ruler));
}

/// The test of interpretation INT-008 of the conformance suite.
#[test]
fn spoken_needs_one_reading_type_link_indication_and_typing_echo() {
    let document = support::pnp_document(concat!(
        "  <spoken>\n",
        "    <reading-type>screen-reader</reading-type>\n",
        "    <restriction-type>word-by-word</restriction-type>\n",
        "    <restriction-type>directions-only</restriction-type>\n",
        "    <reading-type>computer-read-aloud</reading-type>\n",
        "  </spoken>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "2:3: spoken lacks the required element link-indication",
            "2:3: spoken lacks the required element typing-echo",
            "6:5: spoken allows at most one reading-type",
        ]
    );
}

/// The test of interpretation INT-008 of the conformance suite.
#[test]
fn a_support_and_a_support_set_occur_at_most_once() {
    let document = support::pnp_document(concat!(
        "  <tactile/>\n",
        "  <prohibit-set><tactile/><tactile/></prohibit-set>\n",
        "  <tactile><replace-access-mode-visual/><replace-access-mode-visual/></tactile>\n",
        "  <prohibit-set/>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "3:27: prohibit-set allows at most one tactile",
            "4:3: access-for-all-pnp allows at most one tactile",
            "4:41: tactile allows at most one replace-access-mode-visual",
            "5:3: access-for-all-pnp allows at most one prohibit-set",
        ]
    );
}

/// The test of interpretation INT-008 of the conformance suite.
#[test]
fn a_font_face_needs_one_generic_font_face() {
    let document = support::pnp_document(
        "  <text-appearance><font-face><font-name>Verdana</font-name></font-face></text-appearance>",
    );
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        ["2:20: font-face lacks the required element generic-font-face"]
    );
}

/// The test of interpretation INT-009 of the conformance suite.
#[test]
fn the_hazards_the_profile_prohibits_are_rejected() {
    let document = support::pnp_document(
        "  <hazard-avoidance>sound</hazard-avoidance>\n  <hazard-avoidance>olfactory-hazard</hazard-avoidance>",
    );
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "2:3: hazard-avoidance is \"sound\"; expected a value of the vocabulary, or ext: followed \
             by letters, ., _, or |",
            "3:3: hazard-avoidance is \"olfactory-hazard\"; expected a value of the vocabulary, or \
             ext: followed by letters, ., _, or |",
        ]
    );
}

#[test]
fn access_modes_open_the_content_of_a_support() {
    let document = support::pnp_document(concat!(
        "  <additional-testing-time>\n",
        "    <unlimited/>\n",
        "    <replace-access-mode-visual/>\n",
        "  </additional-testing-time>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        ["4:5: replace-access-mode-visual is not allowed here in additional-testing-time"]
    );
}

#[test]
fn additional_testing_time_needs_one_amount() {
    let document = support::pnp_document(concat!(
        "  <additional-testing-time/>\n",
        "  <braille/>\n",
        "  <magnification><all-content/><text/></magnification>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "2:3: additional-testing-time needs one of time-multiplier, fixed-minutes, or unlimited",
            "4:32: text is not allowed here in magnification",
        ]
    );
}

#[test]
fn elements_of_empty_types_allow_no_content() {
    let document = support::pnp_document(concat!(
        "  <additional-testing-time><unlimited> </unlimited></additional-testing-time>\n",
        "  <calculator-on-screen>basic</calculator-on-screen>\n",
        "  <activate-as-option-set><spoken>\n</spoken></activate-as-option-set>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "2:28: unlimited allows no content",
            "3:3: calculator-on-screen allows no content",
            "4:27: spoken allows no content",
        ]
    );
}

#[test]
fn a_support_without_parameters_allows_no_attribute() {
    let document = support::pnp_document(concat!(
        "  <captions lang=\"en\"/>\n",
        "  <tactile kind=\"1\"><replace-access-mode-visual/></tactile>\n",
        "  <glossary-on-screen lang=\"en\"/>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "2:13: captions does not allow the attribute lang",
            "3:12: tactile does not allow the attribute kind",
            "4:23: glossary-on-screen does not allow the attribute lang",
        ]
    );
}

#[test]
fn values_are_checked_against_their_types() {
    let document = support::pnp_document(concat!(
        "  <spoken>\n",
        "    <reading-type> screen-reader</reading-type>\n",
        "    <volume>NaN</volume>\n",
        "    <link-indication>none</link-indication>\n",
        "    <typing-echo>none</typing-echo>\n",
        "  </spoken>\n",
        "  <line-reader highlight-color=\"#33669\"/>\n",
        "  <sign-language lang=\"ase\"/>",
    ));
    assert_eq!(
        support::diagnostics(PnpDocument::read(&document)),
        [
            "3:5: reading-type is \" screen-reader\"; expected one of screen-reader or \
             computer-read-aloud",
            "4:5: volume is \"NaN\"; expected a number no greater than 1",
            "8:16: attribute highlight-color of line-reader is \"#33669\"; expected # followed by \
             three or six hexadecimal digits",
            "9:3: sign-language lacks the required attribute xml:lang",
            "9:18: sign-language does not allow the attribute lang",
        ]
    );
}

/// The test of interpretation INT-023 of the conformance suite.
/// The test of interpretation INT-025 of the conformance suite.
/// qti/content-inspection#Support assigned in no support set
/// qti/content-inspection#Support assigned and offered
#[test]
fn a_support_is_active_offered_or_prohibited_as_the_sets_name_it_and_active_in_none() {
    for (content, expected) in [
        ("<answer-masking/>", [&["answer-masking"][..], &[], &[]]),
        (
            r#"<magnification><all-content/></magnification><sign-language xml:lang="ase"/>
               <activate-as-option-set><sign-language/></activate-as-option-set>"#,
            [&["magnification"], &["sign-language"], &[]],
        ),
        // In the order of the document, each once, though both sets name it.
        (
            r#"<captions/>
               <activate-at-initialization-set><line-reader/><captions/></activate-at-initialization-set>
               <activate-as-option-set><line-reader/></activate-as-option-set>
               <language-of-interface xml:lang="id"/><language-of-interface xml:lang="en"/><line-reader/>"#,
            [
                &["captions", "line-reader", "language-of-interface"],
                &["line-reader"],
                &[],
            ],
        ),
        // A prohibited support, whatever else names it, and a custom one by
        // its local name in any namespace.
        (
            r#"<captions/><tactile/><a:ruler xmlns:a="urn:example:a"/><a:signs xmlns:a="urn:example:a"/>
               <activate-at-initialization-set><tactile/></activate-at-initialization-set>
               <activate-as-option-set><captions/><b:signs xmlns:b="urn:example:b"/></activate-as-option-set>
               <prohibit-set><captions/><tactile/><b:ruler xmlns:b="urn:example:b"/></prohibit-set>"#,
            [&[], &["ext:signs"], &["captions", "tactile", "ext:ruler"]],
        ),
        // What no set can name.
        (
            "<environment><breaks>true</breaks></environment><hazard-avoidance>flashing</hazard-avoidance>",
            [&[], &[], &[]],
        ),
    ] {
        assert_eq!(
            named(&support::pnp_document(content)),
            expected,
            "{content}"
        );
    }
}

/// The test of interpretation INT-065 of the conformance suite.
#[test]
fn a_time_multiplier_is_a_finite_number_of_at_least_1() {
    for factor in [1.0, 1.5, 4.0] {
        assert_eq!(
            TimeMultiplier::new(factor).map(TimeMultiplier::factor),
            Some(factor)
        );
    }
    for factor in [0.999, 0.5, 0.0, -1.5, f64::INFINITY, f64::NAN] {
        assert_eq!(TimeMultiplier::new(factor), None, "{factor}");
    }
}
