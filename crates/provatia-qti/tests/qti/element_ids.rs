//! IDs and references to them: the IDs of a document differ, whichever
//! schema types them, and each reference names one of them.

use provatia_qti::AssessmentItem;

use crate::support;

const BEFORE_BODY: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="MOONS" cardinality="single" base-type="integer"/><qti-item-body>"#;

fn item(body: &str) -> String {
    format!("{BEFORE_BODY}{body}</qti-item-body></qti-assessment-item>")
}

/// qti/content-model#Repeated element ID
#[test]
fn a_repeated_id_is_reported_with_the_element_that_has_it_first() {
    let body = r#"<p id="intro">Mars</p><div id="intro">Venus</div>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(
            support::column(body, r#"id="intro">Venus"#),
            format!(
                "attribute id of div repeats the ID intro of the p at 1:{}; the IDs of a document \
                 differ",
                BEFORE_BODY.len() + support::column(body, "id=")
            )
        )]
    );
}

/// qti/content-model#ID reference to no element
#[test]
fn a_reference_to_no_id_is_reported() {
    let body = r#"<p aria-describedby="planet note">Mars</p><p id="planet">Venus</p>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(
            support::column(body, "aria-describedby"),
            "attribute aria-describedby of p refers to the ID note, which no element of the \
             document has"
                .to_owned()
        )]
    );
}

/// qti/content-model#Element ID equal to a response identifier
#[test]
fn an_id_equal_to_a_response_identifier_is_reported() {
    let body = r#"<p id="MOONS">Mars</p>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(
            support::column(body, "id="),
            format!(
                "attribute id of p repeats the ID MOONS of the qti-response-declaration at 1:{}; \
                 the IDs of a document differ",
                support::column(BEFORE_BODY, r#"identifier="MOONS""#)
            )
        )]
    );
}

/// qti/content-model#Outcome reference to no element
#[test]
fn an_outcome_reference_to_no_id_is_reported() {
    let outcome = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" variable-identifier-ref="answer"/>"#;
    let document =
        item("<p>Mars</p>").replace("<qti-item-body>", &format!("{outcome}<qti-item-body>"));
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&document)),
        [format!(
            "1:{}: attribute variable-identifier-ref of qti-outcome-declaration refers to the ID \
             answer, which no element of the document has",
            support::column(&document, "variable-identifier-ref")
        )]
    );
}

#[test]
fn a_mathml_id_that_repeats_a_qti_id_is_reported() {
    let body = r#"<p id="orbit">Mars</p><p><m:math id="orbit"><m:mi>r</m:mi></m:math></p>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(
            support::column(body, r#"id="orbit"><m:mi>"#),
            format!(
                "attribute id of m:math repeats the ID orbit of the p at 1:{}; the IDs of a \
                 document differ",
                BEFORE_BODY.len() + support::column(body, "id=")
            )
        )]
    );
}

#[test]
fn a_reference_may_name_an_id_in_any_part_of_the_document() {
    let body = concat!(
        r#"<p aria-labelledby="radius">The radius <m:math id="radius"><m:mi>r</m:mi></m:math> has "#,
        r#"<qti-text-entry-interaction response-identifier="MOONS" aria-details="intro"/> moons.</p>"#,
        r#"<p id="intro" data-catalog-idref="glossary">Mars</p>"#,
    );
    let catalog = r#"<qti-catalog-info><qti-catalog id="glossary"><qti-card support="spoken"><qti-html-content>Mars</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"#;
    let document = item(body).replace(
        "</qti-assessment-item>",
        &format!("{catalog}</qti-assessment-item>"),
    );
    assert_eq!(AssessmentItem::read(&document).map(drop), Ok(()));
}

/// The references of a list take memory by the length of their attribute,
/// whatever the name of the element that holds them.
#[test]
fn each_reference_of_a_long_list_is_counted() {
    let body = format!(r#"<p aria-owns="{}">Mars</p>"#, "x ".repeat(100_000));
    let error = AssessmentItem::read(&item(&body)).expect_err("no element has the ID x");
    assert_eq!(error.omitted(), 99_900);
}
