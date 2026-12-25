//! Shared stimuli: a stimulus written to hold each attribute passes the
//! round-trip check, and a stimulus body holds blocks only.

use provatia_qti::AssessmentStimulus;

use crate::support;

/// A stimulus with each attribute, a stylesheet, MathML in its body, and a
/// catalog.
const STIMULUS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red-planet" title="The red planet" label="passage" xml:lang="en" tool-name="Planets" tool-version="2" data-source="atlas">
  <qti-stylesheet href="passage.css" type="text/css"/>
  <qti-stimulus-body id="body" class="passage">
    <h2>Mars</h2>
    <p>Mars is the <span data-catalog-idref="fourth">fourth</span> planet from the Sun.</p>
    <math xmlns="http://www.w3.org/1998/Math/MathML"><mn>1.52</mn><mtext>AU</mtext></math>
  </qti-stimulus-body>
  <qti-catalog-info>
    <qti-catalog id="fourth">
      <qti-card support="glossary-on-screen"><qti-html-content>After the third.</qti-html-content></qti-card>
    </qti-catalog>
  </qti-catalog-info>
</qti-assessment-stimulus>
"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn a_stimulus_round_trips() {
    let written = support::round_trip(
        "the stimulus written for the check",
        STIMULUS,
        AssessmentStimulus::read,
        AssessmentStimulus::to_xml,
    );
    support::validate(&[("the stimulus written for the check", written)]);
}

#[test]
fn a_stimulus_body_admits_blocks_only() {
    let stimulus = r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="s" title="t"><qti-stimulus-body><span>a</span></qti-stimulus-body></qti-assessment-stimulus>"#;
    assert_eq!(
        support::diagnostics(AssessmentStimulus::read(stimulus)),
        ["1:122: span is not allowed here in qti-stimulus-body"]
    );
    let without_body = r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="s" title="t"/>"#;
    assert_eq!(
        support::diagnostics(AssessmentStimulus::read(without_body)),
        ["1:1: qti-assessment-stimulus lacks the required element qti-stimulus-body"]
    );
}

#[test]
fn a_stimulus_body_holds_at_least_one_block() {
    let stimulus = r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="s" title="t"><qti-stimulus-body> </qti-stimulus-body></qti-assessment-stimulus>"#;
    assert_eq!(
        AssessmentStimulus::read(stimulus)
            .expect_err("the body is empty")
            .to_string(),
        "1:103: qti-stimulus-body needs at least one block of content"
    );
}
