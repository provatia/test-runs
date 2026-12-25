//! What a candidate may not see, wherever an item holds it: hidden
//! feedback, the rubric blocks of another role, and correct responses are
//! in neither the `candidate` view of the item nor the item as presented.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use provatia_qti::xml::{self, Element, Node};
use provatia_qti::{AssessmentItem, InteractionKind, View};
use provatia_qti_runtime::{Feedback, ItemContent, ItemSession};

use crate::support::repository;

/// The text of each element of [`WITHHELD`], and of nothing else.
const TEXT: &str = "Withheld from the candidate";

/// Elements withheld from the candidate, each in the places that admit it:
/// feedback shown once the outcome `HELD`, which nothing sets, matches, a
/// rubric block of scorers, and a correct response, which only content kept
/// as written admits in a body.
const WITHHELD: [&str; 4] = [
    r#"<qti-feedback-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" outcome-identifier="HELD" identifier="held" show-hide="show"><qti-content-body><p>Withheld from the candidate</p></qti-content-body></qti-feedback-block>"#,
    r#"<qti-feedback-inline xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" outcome-identifier="HELD" identifier="held" show-hide="show">Withheld from the candidate</qti-feedback-inline>"#,
    r#"<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" use="scoring" view="scorer tutor"><qti-content-body><p>Withheld from the candidate</p></qti-content-body></qti-rubric-block>"#,
    r#"<qti-correct-response xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"><qti-value>Withheld from the candidate</qti-value></qti-correct-response>"#,
];

/// Bodies that hold elements of a vendor, which are kept as written: in a
/// custom interaction, which the runtime does not run, in the template of a
/// portable custom interaction, and in an inclusion.
const AS_WRITTEN: [&str; 3] = [
    r#"<qti-custom-interaction response-identifier="RESPONSE"><v:dial><v:face/></v:dial></qti-custom-interaction>"#,
    r#"<qti-portable-custom-interaction response-identifier="RESPONSE" module="dial" custom-interaction-type-identifier="urn:example:dial"><qti-interaction-markup><div/><template><v:dial><v:face/></v:dial></template></qti-interaction-markup></qti-portable-custom-interaction>"#,
    r#"<xi:include href="moons.xml"><v:note><v:line/></v:note><xi:fallback><v:note><v:line/></v:note><p>Mars has two moons.</p></xi:fallback></xi:include>"#,
];

/// An item of `body`, one of [`AS_WRITTEN`].
fn item_as_written(body: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" xmlns:v="urn:example:vendor" identifier="vendor" title="Vendor" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>{body}</qti-item-body>
</qti-assessment-item>"#
    )
}

/// The items under `directory`, in the order of their paths.
fn items(directory: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("the fixtures are there")
        .map(|entry| entry.expect("the entry reads").path())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .flat_map(|path| {
            if path.is_dir() {
                items(&path)
            } else if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("item"))
            {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// Calls `each` with the path to each element under `element`, itself
/// included, as the positions of the nodes that lead to it.
fn paths(element: &Element, path: &mut Vec<usize>, each: &mut impl FnMut(&[usize], &Element)) {
    each(path, element);
    for (position, node) in element.content.iter().enumerate() {
        if let Node::Element(child) = node {
            path.push(position);
            paths(child, path, each);
            path.pop();
        }
    }
}

/// The element of `root` that `path` leads to.
fn at_path<'e>(root: &'e mut Element, path: &[usize]) -> &'e mut Element {
    path.iter().fold(root, |element, position| {
        match &mut element.content[*position] {
            Node::Element(child) => child,
            Node::Text { .. } => panic!("the path leads through elements"),
        }
    })
}

/// `root` with `withheld` in each place of its body: before each node of
/// each element, after the last, and instead of each, so that it is also
/// all that a list holds.
fn placements(root: &Element, withheld: &Element) -> Vec<Element> {
    let mut places = Vec::new();
    let body = root
        .content
        .iter()
        .position(
            |node| matches!(node, Node::Element(child) if child.name.local == "qti-item-body"),
        )
        .expect("the item has a body");
    let Node::Element(content) = &root.content[body] else {
        unreachable!("the body is an element")
    };
    paths(content, &mut vec![body], &mut |path, element| {
        for position in 0..=element.content.len() {
            for replaced in [0, 1] {
                if position + replaced <= element.content.len() {
                    places.push((path.to_vec(), position, replaced));
                }
            }
        }
    });
    places
        .into_iter()
        .map(|(path, position, replaced)| {
            let mut changed = root.clone();
            at_path(&mut changed, &path).content.splice(
                position..position + replaced,
                [Node::Element(withheld.clone())],
            );
            changed
        })
        .collect()
}

/// `root` with the outcome `HELD` declared.
fn with_outcome(mut root: Element) -> Element {
    let declaration = xml::parse(
        r#"<qti-outcome-declaration xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="HELD" cardinality="single" base-type="identifier"/>"#,
    )
    .expect("the declaration is well-formed");
    let after = root
        .content
        .iter()
        .rposition(|node| {
            matches!(node, Node::Element(child)
                if ["qti-response-declaration", "qti-outcome-declaration"]
                    .contains(&child.name.local.as_str()))
        })
        .map_or(0, |last| last + 1);
    root.content.insert(after, Node::Element(declaration));
    root
}

/// The interactions of `item`.
fn interactions(item: &AssessmentItem) -> BTreeSet<&'static str> {
    item.describe()
        .interactions
        .iter()
        .map(|used| used.kind.token())
        .collect()
}

/// qti/content-inspection#Withheld content in every place of every interaction
/// qti/item-processing#Withheld content in every place of every interaction
#[test]
fn no_place_of_any_interaction_shows_a_candidate_what_is_withheld() {
    let withheld: Vec<Element> = WITHHELD
        .iter()
        .map(|text| xml::parse(text).expect("the element is well-formed"))
        .collect();
    let mut documents = Vec::new();
    let mut met = BTreeSet::new();
    for text in AS_WRITTEN.map(item_as_written) {
        met.extend(interactions(
            &AssessmentItem::read(&text).expect("the item reads"),
        ));
        documents.push(xml::parse(&text).expect("the item is well-formed"));
    }
    for path in items(&repository().join("conformance/fixtures/runtime")) {
        let text = std::fs::read_to_string(&path).expect("the fixture is there");
        let Ok(item) = AssessmentItem::read(&text) else {
            continue;
        };
        let held = interactions(&item);
        if !held.is_subset(&met) {
            met.extend(held);
            documents.push(xml::parse(&text).expect("the fixture is well-formed"));
        }
    }
    assert_eq!(met.len(), InteractionKind::ALL.len(), "{met:?}");

    let mut presented = [0; WITHHELD.len()];
    for document in documents.into_iter().map(with_outcome) {
        for (withheld, presented) in withheld.iter().zip(&mut presented) {
            for changed in placements(&document, withheld) {
                let Ok(item) = AssessmentItem::read_tree(&changed) else {
                    continue;
                };
                let title = item.title.clone();
                let view = item.view(View::Candidate).to_xml();
                assert!(!view.contains(TEXT), "{title}, the view: {view}");
                let Ok(content) = ItemContent::new(item) else {
                    continue;
                };
                let session = ItemSession::new(&content, 1);
                for feedback in [Feedback::Shown, Feedback::Withheld] {
                    let shown = session.presented(&content, feedback).to_xml();
                    assert!(!shown.contains(TEXT), "{title}, as presented: {shown}");
                    *presented += 1;
                }
            }
        }
    }
    assert!(
        presented.iter().all(|items| *items > 10),
        "{presented:?} items presented with each element"
    );
}
