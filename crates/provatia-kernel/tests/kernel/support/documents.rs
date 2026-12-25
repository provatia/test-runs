//! QTI documents the tests create through the API or import in packages,
//! each with a QTI identifier and references the test chooses, the parts
//! of items, and packages of them.

use std::fmt::Write;

use provatia_service_testing::content::edited;
use serde_json::{Value, json};

/// The namespace of QTI 3.0.1 documents.
pub(crate) const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/// The resource type of an item.
pub(crate) const ITEM_TYPE: &str = "imsqti_item_xmlv3p0";
/// The resource type of a test.
pub(crate) const TEST_TYPE: &str = "imsqti_test_xmlv3p0";
/// The resource type of a section document.
pub(crate) const SECTION_TYPE: &str = "imsqti_section_xmlv3p0";
/// The resource type of a shared stimulus.
pub(crate) const STIMULUS_TYPE: &str = "imsqti_stimulus_xmlv3p0";
/// The resource type of a fragment.
pub(crate) const FRAGMENT_TYPE: &str = "imsqti_fragment_xmlv3p0";
/// The resource type of a response processing template.
pub(crate) const TEMPLATE_TYPE: &str = "imsqti_rptemplate_xmlv3p0";
/// The text of the fragment [`with_parts`] includes.
pub(crate) const MOONS: &str = "Mars has two moons, Phobos and Deimos.";
/// The first line of a PDF document of version 1.7, the file a candidate
/// uploads.
pub(crate) const PDF: &[u8] = b"%PDF-1.7\n";

/// An extended text item whose `SCORE`, from 0 to 5, a person scores, with
/// a rubric block for its scorer and one for its candidate.
pub(crate) const ESSAY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="red-planet-essay" title="Red planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human"
      normal-minimum="0" normal-maximum="5"/>
  <qti-item-body>
    <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Award a point for each cause named.</p></qti-content-body></qti-rubric-block>
    <qti-rubric-block use="instructions" view="candidate"><qti-content-body><p>Write at least two sentences.</p></qti-content-body></qti-rubric-block>
    <qti-extended-text-interaction response-identifier="RESPONSE">
      <qti-prompt>Why is Mars red?</qti-prompt>
    </qti-extended-text-interaction>
  </qti-item-body>
</qti-assessment-item>"#;

/// [`ESSAY`] answered with up to 30,000 texts.
pub(crate) fn essay_of_texts() -> String {
    ESSAY
        .replace(
            r#"identifier="RESPONSE" cardinality="single""#,
            r#"identifier="RESPONSE" cardinality="multiple""#,
        )
        .replace(
            r#"<qti-extended-text-interaction response-identifier="RESPONSE">"#,
            r#"<qti-extended-text-interaction response-identifier="RESPONSE" max-strings="30000">"#,
        )
}

/// The package of a test that refers to `essay` `count` times, as `I1` and
/// on.
pub(crate) fn essays(essay: &str, count: usize) -> Vec<(String, Vec<u8>)> {
    let references: String = (1..=count)
        .map(|place| item_ref(&format!("I{place}"), "essay.xml"))
        .collect();
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("essays", &references),
        ),
        (ITEM_TYPE, "essay.xml".to_owned(), essay.to_owned()),
    ])
}

/// The package of a test navigated in nonlinear mode of three items, `I1` and
/// `I3` of one choice, and between them `I2`, notes with the gaps `G1` to
/// `G10`, which states that it stands for 10 questions.
pub(crate) fn notes() -> Vec<(String, Vec<u8>)> {
    let gaps = 1..=10;
    let declarations = gaps
        .clone()
        .map(|gap| {
            format!(
                r#"<qti-response-declaration identifier="G{gap}" cardinality="single" base-type="string"/>"#
            )
        })
        .collect::<Vec<_>>()
        .concat();
    let body = gaps
        .map(|gap| {
            format!(
                r#"<p>Moon {gap}: <qti-text-entry-interaction response-identifier="G{gap}"/></p>"#
            )
        })
        .collect::<Vec<_>>()
        .concat();
    let notes = item_of("notes", &declarations, &body).replace(
        r#"time-dependent="false""#,
        r#"time-dependent="false" data-questions="10""#,
    );
    let references = [
        item_ref("I1", "planet.xml"),
        item_ref("I2", "notes.xml"),
        item_ref("I3", "planet.xml"),
    ]
    .concat();
    package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("notes", &references)),
        (
            ITEM_TYPE,
            "planet.xml".to_owned(),
            item("planet", "Planet", None),
        ),
        (ITEM_TYPE, "notes.xml".to_owned(), notes),
    ])
}

/// The planets, whose first item is titled "Petunjuk" and states that it
/// stands for no question.
pub(crate) fn first_asking_nothing() -> Vec<(String, Vec<u8>)> {
    edited(
        "items/item-1.xml",
        r#"title="Red planet""#,
        r#"title="Petunjuk" data-questions="0""#,
    )
}

/// The responses that fill the first `count` gaps of the item [`notes`]
/// holds.
pub(crate) fn gaps_filled(count: usize) -> Value {
    (1..=count)
        .map(|gap| (format!("G{gap}"), json!({ "base": { "string": "Io" } })))
        .collect()
}

/// A choice item with the QTI identifier `identifier` and the title
/// `title`, scored by `match_correct`, which presents the stimulus at
/// `stimulus`, relative to the item, when given.
pub(crate) fn item(identifier: &str, title: &str, stimulus: Option<&str>) -> String {
    let stimulus_ref = stimulus.map_or_else(String::new, |href| {
        format!(
            r#"<qti-assessment-stimulus-ref identifier="passage" href="{href}" title="The red planet"/>"#
        )
    });
    format!(
        r#"<qti-assessment-item xmlns="{QTI}" identifier="{identifier}" title="{title}" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceB</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  {stimulus_ref}
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is known as the red planet?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
"#
    )
}

/// A choice item with the QTI identifier `identifier`, whose template
/// processing draws `DISTANCE`, a whole number from 100 to 999, which its
/// body prints, and whose six choices are shuffled.
pub(crate) fn templated_item(identifier: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="{QTI}" identifier="{identifier}" title="Distant planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>Mars</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="DISTANCE" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="DISTANCE"><qti-random-integer min="100" max="999"/></qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>
    <p>Which planet is <qti-printed-variable identifier="DISTANCE"/> million km away?</p>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1" shuffle="true">
      <qti-prompt>Choose one planet.</qti-prompt>
      <qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice>
      <qti-simple-choice identifier="Venus">Venus</qti-simple-choice>
      <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
      <qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice>
      <qti-simple-choice identifier="Saturn">Saturn</qti-simple-choice>
      <qti-simple-choice identifier="Uranus">Uranus</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
"#
    )
}

/// An item with the QTI identifier `identifier` whose declarations are the
/// XML `declarations` and whose body is the XML `body`, with no response
/// processing.
pub(crate) fn item_of(identifier: &str, declarations: &str, body: &str) -> String {
    processed_item_of(identifier, declarations, body, "")
}

/// [`item_of`], with the XML `rules` as its response processing when they
/// are not empty.
pub(crate) fn processed_item_of(
    identifier: &str,
    declarations: &str,
    body: &str,
    rules: &str,
) -> String {
    let processing = if rules.is_empty() {
        String::new()
    } else {
        format!("<qti-response-processing>{rules}</qti-response-processing>")
    };
    format!(
        r#"<qti-assessment-item xmlns="{QTI}" identifier="{identifier}" title="Planets" time-dependent="false">
  {declarations}
  <qti-item-body>{body}</qti-item-body>
  {processing}
</qti-assessment-item>
"#
    )
}

/// The image of the graphic interactions of [`item_package`], at its path.
pub(crate) const IMAGE: &str = "images/mars.png";
/// The audio of the media interactions of [`item_package`], at its path:
/// an ID3v2.4 tag of no frames, as an MP3 file may begin.
const AUDIO: (&str, &[u8]) = (
    "media/briefing.mp3",
    &[b'I', b'D', b'3', 4, 0, 0, 0, 0, 0, 0],
);

/// A package of a test of one item reference, `I1`, to the item whose
/// declarations are the XML `declarations` and whose body is the XML
/// `body`, which may show the image [`IMAGE`] and play the audio at
/// `media/briefing.mp3`, both files of the package.
pub(crate) fn item_package(declarations: &str, body: &str) -> Vec<(String, Vec<u8>)> {
    processed_item_package(declarations, body, "")
}

/// [`item_package`], its item with the XML `rules` as its response
/// processing when they are not empty.
pub(crate) fn processed_item_package(
    declarations: &str,
    body: &str,
    rules: &str,
) -> Vec<(String, Vec<u8>)> {
    let mut files = package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/item.xml")),
        ),
        (
            ITEM_TYPE,
            "items/item.xml".to_owned(),
            processed_item_of("item", declarations, body, rules),
        ),
        ("webcontent", IMAGE.to_owned(), String::new()),
        ("webcontent", AUDIO.0.to_owned(), String::new()),
    ]);
    for (path, bytes) in &mut files {
        if path == IMAGE {
            *bytes = provatia_service_testing::content::file(IMAGE);
        } else if path == AUDIO.0 {
            *bytes = AUDIO.1.to_vec();
        }
    }
    files
}

/// The planets package, its test holding the XML `test_limits` before its
/// test part and its section `S1` the XML `section_limits`, each empty or a
/// `qti-time-limits`.
pub(crate) fn timed_planets(test_limits: &str, section_limits: &str) -> Vec<(String, Vec<u8>)> {
    timed_section_planets(
        test_limits,
        r#"title="Planets" visible="true""#,
        section_limits,
    )
}

/// [`timed_planets`], with the attributes of its section `S1` but its
/// identifier `section_attributes` in place of its title and visibility.
pub(crate) fn timed_section_planets(
    test_limits: &str,
    section_attributes: &str,
    section_limits: &str,
) -> Vec<(String, Vec<u8>)> {
    edited(
        "test.xml",
        r#"<qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">"#,
        &format!(
            r#"{test_limits}<qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" {section_attributes}>{section_limits}"#
        ),
    )
}

/// A shared stimulus with the QTI identifier `identifier` and the title
/// `title`, which shows the image `../images/mars.png`.
pub(crate) fn stimulus(identifier: &str, title: &str) -> String {
    format!(
        r#"<qti-assessment-stimulus xmlns="{QTI}" identifier="{identifier}" title="{title}">
  <qti-stimulus-body>
    <p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>
    <p>Mars has two moons, Phobos and Deimos.</p>
  </qti-stimulus-body>
</qti-assessment-stimulus>
"#
    )
}

/// A section document with the QTI identifier `identifier` and the title
/// `title`, whose members are the XML `members`.
pub(crate) fn section(identifier: &str, title: &str, members: &str) -> String {
    format!(
        r#"<qti-assessment-section xmlns="{QTI}" identifier="{identifier}" title="{title}" visible="true">
  {members}
</qti-assessment-section>
"#
    )
}

/// A test with the QTI identifier `identifier`, of one part holding one
/// section, whose members are the XML `members`.
pub(crate) fn test(identifier: &str, members: &str) -> String {
    format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="{identifier}" title="Planets">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      {members}
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#
    )
}

/// The item reference `reference` to the item at `href`.
pub(crate) fn item_ref(reference: &str, href: &str) -> String {
    format!(r#"<qti-assessment-item-ref identifier="{reference}" href="{href}"/>"#)
}

/// The section reference `reference` to the section document at `href`.
pub(crate) fn section_ref(reference: &str, href: &str) -> String {
    format!(r#"<qti-assessment-section-ref identifier="{reference}" href="{href}"/>"#)
}

/// A response processing template that scores any response 0.5.
pub(crate) fn half_credit() -> String {
    format!(
        r#"<qti-response-processing xmlns="{QTI}">
  <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">0.5</qti-base-value></qti-set-outcome-value>
</qti-response-processing>
"#
    )
}

/// A fragment: a paragraph holding [`MOONS`].
pub(crate) fn moons() -> String {
    format!("<p xmlns=\"{QTI}\">{MOONS}</p>\n")
}

/// `item`, made by [`item`], with an `xi:include` of the fragment at
/// `fragment` at the start of its body, and scored by the template at
/// `template` in the place of `match_correct`, both relative to the item.
pub(crate) fn with_parts(item: &str, fragment: &str, template: &str) -> String {
    item.replace(
        "<qti-item-body>",
        &format!(
            r#"<qti-item-body><xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="{fragment}"/>"#
        ),
    )
    .replace(
        r#"template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml""#,
        &format!(
            r#"template="https://example.org/rptemplates/half-credit.xml" template-location="{template}""#
        ),
    )
}

/// A choice item of the options `A` and `B` with the QTI identifier
/// `identifier`, whose correct response is `key`, scored by the template
/// `match_correct`, with `materials` as its companion materials.
pub(crate) fn keyed_item(identifier: &str, key: &str, materials: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="Phobos" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>{key}</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-companion-materials-info>{materials}</qti-companion-materials-info>
  <qti-item-body><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction></qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
"#
    )
}

/// A scientific calculator and two digital materials, of which one has the
/// label "Orbital periods" and one has none.
pub(crate) const MATERIALS: &str = r#"<qti-calculator><qti-calculator-type>scientific</qti-calculator-type><qti-description>A scientific calculator</qti-description></qti-calculator><qti-digital-material label="Orbital periods"><qti-file-href>periods.pdf</qti-file-href></qti-digital-material><qti-digital-material><qti-file-href>map.pdf</qti-file-href></qti-digital-material>"#;

/// The files of a package whose manifest declares each of `resources`, a
/// resource type, the path of its one file, and the file's text.
pub(crate) fn package(resources: &[(&str, String, String)]) -> Vec<(String, Vec<u8>)> {
    let mut declared = String::new();
    for (number, (resource_type, path, _)) in resources.iter().enumerate() {
        write!(
            declared,
            r#"<resource identifier="resource-{number}" type="{resource_type}" href="{path}"><file href="{path}"/></resource>"#
        )
        .expect("writing to a string succeeds");
    }
    let manifest = format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="planets"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources>{declared}</resources></manifest>"#
    );
    std::iter::once(("imsmanifest.xml".to_owned(), manifest.into_bytes()))
        .chain(
            resources
                .iter()
                .map(|(_, path, text)| (path.clone(), text.clone().into_bytes())),
        )
        .collect()
}

/// A package of a test of the item at `items/half.xml`, which includes the
/// fragment at `fragments/moons.xml` and is scored by the template at
/// `rptemplates/half-credit.xml`, both parts of the package.
pub(crate) fn package_with_parts() -> Vec<(String, Vec<u8>)> {
    let half = with_parts(
        &item("half", "Red planet", None),
        "../fragments/moons.xml",
        "../rptemplates/half-credit.xml",
    );
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("half", &item_ref("I1", "items/half.xml")),
        ),
        (ITEM_TYPE, "items/half.xml".to_owned(), half),
        (FRAGMENT_TYPE, "fragments/moons.xml".to_owned(), moons()),
        (
            TEMPLATE_TYPE,
            "rptemplates/half-credit.xml".to_owned(),
            half_credit(),
        ),
    ])
}
