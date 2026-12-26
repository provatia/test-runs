//! Content: documents written for one check pass the round-trip check, and
//! content the XSD does not admit where it stands is rejected.

use std::collections::BTreeSet;

use provatia_qti::content::{Block, BlockStatic, HtmlBlock, Inline};
use provatia_qti::{AssessmentItem, ExtensionNode};

use crate::support::{self, BEFORE_BODY, corpus};

/// An item whose body holds every element of the HTML subset with each of
/// its own attributes, each element where the XSD admits it.
pub(crate) const HTML_SUBSET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="html-subset" title="The HTML subset" time-dependent="false">
  <qti-item-body>
    <header><h1>Planets <small>of the solar system</small></h1></header>
    <article dir="ltr">
      <h2>Inner</h2><h3>Rocky</h3><h4>Mars</h4><h5>Moons</h5><h6>Phobos</h6>
      <section lang="en">
        <p>Read <a href="https://example.org/mars" type="text/html">more</a> on <abbr>NASA</abbr> and <acronym>ESA</acronym> missions: <b>bold</b> <bdi>isolated</bdi> <bdo dir="rtl" title="reversed">reversed</bdo> <big>big</big><br/><cite>The Martian</cite> <code>mars()</code> <dfn>regolith</dfn> <em>dust</em> <i>Ares</i> <img src="mars.png" alt="Mars" longdesc="mars.html" height="40" width="50%"/> <kbd>M</kbd> <label>a label</label> <q cite="https://example.org/quote">red</q> <samp>4</samp> <span>span</span> <strong>cold</strong> CO<sub>2</sub> km<sup>2</sup> <tt>tt</tt> <var>r</var>.</p>
        <p><ruby>火<rb>星</rb><rp>(</rp><rt>ka</rt><rtc><rt>sei</rt></rtc><rp>)</rp></ruby></p>
        <p><picture><source srcset="mars-large.png" media="(min-width: 800px)" sizes="100vw" type="image/png"/><img src="mars-small.png" alt="Mars"/></picture></p>
        <p><object data="globe.svg" type="image/svg+xml" width="200" height="100"><param name="scale" value="2" valuetype="DATA" type="text/plain"/>A globe of Mars</object></p>
      </section>
    </article>
    <aside><address>Jet Propulsion Laboratory</address></aside>
    <nav><ul><li>Mercury</li><li><p>Venus</p></li></ul><ol><li>Earth</li></ol></nav>
    <blockquote cite="https://example.org/sagan"><p>The surface of the Earth is the shore of the cosmic ocean.</p></blockquote>
    <dl><dt>Perihelion</dt><dd>Closest to the Sun</dd><dd><p>206.6 million km</p></dd></dl>
    <figure><img src="olympus.png" alt="Olympus Mons"/><figcaption>Olympus Mons</figcaption></figure>
    <div xml:base="planets/"><details open="true"><summary>Listen <audio src="wind.mp3"/></summary><p>The wind on Mars</p></details></div>
    <hr/>
    <pre>  Mars   1.52 AU  </pre>
    <table summary="Planets and their moons">
      <caption>Moons</caption>
      <colgroup span="2"><col span="1"/></colgroup>
      <thead><tr><th id="planet" scope="col" abbr="Name">Planet</th><th>Moons</th></tr></thead>
      <tbody><tr><td headers="planet" axis="inner" rowspan="1" colspan="1" align="left" valign="top">Mars</td><td>2</td></tr></tbody>
      <tfoot><tr><td>Total</td><td>2</td></tr></tfoot>
    </table>
    <table><col span="1"/><tr><td>Rows directly in the table</td></tr></table>
    <audio src="storm.mp3" crossorigin="anonymous" preload="none" autoplay="false" mediagroup="sounds" loop="loop" muted="muted" controls="controls"><source src="storm.ogg" type="audio/ogg"/>
      A dust storm<track src="storm.vtt" kind="captions" srclang="en" default="default"/></audio>
    <video poster="crater.png" width="320" height="240" controls="true"><source src="crater.mp4" type="video/mp4"/><track src="crater.vtt"/></video>
    <footer><p>Images courtesy of NASA</p></footer>
  </qti-item-body>
</qti-assessment-item>
"#;

/// An item whose body holds MathML as a block and in inline content, in a
/// prompt, and in a choice, and SSML in a paragraph, with values of the
/// types and patterns their schemas declare, and an element of QTI that a
/// wildcard of SSML admits.
const MATH_AND_SPEECH: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" xmlns:ssml="http://www.w3.org/2001/10/synthesis" identifier="math-and-speech" title="Escape velocity" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <m:math display="block"><m:mi mathcolor="#c00" mathsize="1.2em">v</m:mi><m:mo stretchy="false">=</m:mo><m:msqrt><m:mfrac><m:mrow><m:mn>2</m:mn><m:mi>G</m:mi><m:mi>M</m:mi></m:mrow><m:mi>r</m:mi></m:mfrac></m:msqrt></m:math>
    <p>The escape velocity <m:math><m:mi>v</m:mi></m:math> of <ssml:sub alias="Mars">the red planet</ssml:sub> is <ssml:say-as interpret-as="cardinal">5</ssml:say-as> km/s, <ssml:prosody rate="90%" pitch="+2st" volume="+6dB">or about eleven<ssml:break time="250ms"/></ssml:prosody> times Earth's.</p>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-prompt>Which grows with <m:math><m:mi>M</m:mi></m:math>?</qti-prompt>
      <qti-simple-choice identifier="A"><m:math><m:mi>v</m:mi></m:math></qti-simple-choice>
      <qti-simple-choice identifier="B"><ssml:emphasis level="strong">Neither <b>planet</b></ssml:emphasis></qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>
"##;

/// An item whose body holds content MathML, whose numbers, identifiers, and
/// symbols are text.
const CONTENT_MATHML: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sum" title="Sum" time-dependent="false"><qti-item-body><math xmlns="http://www.w3.org/1998/Math/MathML"><apply><csymbol cd="arith1">plus</csymbol><cn>2</cn><ci>x</ci></apply></math></qti-item-body></qti-assessment-item>"#;

/// An item whose body holds each WAI-ARIA attribute, and the other common
/// attributes of speech.
pub(crate) const ARIA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="aria" title="Moons" time-dependent="false">
  <qti-item-body>
    <div id="moons" role="region" aria-controls="phobos" aria-describedby="phobos" aria-flowto="phobos" aria-label="Moons" aria-labelledby="phobos" aria-level="2" aria-live="polite" aria-orientation="vertical" aria-owns="phobos" aria-hidden="false" aria-activedescendant="phobos" aria-atomic="true" aria-autocomplete="list" aria-busy="false" aria-checked="mixed" aria-disabled="false" aria-expanded="true" aria-haspopup="false" aria-invalid="spelling" aria-multiline="false" aria-multiselectable="true" aria-posinset="1" aria-pressed="undefined" aria-readonly="true" aria-relevant="additions removals text" aria-required="false" aria-selected="false" aria-setsize="-1" aria-sort="ascending" aria-valuemax="100" aria-valuemin="-0.5" aria-valuenow="42.0" aria-valuetext="forty-two" aria-modal="false" aria-current="step" aria-placeholder="Phobos" aria-colcount="3" aria-rowcount="2" aria-colindex="1" aria-rowindex="1" aria-colspan="1" aria-rowspan="1" aria-keyshortcuts="Alt+M" aria-roledescription="list of moons" aria-errormessage="phobos" aria-details="phobos">
      <p id="phobos" data-qti-suppress-tts="screen-reader" data-ssml="&lt;sub alias=&quot;FOE-bos&quot;&gt;Phobos&lt;/sub&gt;">Phobos <img src="phobos.png" alt="Phobos" aria-keyshorts="P"/></p>
    </div>
  </qti-item-body>
</qti-assessment-item>
"#;

/// An item that holds each kind of feedback, rubric block, and template
/// content, and printed variables, with each of their own attributes.
pub(crate) const FEEDBACK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="feedback" title="Orbital periods" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="YEARS" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="DAYS" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="BASE" cardinality="single" base-type="integer"/>
  <qti-template-declaration identifier="POSITION" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-rubric-block use="instructions" view="candidate tutor">
      <qti-stylesheet href="rubric.css" type="text/css"/>
      <qti-content-body><p>Mars takes <qti-template-inline template-identifier="DAYS" identifier="long" show-hide="show"><qti-printed-variable identifier="DAYS"/> days</qti-template-inline> to orbit.</p><qti-template-block template-identifier="DAYS" identifier="long"><qti-content-body><p>That is <qti-printed-variable identifier="YEARS" format="%.2f"/> years.</p></qti-content-body></qti-template-block></qti-content-body>
    </qti-rubric-block>
    <p>One year is <qti-printed-variable id="year" class="value" xml:lang="en" label="year" xml:base="values/" identifier="YEARS" format="%.1f" base="10" index="1" power-form="false" field="earth" delimiter=", " mapping-indicator=": "/> years, in base <qti-printed-variable identifier="DAYS" base="BASE" index="POSITION"/>.</p>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-simple-choice identifier="A">687 days <qti-feedback-inline outcome-identifier="FEEDBACK" identifier="A" show-hide="show">Right: <qti-template-inline template-identifier="DAYS" identifier="long">the <qti-printed-variable identifier="DAYS"/> days of Mars</qti-template-inline></qti-feedback-inline></qti-simple-choice>
      <qti-simple-choice identifier="B">365 days<qti-feedback-block outcome-identifier="FEEDBACK" identifier="B"><qti-content-body>That is the year of Earth.</qti-content-body></qti-feedback-block></qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="B" show-hide="hide">
      <qti-stylesheet href="feedback.css" type="text/css" media="screen" title="Feedback"/>
      <qti-content-body><div><qti-template-block template-identifier="DAYS" identifier="short" show-hide="hide"><qti-content-body>A <em>shorter</em> year</qti-content-body></qti-template-block></div><img src="orbit.png" alt="The orbit of Mars"/></qti-content-body>
    </qti-feedback-block>
    <qti-template-block template-identifier="DAYS" identifier="long">
      <qti-stylesheet href="template.css" type="text/css"/>
    </qti-template-block>
  </qti-item-body>
  <qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="A" title="Well done">
    <qti-stylesheet href="modal.css" type="text/css"/>
    <qti-content-body><p>Mars takes <qti-printed-variable identifier="DAYS"/> days.</p><img src="mars.png" alt="Mars"/></qti-content-body>
  </qti-modal-feedback>
</qti-assessment-item>
"#;

/// A test whose test, test part, and section each hold a rubric block.
const RUBRIC_TEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="rubrics" title="Planets">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-rubric-block view="candidate" use="instructions">
    <qti-content-body><p>Answer every question.</p></qti-content-body>
  </qti-rubric-block>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-rubric-block view="proctor scorer">
      <qti-stylesheet href="rubric.css" type="text/css"/>
      <qti-content-body>Allow <em>45</em> minutes.</qti-content-body>
      <qti-printed-variable identifier="SCORE"/>
    </qti-rubric-block>
    <qti-assessment-section identifier="S" title="Mars" visible="true">
      <qti-rubric-block view="candidate" use="navigation">
        <qti-content-body><p>Questions on Mars.</p></qti-content-body>
      </qti-rubric-block>
      <qti-assessment-item-ref identifier="I" href="item.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Asserts that an item whose body is each case's body is rejected with
/// the case's message, located at the first occurrence of its needle.
fn assert_each_rejected(cases: &[(&str, &str, &str)]) {
    for (body, needle, rejection) in cases {
        assert_eq!(
            support::body_diagnostics(BEFORE_BODY, body),
            [(support::column(body, needle), (*rejection).to_owned())],
            "{body}"
        );
    }
}

/// The test of interpretation INT-011 of the conformance suite.
/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn every_construct_of_content_round_trips() {
    corpus::round_trip(&[
        ("the item of the HTML subset", HTML_SUBSET),
        ("the item of MathML and SSML", MATH_AND_SPEECH),
        ("the item of content MathML", CONTENT_MATHML),
        ("the item of WAI-ARIA attributes", ARIA),
        ("the item of feedback", FEEDBACK),
        ("the test of rubric blocks", RUBRIC_TEST),
    ]);
}

#[test]
fn mathml_its_schema_rejects_is_rejected_where_it_breaks_the_schema() {
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="fraction" title="Half" time-dependent="false">
  <qti-item-body>
    <p>Half is <math xmlns="http://www.w3.org/1998/Math/MathML">
      <mfrac><mn colour="red">1</mn></mfrac>
      <mi mathvariant="curly">x</mi><mtr/>
      <semantics><mi>y</mi><annotation-xml/></semantics>
      <mtable><mlabeledtr/></mtable>
    </math></p>
  </qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(document)),
        [
            "5:7: mfrac ends before the content its schema requires; expected one of 168 elements",
            "5:18: mn does not allow the attribute colour",
            r#"6:11: attribute mathvariant of mi is "curly"; expected one of normal, bold, italic, bold-italic, double-struck, bold-fraktur, script, bold-script, fraktur, sans-serif, bold-sans-serif, sans-serif-italic, sans-serif-bold-italic, monospace, initial, tailed, looped, or stretched"#,
            "6:37: mtr is not allowed here in math",
            "7:28: annotation-xml ends before the content its schema requires; expected any element",
            "8:15: mlabeledtr ends before the content its schema requires; expected mtd",
        ]
    );
}

#[test]
fn a_document_with_invalid_mathml_comes_back_with_its_other_violations_too() {
    let body = r#"<p><math xmlns="http://www.w3.org/1998/Math/MathML"><mi dir="up">x</mi></math><qti-printed-variable identifier="MOONS"/></p>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                support::column(body, "dir="),
                r#"attribute dir of mi is "up"; expected one of ltr or rtl"#.to_owned()
            ),
            (
                support::column(body, "<qti-printed-variable"),
                "qti-printed-variable names MOONS, which the item does not declare".to_owned(),
            ),
        ]
    );
}

#[test]
fn ssml_its_schema_rejects_is_rejected_where_it_breaks_the_schema() {
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:ssml="http://www.w3.org/2001/10/synthesis"
    identifier="moon" title="Phobos" time-dependent="false">
  <qti-item-body>
    <p>The moon <ssml:sub>Phobos</ssml:sub> circles Mars
      <ssml:prosody rate="briskly">three times<ssml:break time="8 hours"/></ssml:prosody>
      a day, <ssml:emphasis strength="strong">fast</ssml:emphasis>.</p>
  </qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(document)),
        [
            "5:17: ssml:sub lacks the required attribute alias",
            r#"6:21: attribute rate of ssml:prosody is "briskly"; expected a number that is not negative, a percentage such as 80%, or one of x-fast, fast, medium, slow, x-slow, or default"#,
            r#"6:59: attribute time of ssml:break is "8 hours"; expected a time such as 250ms or 3s"#,
            "7:29: ssml:emphasis does not allow the attribute strength",
        ]
    );
}

/// The test of interpretation INT-079 of the conformance suite.
///
/// qti/content-model#QTI content inside SSML or MathML
#[test]
fn qti_content_in_ssml_or_mathml_is_only_inline_html_that_names_no_file() {
    let inline_html = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:ssml="http://www.w3.org/2001/10/synthesis"
    identifier="moon" title="Phobos" time-dependent="false">
  <qti-item-body>
    <p><ssml:emphasis>The moon <b>Phobos</b></ssml:emphasis></p>
  </qti-item-body>
</qti-assessment-item>"#;
    let item = AssessmentItem::read(inline_html).expect("the item reads");
    let body = item.item_body.expect("the item has a body");
    let Block::Static(BlockStatic::Html(HtmlBlock::P(p))) = &body.content[0] else {
        panic!("the body is a paragraph")
    };
    let [Inline::Ssml(emphasis)] = p.content.as_slice() else {
        panic!(
            "the paragraph holds the emphasis alone, not {:?}",
            p.content
        )
    };
    assert_eq!(emphasis.name, "emphasis");
    let [ExtensionNode::Text(before), ExtensionNode::Element(b)] = emphasis.content.as_slice()
    else {
        panic!(
            "the emphasis holds text and an element, not {:?}",
            emphasis.content
        )
    };
    assert_eq!(before, "The moon ");
    assert_eq!(
        (b.namespace.as_deref(), b.name.as_str()),
        (Some("http://www.imsglobal.org/xsd/imsqtiasi_v3p0"), "b")
    );
    assert!(
        matches!(b.content.as_slice(), [ExtensionNode::Text(text)] if text == "Phobos"),
        "{:?}",
        b.content
    );
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:m="http://www.w3.org/1998/Math/MathML" xmlns:ssml="http://www.w3.org/2001/10/synthesis"
    identifier="moon" title="Phobos" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <p><ssml:emphasis>The moon <b>Phobos</b></ssml:emphasis>
      <ssml:sub alias="Phobos"><img src="https://tracker.example/p.png" alt="Phobos"/></ssml:sub>
      <ssml:sub alias="Phobos"><span><qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction></span></ssml:sub>
      <ssml:sub alias="Phobos"><span dir="sideways">Phobos</span></ssml:sub>
      <m:math><m:semantics><m:mi>x</m:mi><m:annotation-xml><div>x</div></m:annotation-xml></m:semantics></m:math></p>
  </qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(document)),
        [
            "7:32: img is not allowed here in ssml:sub: MathML and SSML hold of QTI content only inline HTML that names no file",
            "8:32: span is not allowed here in ssml:sub: MathML and SSML hold of QTI content only inline HTML that names no file",
            r#"9:38: attribute dir of span is "sideways"; expected one of ltr, rtl, or auto"#,
            "10:60: div is not allowed here in m:annotation-xml: MathML and SSML hold of QTI content only inline HTML that names no file",
        ]
    );
}

/// qti/content-model#Abstract element of MathML
#[test]
fn an_abstract_element_of_mathml_is_located() {
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:m="http://www.w3.org/1998/Math/MathML"
    identifier="moon" title="Phobos" time-dependent="false">
  <qti-item-body>
    <p><m:math><m:semantics><m:mi>x</m:mi><m:annotation-xml><m:PresentationExpression/></m:annotation-xml></m:semantics></m:math></p>
  </qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(document)),
        [
            "5:61: m:PresentationExpression is not allowed here in m:annotation-xml: its schema declares it abstract, for other elements to stand in its place"
        ]
    );
}

/// The test of interpretation INT-079 of the conformance suite.
#[test]
fn qti_content_in_ssml_is_checked_once_against_its_declaration_and_for_data_urls() {
    let document = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:ssml="http://www.w3.org/2001/10/synthesis"
    identifier="moon" title="Phobos" time-dependent="false">
  <qti-item-body>
    <p><ssml:emphasis><span onclick="x">a</span></ssml:emphasis>
      <ssml:emphasis><a href="javascript:x">b</a></ssml:emphasis>
      <ssml:emphasis><a href="data:text/html,c">c</a></ssml:emphasis></p>
  </qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(document)),
        [
            "5:29: span does not allow the event-handler attribute onclick",
            "5:29: span does not allow the attribute onclick, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (span): Assertion 1)",
            r#"6:25: attribute href of a is "javascript:x"; expected a URL whose scheme is not javascript or vbscript"#,
            r#"7:25: attribute href of a is "data:text/html,c"; expected a URL whose scheme is not data"#,
        ]
    );
}

/// The elements whose type the XSD leaves empty.
const EMPTY: &str = "\
    br col hr img param source track qti-adaptive-engine-ref \
    qti-adaptive-settings-ref qti-area-map-entry qti-assessment-section-ref \
    qti-assessment-stimulus-ref qti-associable-hotspot qti-context-variable \
    qti-correct qti-default qti-end-attempt-interaction qti-exit-response \
    qti-exit-template qti-exit-test qti-gap qti-hotspot-choice \
    qti-interaction-module qti-interpolation-table-entry \
    qti-item-session-control qti-map-entry qti-map-response \
    qti-map-response-point qti-match-table-entry qti-math-constant \
    qti-metadata-ref qti-null qti-number-correct qti-number-incorrect \
    qti-number-presented qti-number-responded qti-number-selected \
    qti-outcome-maximum qti-outcome-minimum qti-printed-variable \
    qti-random-float qti-random-integer qti-stylesheet qti-template-variable \
    qti-test-variables qti-text-entry-interaction qti-time-limits \
    qti-usagedata-ref qti-variable qti-variable-mapping qti-weight";

#[test]
fn an_element_whose_type_is_empty_holds_no_white_space() {
    let documents = corpus::qti_documents("conformance/fixtures");
    for name in EMPTY.split(' ') {
        let (kind, spaced) = documents
            .iter()
            .find_map(|(_, text, kind)| {
                let start = text
                    .find(&format!("<{name} "))
                    .or(text.find(&format!("<{name}/>")))?;
                let end = start + text[start..].find('>')?;
                let tag = text[..end].strip_suffix('/')?;
                kind.read(text).ok()?;
                Some((kind, format!("{tag}> </{name}{}", &text[end..])))
            })
            .unwrap_or_else(|| panic!("no fixture holds {name}"));
        let found = support::diagnostics(kind.read(&spaced));
        let expected = format!(": {name} allows no content");
        assert!(
            matches!(found.as_slice(), [only] if only.ends_with(&expected)),
            "{name}: {found:?}"
        );
    }
}

// Which element stands in which is the test of `tools/provatia-conformance`,
// which asks each pair of them against the XSD.
#[test]
fn a_child_out_of_order_a_text_and_an_undeclared_element_are_rejected() {
    assert_each_rejected(&[
        (
            r#"<video><track src="a.vtt"/><source src="a.mp4"/></video>"#,
            "<source",
            "source is not allowed here in video",
        ),
        (
            "<table><tbody><tr><td>a</td></tr></tbody><tr><td>b</td></tr></table>",
            "<tr><td>b",
            "tr is not allowed here in table",
        ),
        (
            "<ul>a<li>b</li></ul>",
            "a<li",
            "ul does not allow text content",
        ),
        (
            r#"<p><math xmlns="http://www.w3.org/1998/Math/MathML"><mi><h:span xmlns:h="http://www.w3.org/1999/xhtml">x</h:span></mi></math></p>"#,
            "<h:span",
            "h:span is not allowed here in mi",
        ),
        (
            r#"<p><math xmlns="http://www.w3.org/1998/Math/MathML"><bind><csymbol/><bvar><v:semantics xmlns:v="urn:example:vendor"/></bvar><ci/></bind></math></p>"#,
            "<v:semantics",
            "v:semantics is not allowed here in bvar",
        ),
        (
            r#"<p><s:lexicon xmlns:s="http://www.w3.org/2001/10/synthesis" uri="a.pls"/></p>"#,
            "<s:lexicon",
            "s:lexicon is not allowed here in p",
        ),
    ]);
}

#[test]
fn a_feedback_block_in_a_template_block_holds_the_content_of_the_template_block() {
    let body = r#"<qti-template-block template-identifier="T" identifier="A"><qti-content-body><qti-feedback-block outcome-identifier="F" identifier="B"><qti-content-body><details><summary>a</summary><p>b</p></details></qti-content-body></qti-feedback-block></qti-content-body></qti-template-block>"#;
    // The item declares neither variable, which is all that is reported.
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                1,
                "qti-template-block names T, which the item does not declare".to_owned()
            ),
            (
                78,
                "qti-feedback-block names F, which the item does not declare".to_owned()
            ),
        ],
        "TemplateBlockFeedbackBlockDType admits details"
    );
}

#[test]
fn a_structure_the_xsd_requires_is_checked() {
    assert_each_rejected(&[
        (
            "<div><details><p>a</p></details></div>",
            "<details",
            "details lacks the required element summary",
        ),
        (
            r#"<p><picture><source srcset="a.png"/></picture></p>"#,
            "<picture",
            "picture lacks the required element img",
        ),
        (
            r#"<p><picture><img src="a.png" alt="a"/></picture></p>"#,
            "<picture",
            "picture needs at least one source",
        ),
        (
            "<table><thead><tr/></thead></table>",
            "<tr",
            "tr needs at least one td or th",
        ),
        (
            "<p><ruby>a<rtc><rt>b</rt><b>c</b></rtc></ruby></p>",
            "<rtc",
            "rtc holds both rt elements and phrasing elements; it holds one or the other",
        ),
    ]);
}

#[test]
fn an_attribute_outside_its_type_is_rejected() {
    assert_each_rejected(&[
        (
            r#"<table><tr><td colspan="2147483648">a</td></tr></table>"#,
            "colspan=",
            r#"attribute colspan of td is "2147483648"; expected an integer from -2147483648 to 2147483647"#,
        ),
        (
            r#"<div aria-level="0"/>"#,
            "aria-level=",
            r#"attribute aria-level of div is "0"; expected a positive integer"#,
        ),
        (
            r#"<div aria-controls=""/>"#,
            "aria-controls=",
            r#"attribute aria-controls of div is ""; expected a space-separated list of one or more identifiers"#,
        ),
        (
            r#"<div aria-valuenow="1e3"/>"#,
            "aria-valuenow=",
            r#"attribute aria-valuenow of div is "1e3"; expected a decimal number such as -1.5, without an exponent"#,
        ),
        (
            r#"<div aria-relevant="additions sometimes"/>"#,
            "aria-relevant=",
            r#"attribute aria-relevant of div is "additions sometimes"; expected a space-separated list of additions, removals, text, and all"#,
        ),
    ]);
}

/// The values that the XSD lists for the attribute `name`.
fn listed<'x>(xsd: &'x str, name: &str) -> BTreeSet<&'x str> {
    xsd.split(&format!(r#"<xs:attribute name="{name}""#))
        .skip(1)
        .map(|after| {
            let declaration = after.split("xs:attribute").next().unwrap_or_default();
            declaration
                .split(r#"<xs:enumeration value=""#)
                .skip(1)
                .filter_map(|value| value.split('"').next())
                .collect::<BTreeSet<_>>()
        })
        .find(|values| !values.is_empty())
        .unwrap_or_else(|| panic!("the XSD lists no value of {name}"))
}

#[test]
fn an_attribute_takes_the_values_that_the_xsd_lists() {
    let body = r#"<div role="?" aria-live="?" aria-autocomplete="?" aria-checked="?" aria-pressed="?" aria-expanded="?" aria-selected="?" aria-invalid="?" aria-sort="?" aria-current="?" aria-orientation="?" data-qti-suppress-tts="?" dir="?"/><table><tr><th scope="?" align="?" valign="?"/></tr></table><video crossorigin="?" preload="?" autoplay="?" loop="?" muted="?" controls="?"><track src="a.vtt" kind="?" default="?"/></video><p><object data="a.svg" type="image/svg+xml"><param name="a" value="b" valuetype="?"/></object></p><qti-feedback-block outcome-identifier="A" identifier="B" show-hide="?"><qti-content-body/></qti-feedback-block><qti-extended-text-interaction response-identifier="A" format="?"/><qti-slider-interaction response-identifier="B" lower-bound="0" upper-bound="1" orientation="?"/>"#;
    let xsd = support::qti_xsd();
    let mut asked = 0;
    for (_, message) in support::body_diagnostics(BEFORE_BODY, body) {
        let Some((attribute, expected)) = message.split_once(r#" is "?"; expected one of "#) else {
            continue;
        };
        let name = attribute.split(' ').nth(1).expect("the attribute is named");
        let expected = expected.replace(", or ", ", ").replace(" or ", ", ");
        let expected: BTreeSet<&str> = expected.split(", ").collect();
        assert_eq!(expected, listed(&xsd, name), "{attribute}");
        asked += 1;
    }
    assert_eq!(asked, body.matches(r#""?""#).count());
}

#[test]
fn a_rubric_block_and_modal_feedback_need_a_content_body() {
    assert_each_rejected(&[(
        r#"<qti-rubric-block use="scoring" view="scorer"/>"#,
        "<qti-rubric-block",
        "qti-rubric-block needs a qti-content-body",
    )]);
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-modal-feedback outcome-identifier="F" show-hide="show" identifier="A"/></qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(item)),
        ["1:122: qti-modal-feedback needs a qti-content-body"]
    );
}

/// qti/content-model#Subtitles without a language
#[test]
fn an_html_element_has_the_attributes_its_place_requires() {
    let body = concat!(
        r#"<audio><source type="audio/mpeg"/></audio>"#,
        r#"<div><picture><source src="a.png"/><img src="b.png" alt="b"/></picture></div>"#,
        r#"<video src="a.mp4"><track kind="subtitles" src="a.vtt"/><track kind="captions" src="b.vtt"/></video>"#,
        r#"<p><bdo>a</bdo><bdo dir="auto">b</bdo><bdo dir="ltr">c</bdo></p>"#,
    );
    let bdo = "bdo needs the attribute dir, with the value ltr or rtl";
    let expected = [
        ("<source type=", "source of audio needs the attribute src"),
        (
            "<source src=",
            "source of picture needs the attribute srcset",
        ),
        (
            "<track",
            "track of the kind subtitles needs the attribute srclang",
        ),
        ("<bdo>", bdo),
        ("<bdo dir=\"auto\"", bdo),
    ]
    .map(|(element, message)| (support::column(body, element), message.to_owned()));
    assert_eq!(support::body_diagnostics(BEFORE_BODY, body), expected);
}

/// qti/content-model#Header cell of another table
#[test]
fn a_header_that_is_no_th_of_the_same_table_and_a_col_beside_colgroup_are_rejected() {
    let body = concat!(
        r#"<table><col/><colgroup><col/></colgroup><tr><th id="planet">Planet</th><td id="mars">Mars</td></tr>"#,
        r#"<tr><td headers="planet mars moons">a</td><td headers="planet"><table><tbody>"#,
        r#"<tr><th id="moons">Moons</th><td headers=" moons  planet ">2</td></tr></tbody></table></td></tr></table>"#,
        r#"<table><col/><tr><td>3</td></tr></table>"#,
    );
    let unknown = |name: &str| {
        format!("attribute headers of td names {name}, which is the id of no th of the same table")
    };
    let expected = [
        (
            "<col/>",
            "table holds col beside colgroup; a table that holds a colgroup holds each col in one"
                .to_owned(),
        ),
        (r#"headers="planet mars"#, unknown("mars")),
        (r#"headers="planet mars"#, unknown("moons")),
        (r#"headers=" moons"#, unknown("planet")),
    ]
    .map(|(place, message)| (support::column(body, place), message));
    assert_eq!(support::body_diagnostics(BEFORE_BODY, body), expected);
}
