//! Views by role: what each view of an item shows.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::BodyPart;
use provatia_qti::xml::{self, Attribute, Element, Name, Node};
use provatia_qti::{AssessmentItem, AssessmentStimulus, View};

use crate::support;
use crate::support::corpus::{self, Kind, QTI};

/// The namespace declarations of a root element of the documents written
/// for these tests.
const NAMESPACES: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude""#;

/// What no candidate view may hold, as the requirement "Content the
/// candidate view omits" of
/// `specs/qti/content-inspection` lists it, by the QTI elements that hold
/// it. A rubric block of another view is checked apart, by its `view`.
const HIDDEN_FROM_CANDIDATES: [(&str, &[&str]); 6] = [
    ("a correct response", &["qti-correct-response"]),
    ("a mapping", &["qti-mapping", "qti-area-mapping"]),
    (
        "a processing rule",
        &[
            "qti-response-processing",
            "qti-template-processing",
            "qti-outcome-processing",
            "qti-response-condition",
            "qti-set-outcome-value",
            "qti-lookup-outcome-value",
            "qti-exit-response",
            "qti-response-processing-fragment",
            "qti-template-condition",
            "qti-set-template-value",
            "qti-set-correct-response",
            "qti-set-default-value",
            "qti-template-constraint",
            "qti-exit-template",
            "qti-outcome-condition",
            "qti-exit-test",
            "qti-outcome-processing-fragment",
        ],
    ),
    ("an outcome declaration", &["qti-outcome-declaration"]),
    (
        "a template or context declaration, or a template default",
        &[
            "qti-template-declaration",
            "qti-context-declaration",
            "qti-template-default",
        ],
    ),
    (
        "feedback content",
        &[
            "qti-modal-feedback",
            "qti-feedback-block",
            "qti-feedback-inline",
            "qti-test-feedback",
        ],
    ),
];

/// What of [`HIDDEN_FROM_CANDIDATES`] the tree of `element` holds, and the
/// rubric blocks it holds of views other than the candidate's, each as
/// what it is and the position of its element.
fn hidden_from_candidates(element: &Element) -> Vec<(&'static str, String)> {
    let mut hidden = Vec::new();
    if element.name.namespace.as_deref() == Some(QTI) {
        let local = element.name.local.as_str();
        if let Some((what, _)) = HIDDEN_FROM_CANDIDATES
            .iter()
            .find(|(_, names)| names.contains(&local))
        {
            hidden.push((*what, element.position.to_string()));
        }
        let shown_to_candidates = element.attribute(None, "view").is_some_and(|view| {
            view.value
                .split_ascii_whitespace()
                .any(|token| token == "candidate")
        });
        if local == "qti-rubric-block" && !shown_to_candidates {
            hidden.push((
                "a rubric block of another view",
                element.position.to_string(),
            ));
        }
    }
    for child in element.elements() {
        hidden.extend(hidden_from_candidates(child));
    }
    hidden
}

/// A choice item with a prompt, a correct response, a mapping, response
/// processing, and inline, block, and modal feedback.
const CHOICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons of Mars" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>PHOBOS</qti-value></qti-correct-response>
    <qti-mapping default-value="0"><qti-map-entry map-key="PHOBOS" mapped-value="1"/></qti-mapping>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which moon of Mars is the larger?</qti-prompt>
      <qti-simple-choice identifier="PHOBOS">Phobos <qti-feedback-inline outcome-identifier="FEEDBACK" identifier="PHOBOS" show-hide="show">Right.</qti-feedback-inline></qti-simple-choice>
      <qti-simple-choice identifier="DEIMOS">Deimos</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="DEIMOS" show-hide="show"><qti-content-body><p>Deimos is the smaller.</p></qti-content-body></qti-feedback-block>
  </qti-item-body>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-map-response identifier="RESPONSE"/></qti-set-outcome-value>
    <qti-set-outcome-value identifier="FEEDBACK"><qti-variable identifier="RESPONSE"/></qti-set-outcome-value>
  </qti-response-processing>
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="PHOBOS" show-hide="show"><qti-content-body><p>Phobos it is.</p></qti-content-body></qti-modal-feedback>
</qti-assessment-item>
"#;

/// An extended text item with a rubric block for scorers and one for
/// candidates.
const EXTENDED_TEXT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Life on Mars" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>
    <qti-rubric-block use="instructions" view="candidate"><qti-content-body><p>Write two paragraphs.</p></qti-content-body></qti-rubric-block>
    <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Award a point for each piece of evidence.</p></qti-content-body></qti-rubric-block>
    <qti-extended-text-interaction response-identifier="RESPONSE">
      <qti-prompt>Could Mars have held life?</qti-prompt>
    </qti-extended-text-interaction>
  </qti-item-body>
</qti-assessment-item>
"#;

/// The `use` of each rubric block of `item`'s body, in document order.
fn rubric_uses(item: &AssessmentItem) -> Vec<String> {
    let mut uses = Vec::new();
    if let Some(body) = &item.item_body {
        body.visit(|part| {
            if let BodyPart::RubricBlock(block) = part {
                uses.push(block.rubric_use.to_string());
            }
        });
    }
    uses
}

/// The rubric block of a test or an item body shown to `view` alone,
/// holding the view's name.
fn rubric_block(view: View) -> String {
    format!(
        r#"<qti-rubric-block use="instructions" view="{view}"><qti-content-body><p>For {view}.</p></qti-content-body></qti-rubric-block>"#
    )
}

/// A rubric block for each view, in the order of [`View::ALL`].
fn rubric_blocks() -> String {
    View::ALL.iter().copied().map(rubric_block).collect()
}

/// A choice item with a rubric block for each view, a correct response,
/// response processing, and inline, block, and modal feedback.
fn item_with_a_rubric_block_per_view() -> String {
    format!(
        r#"<qti-assessment-item {NAMESPACES} identifier="mars" title="Mars" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>MARS</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    {rubric_blocks}
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is red?</qti-prompt>
      <qti-simple-choice identifier="MARS">Mars <qti-feedback-inline outcome-identifier="FEEDBACK" identifier="MARS" show-hide="show">Right.</qti-feedback-inline></qti-simple-choice>
      <qti-simple-choice identifier="VENUS">Venus</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="VENUS" show-hide="show"><qti-content-body><p>Venus is yellow.</p></qti-content-body></qti-feedback-block>
  </qti-item-body>
  <qti-response-processing>
    <qti-set-outcome-value identifier="FEEDBACK"><qti-variable identifier="RESPONSE"/></qti-set-outcome-value>
  </qti-response-processing>
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="MARS" show-hide="show"><qti-content-body><p>Mars it is.</p></qti-content-body></qti-modal-feedback>
</qti-assessment-item>"#,
        rubric_blocks = rubric_blocks()
    )
}

/// The `view` view of the item with a rubric block for each view, once it is
/// checked to hold the rubric block for `view` alone.
fn view_by_rubric_blocks(view: View) -> AssessmentItem {
    let item = AssessmentItem::read(&item_with_a_rubric_block_per_view())
        .expect("the item reads")
        .view(view);
    let markup = item.to_xml();
    for shown in View::ALL {
        assert_eq!(
            markup.matches(&format!(r#"view="{shown}""#)).count(),
            usize::from(*shown == view),
            "the {view} view holds rubric blocks for {shown}:\n{markup}"
        );
    }
    item
}

/// qti/content-inspection#Candidate view of a choice item
#[test]
fn candidate_view_of_a_choice_item_holds_its_prompt_and_choices_alone() {
    let item = AssessmentItem::read(CHOICE).expect("the item reads");
    let candidate = item.view(View::Candidate);
    let markup = candidate.to_xml();
    for revealing in [
        "qti-correct-response",
        "qti-mapping",
        "qti-outcome-declaration",
        "qti-response-processing",
        "qti-feedback-inline",
        "qti-feedback-block",
        "qti-modal-feedback",
    ] {
        assert!(
            !markup.contains(revealing),
            "the candidate view contains {revealing}:\n{markup}"
        );
    }
    for shown in [
        "Which moon of Mars is the larger?",
        r#"<qti-simple-choice identifier="PHOBOS">"#,
        r#"<qti-simple-choice identifier="DEIMOS">"#,
    ] {
        assert!(
            markup.contains(shown),
            "the candidate view lacks {shown}:\n{markup}"
        );
    }
    // The item's content names no outcome variable, so its view reads back.
    assert_eq!(
        AssessmentItem::read(&markup).expect("the view reads"),
        candidate,
        "the view reads back to itself"
    );
    support::validate(&[("the candidate view of the choice item", markup)]);
}

#[test]
fn a_candidate_view_names_the_outcome_variables_its_content_prints() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-outcome-declaration identifier="ATTEMPTS" cardinality="single" base-type="integer"/>
             <qti-item-body><p>Attempts so far: <qti-printed-variable identifier="ATTEMPTS"/></p></qti-item-body>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let candidate = item.view(View::Candidate);
    assert_eq!(candidate.outcome_declarations, []);
    assert_eq!(candidate.item_body, item.item_body);
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&candidate.to_xml())),
        ["4:25: qti-printed-variable names ATTEMPTS, which the item does not declare"],
        "a view is to be presented, not read back"
    );
}

/// qti/content-inspection#Template default that makes the correct response
#[test]
fn a_candidate_view_holds_no_template_processing_or_declaration() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-context-declaration identifier="MOON" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>phobos</qti-value></qti-default-value>
             </qti-context-declaration>
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
             <qti-template-declaration identifier="ANSWER" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>phobos</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-processing>
               <qti-set-correct-response identifier="RESPONSE"><qti-variable identifier="ANSWER"/></qti-set-correct-response>
             </qti-template-processing>
             <qti-item-body>
               <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
                 <qti-simple-choice identifier="phobos">Phobos</qti-simple-choice>
                 <qti-simple-choice identifier="titan">Titan</qti-simple-choice>
               </qti-choice-interaction>
             </qti-item-body>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    for candidate in [
        item.view(View::Candidate),
        item.candidate_view_with_feedback(),
    ] {
        assert_eq!(candidate.template_processing, None);
        assert_eq!(candidate.template_declarations, []);
        assert_eq!(candidate.context_declarations, []);
    }
    let scorer = item.view(View::Scorer);
    assert_eq!(scorer.template_declarations, item.template_declarations);
    assert_eq!(scorer.context_declarations, item.context_declarations);
}

/// qti/content-inspection#Scorer view
#[test]
fn scorer_view_holds_the_rubric_block_for_scorers_alone() {
    let item = AssessmentItem::read(EXTENDED_TEXT).expect("the item reads");
    assert_eq!(rubric_uses(&item.view(View::Scorer)), ["scoring"]);
    assert_eq!(rubric_uses(&item.view(View::Candidate)), ["instructions"]);
    assert_eq!(rubric_uses(&item.view(View::Tutor)), Vec::<String>::new());
}

#[test]
fn candidate_view_removes_feedback_from_the_fallback_of_an_inclusion() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="moons" title="Moons" time-dependent="false">
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <xi:include href="passage.xml"><xi:fallback><p>Mars has two moons.</p><qti-feedback-block outcome-identifier="FEEDBACK" identifier="A"><qti-content-body><p>Phobos and Deimos.</p></qti-content-body></qti-feedback-block></xi:fallback></xi:include>
             </qti-item-body>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let markup = item.view(View::Candidate).to_xml();
    assert!(
        !markup.contains("qti-feedback-block"),
        "the candidate view contains feedback:\n{markup}"
    );
    assert!(
        markup.contains("<p>Mars has two moons.</p>"),
        "the candidate view lacks the fallback's paragraph:\n{markup}"
    );
}

#[test]
fn the_views_but_the_candidates_show_an_item_without_rubric_blocks_whole() {
    let item = AssessmentItem::read(&support::document("content/planets/items/item-2.xml"))
        .expect("the item reads");
    for view in [
        View::Author,
        View::Proctor,
        View::Scorer,
        View::TestConstructor,
        View::Tutor,
    ] {
        assert_eq!(item.view(view), item);
    }
}

#[test]
fn every_view_but_the_candidates_holds_its_rubric_blocks_and_the_scoring() {
    for view in View::ALL.iter().copied() {
        if view == View::Candidate {
            continue;
        }
        let markup = view_by_rubric_blocks(view).to_xml();
        for kept in [
            "qti-correct-response",
            "qti-outcome-declaration",
            "qti-response-processing",
            "qti-feedback-inline",
            "qti-feedback-block",
            "qti-modal-feedback",
        ] {
            assert!(
                markup.contains(kept),
                "the {view} view lacks {kept}:\n{markup}"
            );
        }
    }
}

#[test]
fn candidate_view_holds_the_rubric_blocks_for_candidates_and_no_scoring_or_feedback() {
    let markup = view_by_rubric_blocks(View::Candidate).to_xml();
    for revealing in [
        "qti-correct-response",
        "qti-outcome-declaration",
        "qti-response-processing",
        "qti-feedback-inline",
        "qti-feedback-block",
        "qti-modal-feedback",
    ] {
        assert!(
            !markup.contains(revealing),
            "the candidate view contains {revealing}:\n{markup}"
        );
    }
    support::validate(&[("the candidate view of the item", markup)]);
}

#[test]
fn no_candidate_view_of_the_corpus_holds_what_the_candidate_may_not_see() {
    let excluded = corpus::exclusions();
    let mut held_by_the_corpus: BTreeMap<&str, usize> = BTreeMap::new();
    for (path, text, kind) in corpus::documents() {
        if kind != Kind::Item || excluded.contains_key(&path) {
            continue;
        }
        let view = AssessmentItem::read(&text)
            .unwrap_or_else(|error| panic!("{path} does not read:\n{error}"))
            .view(View::Candidate)
            .to_xml();
        let document = xml::parse(&text).expect("the document is well-formed");
        for (what, _) in hidden_from_candidates(&document) {
            *held_by_the_corpus.entry(what).or_default() += 1;
        }
        let view = xml::parse(&view).expect("the view is well-formed");
        let hidden = hidden_from_candidates(&view);
        assert!(
            hidden.is_empty(),
            "{path}: the candidate view holds {hidden:?}"
        );
    }
    let held: Vec<&str> = held_by_the_corpus.into_keys().collect();
    let mut expected: Vec<&str> = HIDDEN_FROM_CANDIDATES
        .iter()
        .map(|(what, _)| *what)
        .collect();
    expected.push("a rubric block of another view");
    expected.sort_unstable();
    assert_eq!(
        held, expected,
        "the corpus holds each kind of hidden content"
    );
}

/// qti/content-inspection#Title that tells the answer
#[test]
fn a_candidate_view_holds_neither_the_items_title_nor_that_of_its_stimulus() {
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item {NAMESPACES} identifier="moon" title="Answer: Phobos" time-dependent="false">
  <qti-assessment-stimulus-ref identifier="passage" href="passage.xml" title="Text on Phobos"/>
  <qti-item-body><p>Name the larger moon of Mars.</p></qti-item-body>
</qti-assessment-item>"#
    ))
    .expect("the item reads");
    let candidate = item.view(View::Candidate).to_xml();
    assert!(
        candidate.contains(r#"href="passage.xml""#) && !candidate.contains("Phobos"),
        "{candidate}"
    );
    let scorer = item.view(View::Scorer).to_xml();
    assert_eq!(scorer.matches("Phobos").count(), 2, "{scorer}");
    support::validate(&[("the candidate view of the item", candidate)]);
}

/// qti/content-inspection#Label that tells the answer
#[test]
fn a_candidate_view_holds_nothing_that_a_tool_wrote_for_itself() {
    let told = r#"label="Phobos" tool-name="Phobos" tool-version="Phobos""#;
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item {NAMESPACES} identifier="moon" title="Moon" {told} time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body label="Phobos">
    <video><source src="a.mp4" type="video/mp4"/><track src="a.vtt" srclang="en" label="English"/></video>
    <qti-choice-interaction response-identifier="RESPONSE" label="Phobos"><qti-simple-choice identifier="A" label="Phobos">The larger</qti-simple-choice></qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>"#
    ))
    .expect("the item reads");
    let stimulus = AssessmentStimulus::read(&format!(
        r#"<qti-assessment-stimulus {NAMESPACES} identifier="moons" title="Phobos" {told}><qti-stimulus-body label="Phobos"><p label="Phobos">Mars has two.</p></qti-stimulus-body></qti-assessment-stimulus>"#
    ))
    .expect("the stimulus reads");
    let of_item = item.view(View::Candidate).to_xml();
    assert!(of_item.contains(r#"label="English""#), "{of_item}");
    let of_stimulus = stimulus.candidate_view().to_xml();
    assert!(
        of_stimulus.contains("<p>Mars has two.</p>"),
        "{of_stimulus}"
    );
    for shown in [of_item, of_stimulus] {
        assert!(!shown.contains("Phobos"), "{shown}");
    }
    assert_eq!(item.view(View::Author), item);
}

/// The names of the elements of the tree of `element`, in document order,
/// each with whether QTI defines it.
fn names(element: &Element) -> Vec<(bool, String)> {
    let of_qti = element.name.namespace.as_deref() == Some(QTI);
    let mut found = vec![(of_qti, element.name.local.clone())];
    found.extend(element.elements().flat_map(names));
    found
}

/// The element of `tree` before which `index` others begin.
fn element_at<'a>(tree: &'a mut Element, index: &mut usize) -> Option<&'a mut Element> {
    if *index == 0 {
        return Some(tree);
    }
    *index -= 1;
    tree.content.iter_mut().find_map(|node| match node {
        Node::Element(element) => element_at(element, index),
        Node::Text { .. } => None,
    })
}

/// A label on one element of each name in the corpus that may have one.
#[test]
fn a_candidate_view_holds_the_labels_of_tracks_and_materials_alone() {
    let excluded = corpus::exclusions();
    let (mut tried, mut read, mut held) = (BTreeSet::new(), 0, BTreeSet::new());
    for (path, text, kind) in corpus::documents() {
        if kind != Kind::Item || excluded.contains_key(&path) {
            continue;
        }
        let document = xml::parse(&text).expect("the document is well-formed");
        for (mut index, (of_qti, name)) in names(&document).into_iter().enumerate() {
            if !of_qti || !tried.insert(name.clone()) {
                continue;
            }
            let mut labelled = document.clone();
            let element = element_at(&mut labelled, &mut index).expect("the tree holds it");
            element
                .attributes
                .retain(|attribute| attribute.name.local != "label");
            element.attributes.push(Attribute {
                name: Name {
                    namespace: None,
                    local: "label".to_owned(),
                },
                qualified: "label".to_owned(),
                value: "TOLD".to_owned(),
                position: element.position,
            });
            let Ok(item) = AssessmentItem::read_tree(&labelled) else {
                continue;
            };
            read += 1;
            if item.view(View::Candidate).to_xml().contains("TOLD") {
                held.insert(name);
            }
        }
    }
    assert!(read > 70, "only {read} elements may have a label");
    let held: Vec<_> = held.iter().map(String::as_str).collect();
    assert_eq!(held, ["qti-digital-material", "track"]);
}

/// qti/content-inspection#Feedback in a catalog card
#[test]
fn a_candidate_view_holds_the_cards_of_a_catalog_without_their_feedback() {
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item {NAMESPACES} identifier="mars" title="Mars" time-dependent="false">
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body><p data-catalog-idref="moons">Name a moon.</p></qti-item-body>
  <qti-catalog-info><qti-catalog id="moons"><qti-card support="linguistic-guidance"><qti-html-content><p>A moon orbits a planet.<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="hint" show-hide="show"> Phobos is one.</qti-feedback-inline></p></qti-html-content></qti-card></qti-catalog></qti-catalog-info>
</qti-assessment-item>"#
    ))
    .expect("the item reads");
    let candidate = item.view(View::Candidate).to_xml();
    assert!(
        candidate.contains("<p>A moon orbits a planet.</p>") && !candidate.contains("Phobos"),
        "{candidate}"
    );
    assert!(item.view(View::Tutor).to_xml().contains("Phobos"));
}

/// A catalog `id` whose card holds `card`.
fn catalog(id: &str, card: &str) -> String {
    format!(
        r#"<qti-catalog id="{id}"><qti-card support="spoken"><qti-html-content>{card}</qti-html-content></qti-card></qti-catalog>"#
    )
}

/// The catalogs `catalogs` in the element that holds them.
fn catalog_info(catalogs: &[String]) -> String {
    format!("<qti-catalog-info>{}</qti-catalog-info>", catalogs.concat())
}

/// Feedback whose content refers to the catalog `id`.
fn feedback_naming(id: &str) -> String {
    format!(
        r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="hint" show-hide="show"><qti-content-body><p data-catalog-idref="{id}">Phobos.</p></qti-content-body></qti-feedback-block>"#
    )
}

/// The item of the companion materials `materials` and the body `body`, whose
/// variables `RESPONSE`, `FEEDBACK`, and `MOON` its content may name, with
/// `after` after the body.
fn item_of(materials: &str, body: &str, after: &str) -> AssessmentItem {
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item {NAMESPACES} xmlns:ssml="http://www.w3.org/2001/10/synthesis" xmlns:v="urn:example:vendor" identifier="mars" title="Mars" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="MOON" cardinality="single" base-type="identifier"/>
  <qti-companion-materials-info>{materials}</qti-companion-materials-info>
  <qti-item-body>{body}</qti-item-body>
  {after}
</qti-assessment-item>"#
    ))
    .expect("the item reads")
}

/// The `id` of each catalog that the `view` view of `item` holds, wherever it
/// stands, in document order.
fn catalogs(item: &AssessmentItem, view: View) -> Vec<String> {
    let markup = item.view(view).to_xml();
    let catalogs = markup.split(r#"<qti-catalog id=""#).skip(1);
    catalogs
        .filter_map(|rest| Some(rest.split_once('"')?.0.to_owned()))
        .collect()
}

/// qti/content-inspection#Catalog of what a view omits
#[test]
fn a_view_omits_the_catalogs_that_only_what_it_omits_refers_to() {
    let item = item_of(
        "",
        &format!(
            r#"<qti-rubric-block use="scoring" view="scorer" data-catalog-idref="rubric"><qti-content-body><p>Phobos.</p></qti-content-body></qti-rubric-block>
    <qti-custom-interaction response-identifier="RESPONSE"><p data-catalog-idref="custom">Name a moon.</p></qti-custom-interaction>
    <p data-catalog-idref="body">Mars.</p>{}{}"#,
            feedback_naming("body"),
            feedback_naming("feedback"),
        ),
        &format!(
            r#"{}<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="hint" show-hide="show"><qti-content-body><p data-catalog-idref="modal">Phobos.</p></qti-content-body></qti-modal-feedback>"#,
            catalog_info(
                &["rubric", "custom", "body", "feedback", "modal"].map(|id| catalog(id, id))
            ),
        ),
    );
    assert_eq!(catalogs(&item, View::Candidate), ["custom", "body"]);
    assert_eq!(
        catalogs(&item, View::Tutor),
        ["custom", "body", "feedback", "modal"]
    );
    assert_eq!(item.view(View::Scorer), item);
}

/// qti/content-inspection#Catalog that only omitted content leads to
#[test]
fn a_view_omits_the_catalogs_that_only_what_it_omits_leads_to() {
    let item = item_of(
        "",
        r#"<p data-catalog-idref="question">Name a moon.</p>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="hint" show-hide="show"><qti-content-body><p data-catalog-idref="feedback"><ssml:emphasis><b data-catalog-idref="in-speech">Phobos.</b></ssml:emphasis></p></qti-content-body></qti-feedback-block>"#,
        &catalog_info(&[
            catalog(
                "question",
                r#"<p>Name a <span data-catalog-idref="moon">moon</span>.<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="hint" show-hide="show" data-catalog-idref="in-card">Phobos.</qti-feedback-inline></p>"#,
            ),
            catalog("moon", "A moon orbits a planet."),
            catalog("feedback", r#"<b data-catalog-idref="answer">Phobos.</b>"#),
            catalog("answer", r#"<b data-catalog-idref="feedback">Phobos.</b>"#),
            catalog("in-speech", "Phobos."),
            catalog("in-card", "Phobos."),
        ]),
    );
    assert_eq!(catalogs(&item, View::Candidate), ["question", "moon"]);
    assert_eq!(item.view(View::Tutor), item);
}

/// qti/content-inspection#Catalog inside content that a view holds
#[test]
fn a_view_omits_the_catalogs_of_omitted_content_from_the_content_it_holds() {
    let holding = |held: &str, omitted: &str| {
        catalog_info(&[catalog(held, "Mars."), catalog(omitted, "Phobos.")])
    };
    let feedback = ["f1", "f2", "f3"].map(feedback_naming).concat();
    let item = item_of(
        "",
        &format!(
            r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body><p data-catalog-idref="c1">Read.</p></qti-content-body>{}</qti-rubric-block>
    <qti-template-block template-identifier="MOON" identifier="phobos" show-hide="show"><qti-content-body><p data-catalog-idref="c2">Mars.</p></qti-content-body>{}</qti-template-block>
    <qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:example:orbit" module="orbit"><qti-interaction-markup><p data-catalog-idref="c3">Draw.</p></qti-interaction-markup>{}</qti-portable-custom-interaction>
    {feedback}"#,
            holding("c1", "f1"),
            holding("c2", "f2"),
            holding("c3", "f3"),
        ),
        "",
    );
    assert_eq!(catalogs(&item, View::Candidate), ["c1", "c2", "c3"]);
    assert_eq!(catalogs(&item, View::Tutor), ["c2", "f2", "c3", "f3"]);
}

/// qti/content-inspection#Catalog of the companion materials
#[test]
fn a_view_omits_the_catalogs_of_what_it_omits_of_the_companion_materials() {
    let item = item_of(
        r#"<v:map data-catalog-idref="map">Mars<qti-rubric-block use="scoring" view="scorer" data-catalog-idref="key">Phobos.</qti-rubric-block></v:map>"#,
        &format!("<p>Name a moon.</p>{}", feedback_naming("map")),
        &catalog_info(&["map", "key"].map(|id| catalog(id, id))),
    );
    assert_eq!(catalogs(&item, View::Candidate), ["map"]);
    assert_eq!(item.view(View::Scorer), item);
}

/// qti/content-inspection#Correct response in a vendor's element outside the content
#[test]
fn a_candidate_view_holds_no_answer_in_a_vendors_element_outside_the_content() {
    let key = r#"<v:key xmlns:v="urn:example:vendor">kept<qti-correct-response><qti-value>phobos</qti-value></qti-correct-response><qti-rubric-block use="scoring" view="scorer">phobos</qti-rubric-block><qti-catalog-info><qti-catalog id="key"><qti-card support="spoken"><qti-html-content>phobos</qti-html-content></qti-card></qti-catalog></qti-catalog-info></v:key>"#;
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item {NAMESPACES} identifier="mars" title="Mars" time-dependent="false"><qti-companion-materials-info>{key}</qti-companion-materials-info></qti-assessment-item>"#
    ))
    .expect("the item reads");
    let candidate = item.view(View::Candidate).to_xml();
    assert!(candidate.contains(">kept<"), "{candidate}");
    assert!(!candidate.contains("phobos"), "{candidate}");
}
