//! The feature check: each feature a fixture lists is an identifier of
//! Appendix A of the Conformance Certification Guide, and one that a document
//! can use, a [`Feature`] of `provatia-qti`, is one that the QTI documents or
//! the PNP document of the fixture use. A feature that no document uses by
//! interpretation INT-024, such as T-14 or a feature of content packaging, is
//! not checked against the documents. No document uses a feature beyond the
//! level at which its fixture counts, and each feature the guide requires is
//! carried by a fixture. Those it leaves elective are the coverage check's.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::pnp::PnpDocument;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, DocumentError, Feature,
    xml,
};

use super::Fixture;
use crate::certification::{Identifier, Requirement, level_of};
use crate::{PNP, QTI, Result};

/// Each problem of the features `fixture` lists: a document of the fixture
/// that does not read, prefixed with its path, unless the fixture expects the
/// creation of its session to be rejected, whose documents may be ones that do
/// not read; a listed feature that is no identifier of Appendix A, or that
/// none of its documents uses; and a feature that a document uses and the
/// level at which the fixture counts does not require, for which an
/// implementation of that level would fail the fixture.
pub(crate) fn problems(fixture: &Fixture) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let mut used = BTreeMap::new();
    for path in fixture.documents()? {
        let name = path.strip_prefix(&fixture.directory)?.display().to_string();
        match features(&crate::read(&path)?) {
            Ok(features) => {
                for feature in features {
                    used.entry(feature).or_insert_with(|| name.clone());
                }
            }
            Err(_) if fixture.rejects_session() => {}
            Err(error) => problems.push(format!("{}: {name}: {error}", fixture.id)),
        }
    }
    let mut listed = Vec::new();
    for token in fixture.features() {
        let Some(identifier) = Identifier::parse(&token) else {
            problems.push(format!(
                "{}: lists {token}, which Appendix A of the Conformance Certification Guide does not list",
                fixture.id
            ));
            continue;
        };
        listed.push(identifier);
        if Feature::from_token(&token).is_some_and(|feature| !used.contains_key(&feature)) {
            problems.push(format!(
                "{}: lists {token}, which none of its documents uses",
                fixture.id
            ));
        }
    }
    if let Some(level) = level_of(&listed) {
        for (feature, name) in &used {
            let requirement = Identifier::parse(feature.token()).map(Identifier::requirement);
            if let Some(requirement) = requirement.filter(|requirement| *requirement > level) {
                problems.push(format!(
                    "{}: {name} uses {}, {requirement}, and the features it lists count it at the {level} level",
                    fixture.id,
                    feature.token()
                ));
            }
        }
    }
    Ok(problems)
}

/// A problem for each feature that a level of the guide or Elevated
/// Accessibility certification requires and none of `fixtures` carries.
pub(crate) fn unshown(fixtures: &[Fixture]) -> Vec<String> {
    uncarried(fixtures, |requirement| requirement != Requirement::Elective)
        .map(|token| {
            format!(
                "no fixture carries {token}, which the Conformance Certification Guide requires"
            )
        })
        .collect()
}

/// The features that none of `fixtures` carries, of those whose requirement
/// `asked` holds for.
pub(crate) fn uncarried(
    fixtures: &[Fixture],
    asked: impl Fn(Requirement) -> bool,
) -> impl Iterator<Item = String> {
    let carried: BTreeSet<String> = fixtures.iter().flat_map(Fixture::features).collect();
    Identifier::all()
        .filter(move |identifier| asked(identifier.requirement()))
        .map(|identifier| identifier.to_string())
        .filter(move |token| !carried.contains(token))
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

    /// qti/conformance-suite#Feature that no document uses
    #[test]
    fn a_listed_feature_that_no_document_uses_is_a_problem() {
        let (fixture, _directory) = fixture(&["T-2", "T-6"], TIMED_PART);
        let found = problems(&fixture).expect("the documents are read");
        assert_eq!(
            found,
            ["runtime/orbits: lists T-2, which none of its documents uses"]
        );
    }

    /// qti/conformance-suite#Document beyond the level of its fixture
    #[test]
    fn a_feature_used_beyond_the_level_of_the_fixture_is_a_problem() {
        let found = |features: &[&str]| {
            let (fixture, _directory) = fixture(features, TIMED_PART);
            problems(&fixture).expect("the documents are read")
        };
        assert_eq!(
            found(&["S-7"]),
            [
                "runtime/orbits: test.xml uses T-6, elective, and the features it lists count it at the Basic level",
                "runtime/orbits: test.xml uses S-4, Advanced, and the features it lists count it at the Basic level"
            ]
        );
        assert_eq!(found(&["S-7", "S-4", "T-6"]), Vec::<String>::new());
        assert_eq!(found(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_feature_no_document_can_use_is_not_checked() {
        let (fixture, _directory) = fixture(&["T-14", "P-2"], TIMED_PART);
        let found = problems(&fixture).expect("the documents are read");
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn a_document_that_does_not_read_is_a_problem() {
        let invalid = TIMED_PART.replace(r#"max-time="60""#, r#"max-time="soon""#);
        let (fixture, _directory) = fixture(&["T-6"], &invalid);
        let found = problems(&fixture).expect("the documents are read");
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
        let found = problems(&fixture).expect("the documents are read");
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
        let found = problems(&fixture).expect("the documents are read");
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
        let found = problems(&fixture).expect("the documents are read");
        assert!(
            found[0].starts_with("runtime/orbits: pnp.xml: "),
            "{found:?}"
        );
    }

    #[test]
    fn an_identifier_appendix_a_does_not_list_is_a_problem() {
        let (fixture, _directory) = fixture(&["Q-22"], TIMED_PART);
        let found = problems(&fixture).expect("the documents are read");
        assert_eq!(
            found,
            [
                "runtime/orbits: lists Q-22, which Appendix A of the Conformance Certification Guide does not list"
            ]
        );
    }

    /// qti/conformance-suite#Required feature without a fixture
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
