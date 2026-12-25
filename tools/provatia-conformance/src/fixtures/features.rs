//! The feature check: each feature a fixture lists is an identifier of
//! Appendix A of the Conformance Certification Guide, and one that a document
//! can use, a [`Feature`] of `provatia-qti`, is one that the QTI documents or
//! the PNP document of the fixture use. A feature that no document uses by
//! interpretation INT-024, such as T-14 or a feature of content packaging, is
//! not checked against the documents. A fixture that the coverage matrix names
//! for an element lists the feature of the construct that holds the element,
//! as [`holding`] gives it, wherever the fixture's documents use that feature.
//! Each feature the guide requires is carried by a fixture.

use std::collections::BTreeSet;

use provatia_qti::pnp::PnpDocument;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, DocumentError, Feature,
    InteractionKind, xml,
};

use super::Fixture;
use crate::certification::{Identifier, Requirement};
use crate::files::files;
use crate::matrix::Matrix;
use crate::{PNP, QTI, Result};

/// Each problem of the features `fixture` lists: a document of the fixture
/// that does not read, prefixed with its path, unless the fixture expects the
/// creation of its session to be rejected, whose documents may be ones that do
/// not read; a listed feature that is no identifier of Appendix A, or that
/// none of its documents uses; and the feature of a construct that holds an
/// element `matrix` names the fixture for, which its documents use and it does
/// not list.
pub(crate) fn problems(fixture: &Fixture, matrix: &Matrix) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    let documents = files(&fixture.directory, &|path| {
        path.extension().is_some_and(|extension| extension == "xml")
    })?;
    for path in documents {
        match features(&crate::read(&path)?) {
            Ok(features) => used.extend(features),
            Err(_) if fixture.rejects_session() => {}
            Err(error) => {
                let name = path.strip_prefix(&fixture.directory).unwrap_or(&path);
                problems.push(format!("{}: {}: {error}", fixture.id, name.display()));
            }
        }
    }
    let listed = fixture.features();
    for token in &listed {
        if Identifier::parse(token).is_none() {
            problems.push(format!(
                "{}: lists {token}, which Appendix A of the Conformance Certification Guide does not list",
                fixture.id
            ));
        } else if Feature::from_token(token).is_some_and(|feature| !used.contains(&feature)) {
            problems.push(format!(
                "{}: lists {token}, which none of its documents uses",
                fixture.id
            ));
        }
    }
    let mut unlisted = BTreeSet::new();
    for (key, _) in matrix
        .iter()
        .filter(|(_, entry)| entry.fixtures.contains(&fixture.id))
    {
        for feature in holding(&key.element) {
            let token = feature.token();
            if used.contains(&feature)
                && !listed.iter().any(|listed| listed == token)
                && unlisted.insert(feature)
            {
                problems.push(format!(
                    "{}: the coverage matrix names it for {key}, and it does not list {token}",
                    fixture.id
                ));
            }
        }
    }
    Ok(problems)
}

/// A problem for each feature that a level of the guide or Elevated
/// Accessibility certification requires and none of `fixtures` carries.
pub(crate) fn unshown(fixtures: &[Fixture]) -> Vec<String> {
    let carried: BTreeSet<String> = fixtures.iter().flat_map(Fixture::features).collect();
    Identifier::all()
        .filter(|identifier| identifier.requirement() != Requirement::Elective)
        .map(|identifier| identifier.to_string())
        .filter(|token| !carried.contains(token))
        .map(|token| {
            format!(
                "no fixture carries {token}, which the Conformance Certification Guide requires"
            )
        })
        .collect()
}

/// The features whose construct, as the documentation of [`Feature`] names
/// it, holds the element `element` of the coverage matrix: the feature of
/// an interaction for the interaction and for the choices, gaps, and match
/// sets inside it, and the feature of each other construct that is an
/// element. Where the feature depends on where the element sits, as for
/// time limits, the feature of each place is given, and a fixture's
/// documents decide which it uses. The elements of HTML give none, since
/// their features are those of their attributes, classes, or number.
fn holding(element: &str) -> Vec<Feature> {
    use Feature::{
        AssociateInteraction, CatalogResources, ChoiceInteraction, CompanionMaterials,
        ContextDeclaration, GapMatchInteraction, GraphicAssociateInteraction,
        GraphicGapMatchInteraction, GraphicOrderInteraction, HotspotInteraction,
        HottextInteraction, InlineChoiceInteraction, ItemBody, ItemInclude, ItemOutcomeDeclaration,
        ItemReference, ItemRoot, ItemRubricBlock, ItemStylesheet, ItemTimeLimits, MatchInteraction,
        MathMl, ModalFeedback, OrderInteraction, Ordering, ResponseDeclaration,
        ResponseProcessingRules, ResponseProcessingTemplate, SectionInclude,
        SectionItemSessionControl, SectionReference, SectionRoot, SectionRubricBlock,
        SectionTimeLimits, Selection, StimulusReference, TemplateDeclaration, TemplateProcessing,
        TestFeedback, TestOutcomeDeclaration, TestOutcomeProcessing, TestPart, TestPartFeedback,
        TestPartItemSessionControl, TestPartTimeLimits, TestRubricBlock, TestStylesheet,
        TestTimeLimits,
    };
    if let Some(kind) = InteractionKind::from_token(element) {
        return vec![kind.feature()];
    }
    match element {
        "qti-simple-choice" => vec![ChoiceInteraction, OrderInteraction],
        "qti-simple-associable-choice" => vec![AssociateInteraction, MatchInteraction],
        "qti-simple-match-set" => vec![MatchInteraction],
        "qti-gap" => vec![GapMatchInteraction],
        "qti-gap-text" | "qti-gap-img" => vec![GapMatchInteraction, GraphicGapMatchInteraction],
        "qti-associable-hotspot" => vec![GraphicAssociateInteraction, GraphicGapMatchInteraction],
        "qti-hotspot-choice" => vec![HotspotInteraction, GraphicOrderInteraction],
        "qti-hottext" => vec![HottextInteraction],
        "qti-inline-choice" => vec![InlineChoiceInteraction],
        "qti-outcome-declaration" => vec![TestOutcomeDeclaration, ItemOutcomeDeclaration],
        "qti-assessment-item" => vec![ItemRoot],
        "qti-item-body" => vec![ItemBody],
        "qti-test-part" => vec![TestPart],
        "qti-assessment-section" => vec![SectionRoot],
        "qti-assessment-item-ref" => vec![ItemReference],
        "qti-stylesheet" => vec![TestStylesheet, ItemStylesheet],
        "qti-item-session-control" => vec![TestPartItemSessionControl, SectionItemSessionControl],
        "qti-time-limits" => vec![
            TestTimeLimits,
            TestPartTimeLimits,
            SectionTimeLimits,
            ItemTimeLimits,
        ],
        "qti-test-feedback" => vec![TestPartFeedback, TestFeedback],
        "qti-outcome-processing" => vec![TestOutcomeProcessing],
        "qti-rubric-block" => vec![TestRubricBlock, SectionRubricBlock, ItemRubricBlock],
        "qti-selection" => vec![Selection],
        "qti-ordering" => vec![Ordering],
        "xi:include" => vec![SectionInclude, ItemInclude],
        "qti-assessment-section-ref" => vec![SectionReference],
        "qti-response-declaration" | "qti-correct-response" => vec![ResponseDeclaration],
        "qti-template-declaration" => vec![TemplateDeclaration],
        "qti-assessment-stimulus-ref" => vec![StimulusReference],
        "qti-template-processing" => vec![TemplateProcessing],
        "qti-response-processing" => vec![ResponseProcessingRules, ResponseProcessingTemplate],
        "qti-modal-feedback" => vec![ModalFeedback],
        "qti-companion-materials-info" => vec![CompanionMaterials],
        "qti-catalog-info" => vec![CatalogResources],
        "qti-context-declaration" => vec![ContextDeclaration],
        "m3:math" => vec![MathMl],
        _ => Vec::new(),
    }
}

/// The features the document `text` uses when it is an item, a test, a
/// section document, a shared stimulus, or a PNP document. Any other
/// document, such as a response processing template or a manifest, uses
/// none.
fn features(text: &str) -> Result<BTreeSet<Feature>, DocumentError> {
    let root = xml::parse(text)?;
    let is = |local| root.name.is(Some(QTI), local);
    Ok(if root.name.is(Some(PNP), "access-for-all-pnp") {
        PnpDocument::read(text)?.conformance_features()
    } else if is("qti-assessment-item") {
        AssessmentItem::read_tree(&root)?.conformance_features()
    } else if is("qti-assessment-test") {
        AssessmentTest::read_tree_with_sections(&root, |_, _| None)?.conformance_features()
    } else if is("qti-assessment-section") {
        AssessmentSection::read_tree(&root)?.conformance_features()
    } else if is("qti-assessment-stimulus") {
        AssessmentStimulus::read_tree(&root)?.conformance_features()
    } else {
        BTreeSet::new()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures::FixtureId;
    use crate::matrix::{Entry, Key};
    use crate::test_material::Scratch;

    /// A test whose only time limits are those of its test part, and whose
    /// sections shuffle.
    const TIMED_PART: &str = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbits" title="Orbits">
      <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
        <qti-time-limits max-time="60"/>
        <qti-assessment-section identifier="S1" title="Orbits" visible="true">
          <qti-ordering shuffle="true"/>
          <qti-assessment-item-ref identifier="I1" href="item.xml"/>
        </qti-assessment-section>
      </qti-test-part>
    </qti-assessment-test>"#;

    /// The fixture `runtime/orbits`, listing `features`, in a directory of its
    /// own holding `test.xml`, whose text is `test`, and a file that is no QTI
    /// document.
    fn fixture(features: &[&str], test: &str) -> (Fixture, Scratch) {
        let directory = Scratch::new();
        directory.write("test.xml", test);
        directory.write("notes.txt", "<orbits/>");
        let fixture = Fixture {
            id: FixtureId::new("runtime/orbits"),
            directory: directory.path().to_path_buf(),
            document: json!({ "features": features }),
        };
        (fixture, directory)
    }

    /// A coverage matrix that names `runtime/orbits` for each of `keys`.
    fn naming(keys: &[(&str, Option<&str>)]) -> Matrix {
        keys.iter()
            .map(|(element, attribute)| {
                let entry = Entry {
                    fixtures: vec![FixtureId::new("runtime/orbits")],
                    ..Entry::default()
                };
                (Key::new(element, *attribute), entry)
            })
            .collect()
    }

    #[test]
    fn a_listed_feature_that_no_document_uses_is_a_problem() {
        let (fixture, _directory) = fixture(&["T-2", "T-6"], TIMED_PART);
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(
            found,
            ["runtime/orbits: lists T-2, which none of its documents uses"]
        );
    }

    #[test]
    fn a_feature_no_document_can_use_is_not_checked() {
        let (fixture, _directory) = fixture(&["T-14", "P-1"], TIMED_PART);
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn a_document_that_does_not_read_is_a_problem() {
        let invalid = TIMED_PART.replace(r#"max-time="60""#, r#"max-time="soon""#);
        let (fixture, _directory) = fixture(&["T-6"], &invalid);
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].starts_with("runtime/orbits: test.xml: "),
            "{found:?}"
        );
        assert_eq!(
            found[1],
            "runtime/orbits: lists T-6, which none of its documents uses"
        );
    }

    #[test]
    fn a_fixture_whose_session_is_rejected_may_hold_a_document_that_does_not_read() {
        let invalid = TIMED_PART.replace(r#"max-time="60""#, r#"max-time="soon""#);
        let (mut fixture, _directory) = fixture(&[], &invalid);
        fixture.document["session"] = json!({ "expect": { "rejected": true } });
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn the_features_of_a_pnp_document_are_used_and_one_that_does_not_read_is_a_problem() {
        let (fixture, directory) = fixture(&["T-6", "A-8", "A-27"], TIMED_PART);
        directory.write(
            "pnp.xml",
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
              <answer-masking/>
            </access-for-all-pnp>"#,
        );
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(
            found,
            ["runtime/orbits: lists A-27, which none of its documents uses"]
        );
        directory.write(
            "pnp.xml",
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
              <line-reader highlight-color="yellow"/>
            </access-for-all-pnp>"#,
        );
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert!(
            found[0].starts_with("runtime/orbits: pnp.xml: "),
            "{found:?}"
        );
    }

    #[test]
    fn an_identifier_appendix_a_does_not_list_is_a_problem() {
        let (fixture, _directory) = fixture(&["Q-22"], TIMED_PART);
        let found = problems(&fixture, &Matrix::new()).expect("the documents are read");
        assert_eq!(
            found,
            [
                "runtime/orbits: lists Q-22, which Appendix A of the Conformance Certification Guide does not list"
            ]
        );
    }

    /// qti/conformance-suite#Fixture of an identified feature
    #[test]
    fn a_fixture_the_matrix_names_for_a_construct_lists_its_feature() {
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbits" title="Orbits" time-dependent="false">
          <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
          <qti-item-body>
            <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
              <qti-simple-choice identifier="A">Mars</qti-simple-choice>
            </qti-choice-interaction>
          </qti-item-body>
        </qti-assessment-item>"#;
        let (fixture, directory) = fixture(&["T-6"], TIMED_PART);
        directory.write("item.xml", item);
        let matrix = naming(&[
            ("qti-simple-choice", Some("identifier")),
            ("qti-choice-interaction", Some("min-choices")),
            ("qti-ordering", Some("shuffle")),
            ("qti-time-limits", Some("max-time")),
            ("qti-item-body", None),
        ]);
        assert_eq!(
            problems(&fixture, &matrix).expect("the documents are read"),
            [
                "runtime/orbits: the coverage matrix names it for qti-choice-interaction/@min-choices, and it does not list Q-2",
                "runtime/orbits: the coverage matrix names it for qti-item-body, and it does not list I-7",
                "runtime/orbits: the coverage matrix names it for qti-ordering/@shuffle, and it does not list S-4",
            ]
        );
    }

    #[test]
    fn a_required_feature_that_no_fixture_carries_is_a_problem() {
        let leaving_out = |left_out: &str| {
            let features: Vec<String> = Identifier::all()
                .filter(|identifier| identifier.requirement() != Requirement::Elective)
                .map(|identifier| identifier.to_string())
                .filter(|token| token != left_out)
                .collect();
            [Fixture {
                id: FixtureId::new("runtime/orbits"),
                directory: std::path::PathBuf::new(),
                document: json!({ "features": features }),
            }]
        };
        assert_eq!(unshown(&leaving_out("")), Vec::<String>::new());
        assert_eq!(
            unshown(&leaving_out("A-11")),
            ["no fixture carries A-11, which the Conformance Certification Guide requires"]
        );
    }
}
