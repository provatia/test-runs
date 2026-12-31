//! The documents of the runtime fixtures, and the inputs the tests give
//! them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use provatia_qti::xml::{self, Node};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, Identifier, Single, VariableValue,
};
use provatia_qti_runtime::{
    Context, ItemContent, ItemKey, ItemSession, ItemSetup, RestoreError, Restored, SavedItem,
    SavedTestSession, TestContent, TestContentError, TestSession, Timestamp,
};

use serde_json::Value as Json;

/// The time the fixtures start at, 2026-01-05T09:00:00Z, in milliseconds
/// since the Unix epoch.
const FIXTURE_START_MILLISECONDS: i64 = 1_767_603_600_000;

/// The time `milliseconds` after the fixtures start.
pub(crate) fn at(milliseconds: i64) -> Timestamp {
    Timestamp::from_unix_milliseconds(FIXTURE_START_MILLISECONDS + milliseconds)
}

/// The content of the item of the runtime fixture at `fixture`, such as
/// `choice/single-selection`.
pub(crate) fn item(fixture: &str) -> ItemContent {
    item_with(fixture, |item| item)
}

/// The content of the item of the runtime fixture at `fixture` with `edit`
/// applied to its text.
pub(crate) fn item_with(fixture: &str, edit: impl Fn(String) -> String) -> ItemContent {
    ItemContent::new(
        AssessmentItem::read(&edit(document(&format!("{fixture}/item.xml"))))
            .expect("the item reads"),
    )
    .expect("the runtime runs the item")
}

/// The content of the item `text` writes.
pub(crate) fn item_from(text: &str) -> ItemContent {
    ItemContent::new(AssessmentItem::read(text).expect("the item reads"))
        .expect("the runtime runs the item")
}

/// The text of an item that asks for the sum of two numbers from 1 to 9, `A`
/// and `B`, which its template processing draws.
pub(crate) const SUM: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sum" title="Sum" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
  <qti-template-declaration identifier="B" cardinality="single" base-type="integer"/>
  <qti-template-declaration identifier="SUM" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="A"><qti-random-integer min="1" max="9"/></qti-set-template-value>
    <qti-set-template-value identifier="B"><qti-random-integer min="1" max="9"/></qti-set-template-value>
    <qti-set-template-value identifier="SUM">
      <qti-sum><qti-variable identifier="A"/><qti-variable identifier="B"/></qti-sum>
    </qti-set-template-value>
    <qti-set-correct-response identifier="RESPONSE"><qti-variable identifier="SUM"/></qti-set-correct-response>
  </qti-template-processing>
  <qti-item-body>
    <p>What is <qti-printed-variable identifier="A"/> + <qti-printed-variable identifier="B"/>?
      <qti-text-entry-interaction response-identifier="RESPONSE"/></p>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#;

/// The test of the fixture `submission/individual`, with its two items.
pub(crate) fn individual() -> TestContent {
    individual_with(|test| test)
}

/// The test of the fixture `submission/individual` with `edit` applied to
/// its text, with the items of the references the edited test keeps.
pub(crate) fn individual_with(edit: impl Fn(String) -> String) -> TestContent {
    test_with("submission/individual", edit)
}

/// The test of the runtime fixture at `fixture`, such as
/// `selection/four-of-ten`, whose sections are inline, with its items.
pub(crate) fn test(fixture: &str) -> TestContent {
    test_with(fixture, |test| test)
}

/// The test of the runtime fixture at `fixture`, whose sections are inline,
/// with `edit` applied to its text, and the items of the references the
/// edited test keeps.
pub(crate) fn test_with(fixture: &str, edit: impl Fn(String) -> String) -> TestContent {
    content_with(fixture, edit).expect("every reference has an item")
}

/// The content of the test of [`test_with`], or why it is not built.
pub(crate) fn content_with(
    fixture: &str,
    edit: impl Fn(String) -> String,
) -> Result<TestContent, TestContentError> {
    let test = AssessmentTest::read(&edit(document(&format!("{fixture}/test.xml"))))
        .expect("the test reads");
    let items = test
        .item_refs()
        .map(|item_ref| {
            let item = AssessmentItem::read(&document(&format!("{fixture}/{}", item_ref.href)))
                .expect("the item reads");
            (item_ref.identifier.clone(), item)
        })
        .collect();
    TestContent::new(test, &BTreeMap::new(), items)
}

/// `content`, the text of whose test `edit` changes, with its section
/// `section` in a section document, which the reference `reference` includes
/// in the place of the section.
pub(crate) fn by_reference(
    content: &TestContent,
    section: &Identifier,
    reference: &Identifier,
    edit: impl Fn(String) -> String,
) -> TestContent {
    let root = |text: &str| xml::parse(text).expect("the text is well-formed");
    let mut test = root(&edit(content.test().to_xml()));
    let mut document = None;
    let mut elements = vec![&mut test];
    while let Some(element) = elements.pop() {
        for child in &mut element.content {
            let Node::Element(child) = child else {
                continue;
            };
            let is_section = child.name.local == "qti-assessment-section"
                && child
                    .attribute(None, "identifier")
                    .is_some_and(|identifier| identifier.value == section.as_str());
            if is_section {
                let included = root(&format!(
                    r#"<qti-assessment-section-ref xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{reference}" href="section.xml"/>"#
                ));
                document = Some(std::mem::replace(child, included));
            } else {
                elements.push(child);
            }
        }
    }
    let document = AssessmentSection::read_tree(&document.expect("the test has the section"))
        .expect("the section reads");
    let items = content
        .test()
        .item_refs()
        .map(|item_ref| {
            let reference = item_ref.identifier.clone();
            let item = content.item(&reference).expect("the reference has an item");
            (reference, item.item().clone())
        })
        .collect();
    TestContent::new(
        AssessmentTest::read_tree_with_sections(&test, |_, _| Some(("section.xml", &document)))
            .expect("the test reads"),
        &BTreeMap::from([(reference.clone(), document)]),
        items,
    )
    .expect("the runtime runs the test")
}

/// The key `text` writes of an item of a test session, such as `I1[2]`.
pub(crate) fn key(text: &str) -> ItemKey {
    text.parse().expect("the text writes a key")
}

/// The test of `outcome-processing/total-score` navigated in linear mode,
/// where each move submits an item and outcome processing may wait.
pub(crate) fn linear_total() -> TestContent {
    test_with("outcome-processing/total-score", |test| {
        test.replace(
            r#"navigation-mode="nonlinear""#,
            r#"navigation-mode="linear""#,
        )
    })
}

/// A test part `identifier`, whose `modes` are its navigation and submission
/// mode, that holds `held`.
pub(crate) fn test_part(identifier: &str, modes: [&str; 2], held: &str) -> String {
    let [navigation, submission] = modes;
    format!(
        r#"<qti-test-part identifier="{identifier}" navigation-mode="{navigation}" submission-mode="{submission}">{held}</qti-test-part>"#
    )
}

/// A section `identifier` that holds `held`.
pub(crate) fn section(identifier: &str, held: &str) -> String {
    format!(
        r#"<qti-assessment-section identifier="{identifier}" title="{identifier}" visible="true">{held}</qti-assessment-section>"#
    )
}

/// An adaptive section `identifier` that holds `held` and the item
/// references `pool`.
pub(crate) fn adaptive_section(identifier: &str, held: &str, pool: &str) -> String {
    let engine = r#"<qti-adaptive-selection><qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engines/one"/></qti-adaptive-selection>"#;
    section(identifier, &format!("{held}{engine}{pool}"))
}

/// A reference `identifier` to the item of [`points`], which holds `held`.
pub(crate) fn item_ref(identifier: &str, held: &str) -> String {
    format!(
        r#"<qti-assessment-item-ref identifier="{identifier}" href="item.xml">{held}</qti-assessment-item-ref>"#
    )
}

/// A rule of a template default, a branch, or a pre-condition: `expression`
/// in the element `element`, whose attribute is `attribute`.
pub(crate) fn rule(element: &str, attribute: &str, expression: &str) -> String {
    format!("<{element} {attribute}>{expression}</{element}>")
}

/// The constant `value`, of the base type `base_type`.
pub(crate) fn constant(base_type: &str, value: &str) -> String {
    format!(r#"<qti-base-value base-type="{base_type}">{value}</qti-base-value>"#)
}

/// A test of the parts `parts`, whose items are those of
/// `test-structure/template-default-nonlinear`: the choice `B` gives each the
/// integer outcome `EARNED` its template variable `POINTS`, 1 by default,
/// and any other gives 0. Outcome processing sets the test's `TOTAL` to the
/// sum of `EARNED`.
pub(crate) fn points(parts: &[String]) -> TestContent {
    test_with("test-structure/template-default-nonlinear", |test| {
        let (head, _) = test
            .split_once("<qti-test-part")
            .expect("the test has a part");
        let parts = parts.concat();
        format!(
            r#"{head}<qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="integer"/>{parts}
               <qti-outcome-processing><qti-set-outcome-value identifier="TOTAL">
                 <qti-sum><qti-test-variables variable-identifier="EARNED"/></qti-sum>
               </qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>"#
        )
    })
}

/// The test of the parts `math`, of the items `I1` and `I2`, and `english`,
/// of the item `I3`, both navigated in linear mode.
pub(crate) fn subtests() -> TestContent {
    let linear = ["linear", "individual"];
    points(&[
        test_part(
            "math",
            linear,
            &section("S1", &(item_ref("I1", "") + &item_ref("I2", ""))),
        ),
        test_part("english", linear, &section("S2", &item_ref("I3", ""))),
    ])
}

/// [`subtests`], whose part `math` holds an adaptive section of the items
/// `I1` and `I2` in place of its section.
pub(crate) fn adaptive_subtests() -> TestContent {
    let linear = ["linear", "individual"];
    points(&[
        test_part(
            "math",
            linear,
            &adaptive_section("A1", "", &(item_ref("I1", "") + &item_ref("I2", ""))),
        ),
        test_part("english", linear, &section("S2", &item_ref("I3", ""))),
    ])
}

/// The names of the outcomes of `session` that rest on an awaited score.
pub(crate) fn unsettled<'c>(session: &TestSession, content: &'c TestContent) -> Vec<&'c str> {
    session
        .unsettled_outcomes(content)
        .into_iter()
        .map(Identifier::as_str)
        .collect()
}

/// Where `session` stands: the key of its item, or the adaptive section
/// whose stage it awaits.
pub(crate) fn standing(session: &TestSession, content: &TestContent) -> Option<String> {
    let item = session.position(content).map(|at| at.key.to_string());
    let awaited = || Some(session.stage_request(content)?.section.to_string());
    item.or_else(awaited)
}

/// The identifiers `identifiers` write, such as those of a stage.
pub(crate) fn identifiers(identifiers: &[&'static str]) -> Vec<Identifier> {
    identifiers
        .iter()
        .map(|identifier| Identifier::from_static(identifier))
        .collect()
}

/// A response to `RESPONSE` selecting `choice`.
pub(crate) fn choice(choice: &'static str) -> BTreeMap<Identifier, VariableValue> {
    BTreeMap::from([(
        Identifier::from_static("RESPONSE"),
        VariableValue::Single(Single::Identifier(Identifier::from_static(choice))),
    )])
}

/// `json` stored as text and read back, as a caller stores a part.
pub(crate) fn stored(json: &Json) -> Json {
    serde_json::from_str(&json.to_string()).expect("JSON text reads back")
}

/// `saved` with each part stored as text and read back.
pub(crate) fn stored_session(saved: &SavedTestSession) -> SavedTestSession {
    SavedTestSession {
        test: stored(&saved.test),
        items: saved
            .items
            .iter()
            .map(|(position, item)| {
                let item = SavedItem {
                    reference: item.reference.clone(),
                    instance: stored(&item.instance),
                    session: item.session.as_ref().map(stored),
                };
                (*position, item)
            })
            .collect(),
    }
}

/// `saved` with only the items at `positions`, as a caller reads them to
/// restore those items.
pub(crate) fn held(saved: &SavedTestSession, positions: &[usize]) -> SavedTestSession {
    SavedTestSession {
        test: saved.test.clone(),
        items: saved
            .items
            .iter()
            .filter(|(position, _)| positions.contains(position))
            .map(|(position, item)| (*position, item.clone()))
            .collect(),
    }
}

/// The plan of `session`: the key of each item it presents, in order.
pub(crate) fn plan(session: &TestSession, content: &TestContent) -> Vec<ItemKey> {
    session
        .presented_items(content)
        .map(|(key, _)| key.clone())
        .collect()
}

/// The failure restoring `saved` with `content` meets.
pub(crate) fn restore_failure(content: &TestContent, saved: &SavedTestSession) -> RestoreError {
    TestSession::restore(content, saved, Restored::All)
        .map(|_| ())
        .expect_err("the session does not restore")
}

/// The document at `path` under `conformance/fixtures/runtime/`.
pub(crate) fn document(path: &str) -> String {
    let path = repository().join("conformance/fixtures/runtime").join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The repository's root directory.
pub(crate) fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The single integer `value`.
pub(crate) fn integer(value: i64) -> VariableValue {
    VariableValue::Single(Single::Integer(value))
}

/// The single identifier `text`.
pub(crate) fn identifier(text: &'static str) -> VariableValue {
    VariableValue::Single(Single::Identifier(Identifier::from_static(text)))
}

/// A response to `RESPONSE` selecting each of `choices`.
pub(crate) fn choices(choices: &[&'static str]) -> BTreeMap<Identifier, VariableValue> {
    BTreeMap::from([(
        Identifier::from_static("RESPONSE"),
        VariableValue::Multiple(
            choices
                .iter()
                .map(|choice| Single::Identifier(Identifier::from_static(choice)))
                .collect(),
        ),
    )])
}

/// The value of the variable `name` of `session`.
pub(crate) fn variable(session: &ItemSession, name: &'static str) -> Option<VariableValue> {
    session.variable(&Identifier::from_static(name))
}

/// The setup of a session with the seed 1 and nothing supplied, which counts
/// one attempt and validates no response.
pub(crate) fn setup() -> ItemSetup {
    ItemSetup {
        seed: 1,
        context: Context::default(),
        template_defaults: BTreeMap::new(),
        validate_responses: false,
        max_attempts: 1,
    }
}
