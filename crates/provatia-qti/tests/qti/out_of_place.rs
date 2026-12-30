//! An element out of place is told once, at its place, and what cannot be
//! read brings no report of what the document holds.

use provatia_qti::{AssessmentItem, AssessmentStimulus, AssessmentTest};

use crate::support;

const ITEM: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Moons" time-dependent="false">"#;

const RESPONSE: &str =
    r#"<qti-response-declaration identifier="R" cardinality="multiple" base-type="directedPair"/>"#;

/// Asserts that an item of `content` is rejected with one diagnostic, that
/// the element which begins with `start` is not allowed in `parent`.
fn assert_one_out_of_place(content: &str, start: &str, parent: &str) {
    let item = format!("{ITEM}{content}</qti-assessment-item>");
    let name = start
        .trim_start_matches('<')
        .split([' ', '>', '/'])
        .next()
        .expect("the element has a name");
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        [format!(
            "1:{}: {name} is not allowed here in {parent}",
            support::column(&item, start)
        )],
        "{content}"
    );
}

/// The item body that holds `content`.
fn body(content: &str) -> String {
    format!("<qti-item-body>{content}</qti-item-body>")
}

/// qti/content-model#Element too many
#[test]
fn an_element_too_many_hides_none_of_those_after_it() {
    assert_one_out_of_place(
        &body(
            "<table><caption>a</caption><caption>b</caption><tr><td>c</td></tr><tr><td>d</td></tr></table>",
        ),
        "<caption>b",
        "table",
    );
    assert_one_out_of_place(
        &format!(
            "{RESPONSE}{}",
            body(
                r#"<qti-graphic-gap-match-interaction response-identifier="R"><img src="a.png" alt="a"/><img src="b.png" alt="b"/><qti-gap-text identifier="T" match-max="1">c</qti-gap-text><qti-associable-hotspot identifier="H" match-max="1" shape="circle" coords="1,1,1"/></qti-graphic-gap-match-interaction>"#
            )
        ),
        r#"<img src="b.png""#,
        "qti-graphic-gap-match-interaction",
    );
}

/// qti/content-model#Elements in another order
#[test]
fn the_fewest_elements_are_out_of_order_and_what_they_hold_is_read() {
    let declared = |name| {
        format!(
            r#"<qti-response-declaration identifier="{name}" cardinality="single" base-type="string"/>"#
        )
    };
    let entry = |name| format!(r#"<qti-text-entry-interaction response-identifier="{name}"/>"#);
    assert_one_out_of_place(
        &format!(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>{}{}{}<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value></qti-response-processing>"#,
            declared("A"),
            declared("B"),
            body(&format!("<p>{}{}</p>", entry("A"), entry("B")))
        ),
        "<qti-outcome-declaration",
        "qti-assessment-item",
    );
    assert_one_out_of_place(
        &format!(
            "{RESPONSE}{}",
            body(
                r#"<qti-graphic-gap-match-interaction response-identifier="R"><qti-associable-hotspot identifier="H" match-max="1" shape="circle" coords="1,1,1"/><img src="a.png" alt="a"/><qti-gap-text identifier="T" match-max="1">c</qti-gap-text><qti-associable-hotspot identifier="I" match-max="1" shape="circle" coords="1,1,1"/></qti-graphic-gap-match-interaction>"#
            )
        ),
        r#"<qti-associable-hotspot identifier="H""#,
        "qti-graphic-gap-match-interaction",
    );
    assert_one_out_of_place(
        &body("<div><details><p>a</p><summary>b</summary></details></div>"),
        "<summary",
        "details",
    );
    assert_one_out_of_place(
        &body(r#"<video><track src="a.vtt"/><source src="a.mp4"/><source src="a.webm"/></video>"#),
        "<track",
        "video",
    );
}

/// qti/content-model#Catalog where none may stand
#[test]
fn a_reference_to_what_an_element_out_of_place_holds_is_not_reported() {
    assert_one_out_of_place(
        &body(
            r#"<p data-catalog-idref="red">Mars</p><qti-catalog-info><qti-catalog id="red"><qti-card support="braille"/></qti-catalog></qti-catalog-info>"#,
        ),
        "<qti-catalog-info",
        "qti-item-body",
    );
    let declaration =
        r#"<qti-response-declaration identifier="R" cardinality="single" base-type="string"/>"#;
    assert_one_out_of_place(
        &body(&format!(
            r#"<p><qti-text-entry-interaction response-identifier="R"/></p>{declaration}"#
        )),
        "<qti-response-declaration",
        "qti-item-body",
    );
}

#[test]
fn a_reference_to_an_id_that_is_not_read_is_not_reported() {
    let item = format!(
        r#"{ITEM}<qti-item-body><p data-catalog-idref="red">Mars</p></qti-item-body><qti-catalog-info><qti-catalog id="red planet"><qti-card support="braille"/></qti-catalog></qti-catalog-info></qti-assessment-item>"#
    );
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        [format!(
            r#"1:{}: attribute id of qti-catalog is "red planet"; expected an identifier, an XML NCName such as RESPONSE"#,
            support::column(&item, r#"id="red planet""#)
        )]
    );
}

#[test]
fn a_response_variable_is_told_once_where_it_is_not_declared_or_declared_twice() {
    let text = |variable: &str| {
        body(&format!(
            r#"<p><qti-text-entry-interaction response-identifier="{variable}"/></p>"#
        ))
    };
    let undeclared = format!("{ITEM}{}</qti-assessment-item>", text("R"));
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&undeclared)),
        [format!(
            "1:{}: qti-text-entry-interaction is bound to R, which no qti-response-declaration declares",
            support::column(&undeclared, "<qti-text-entry-interaction")
        )]
    );
    let twice = format!("{ITEM}{RESPONSE}\n{RESPONSE}</qti-assessment-item>");
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&twice)),
        [format!(
            "2:1: qti-response-declaration has the identifier R, which the qti-response-declaration at 1:{} already has; it must be unique among the item's variables",
            support::column(&twice, "<qti-response-declaration")
        )]
    );
}

#[test]
fn an_operand_is_read_beside_what_is_none() {
    let rule = |operands: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="E" cardinality="single" base-type="boolean"/><qti-response-processing><qti-set-outcome-value identifier="E">{operands}</qti-set-outcome-value></qti-response-processing>"#
        )
    };
    assert_one_out_of_place(
        &rule("<qti-is-null><qti-exit-response/><qti-null/></qti-is-null>"),
        "<qti-exit-response",
        "qti-is-null",
    );
    assert_one_out_of_place(
        &rule("<p>a</p><qti-is-null><qti-null/></qti-is-null>"),
        "<p",
        "qti-set-outcome-value",
    );
    assert_one_out_of_place(
        &rule("<qti-gt><qti-integer/><qti-null/></qti-gt>"),
        "<qti-integer",
        "qti-gt",
    );
}

#[test]
fn an_element_of_no_field_is_told_once_before_the_others() {
    let processing = |rules: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="E" cardinality="single" base-type="boolean"/><qti-response-processing>{rules}</qti-response-processing>"#
        )
    };
    assert_one_out_of_place(
        &processing(
            "<qti-response-condition><qti-response-if><qti-prompt/><qti-is-null><qti-null/></qti-is-null><qti-exit-response/></qti-response-if></qti-response-condition>",
        ),
        "<qti-prompt",
        "qti-response-if",
    );
    assert_one_out_of_place(
        &format!(
            "{RESPONSE}{}",
            body(
                r#"<qti-gap-match-interaction response-identifier="R"><qti-prompt>a</qti-prompt><qti-prompt>b</qti-prompt><qti-gap-text identifier="T" match-max="1">c</qti-gap-text><p><qti-gap identifier="G"/></p></qti-gap-match-interaction>"#
            )
        ),
        "<qti-prompt>b",
        "qti-gap-match-interaction",
    );
}

#[test]
fn what_follows_a_misspelt_element_of_mathml_is_not_out_of_place() {
    assert_one_out_of_place(
        &body(
            r#"<p><math xmlns="http://www.w3.org/1998/Math/MathML"><semantics><mrowx/><annotation>x</annotation></semantics></math></p>"#,
        ),
        "<mrowx",
        "semantics",
    );
}

#[test]
fn of_two_contents_that_exclude_each_other_the_first_is_the_one_meant() {
    assert_one_out_of_place(
        &body(
            "<table><tr><td>a</td></tr><tr><td>b</td></tr><tbody><tr><td>c</td></tr></tbody><tfoot><tr><td>d</td></tr></tfoot></table>",
        ),
        "<tbody",
        "table",
    );
    let test = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true"><qti-adaptive-selection><qti-adaptive-engine-ref identifier="E" href="e.json"/></qti-adaptive-selection><qti-ordering shuffle="true"/><qti-assessment-item-ref identifier="I" href="i.xml"/></qti-assessment-section></qti-test-part></qti-assessment-test>"#;
    assert_eq!(
        support::diagnostics(AssessmentTest::read(test)),
        [format!(
            "1:{}: qti-ordering is not allowed here in qti-assessment-section",
            support::column(test, "<qti-ordering")
        )]
    );
}

/// An inclusion of a file by XInclude, on a line of its own.
const INCLUDE: &str = r#"
<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="moons.xml"><xi:fallback><p>No moons</p></xi:fallback></xi:include>
"#;

/// The one diagnostic of [`INCLUDE`], at the start of the line `line`.
fn included(line: usize) -> [String; 1] {
    [format!(
        "{line}:1: xi:include includes a file, and a document holds all of its content itself: \
         write what the file holds in the place of xi:include"
    )]
}

/// qti/content-model#File included into an item
/// qti/content-model#File included into what the library keeps as written
#[test]
fn a_file_that_an_item_includes_is_named_wherever_it_stands() {
    const DECLARED: &str =
        r#"<qti-response-declaration identifier="R" cardinality="single" base-type="string"/>"#;
    for content in [
        body(INCLUDE),
        body(&format!("<p>Mars has {INCLUDE} moons.</p>")),
        body(&format!(
            "<math xmlns=\"http://www.w3.org/1998/Math/MathML\">{INCLUDE}</math>"
        )),
        format!(
            "{DECLARED}{}",
            body(&format!(
                r#"<qti-extended-text-interaction response-identifier="R"><qti-prompt>{INCLUDE}</qti-prompt></qti-extended-text-interaction>"#
            ))
        ),
        format!(
            "{DECLARED}{}",
            body(&format!(
                r#"<qti-custom-interaction response-identifier="R"><v:moon xmlns:v="urn:example:vendor">{INCLUDE}</v:moon></qti-custom-interaction>"#
            ))
        ),
        format!("<qti-response-processing>{INCLUDE}</qti-response-processing>"),
    ] {
        let item = format!("{ITEM}{content}</qti-assessment-item>");
        assert_eq!(
            support::diagnostics(AssessmentItem::read(&item)),
            included(2),
            "{content}"
        );
    }
}

#[test]
fn a_file_that_a_test_or_a_stimulus_includes_is_named() {
    const NAMESPACE: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#;
    let test = |members: &str, rules: &str| {
        format!(
            r#"<qti-assessment-test {NAMESPACE} identifier="planets" title="Planets"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="Planets" visible="true">{members}</qti-assessment-section></qti-test-part><qti-outcome-processing>{rules}</qti-outcome-processing></qti-assessment-test>"#
        )
    };
    let rule = "<qti-exit-test/>";
    for test in [test(INCLUDE, rule), test("", INCLUDE)] {
        assert_eq!(
            support::diagnostics(AssessmentTest::read(&test)),
            included(2),
            "{test}"
        );
    }
    let stimulus = format!(
        r#"<qti-assessment-stimulus {NAMESPACE} identifier="s" title="Moons"><qti-stimulus-body>{INCLUDE}</qti-stimulus-body></qti-assessment-stimulus>"#
    );
    assert_eq!(
        support::diagnostics(AssessmentStimulus::read(&stimulus)),
        included(2)
    );
}
