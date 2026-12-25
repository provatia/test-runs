//! Markup that would run script in the candidate's browser, or take the
//! candidate's page elsewhere, is rejected.

use provatia_qti::AssessmentItem;

use crate::support::{self, BEFORE_BODY};

const NOT_SCRIPTING: &str = "a URL whose scheme is not javascript or vbscript";
const NOT_KEPT: &str = "a URL whose scheme is not javascript, vbscript, or data";
const BROWSING_CONTEXT: &str = "is not allowed: content kept as written holds no element that opens or navigates a \
     browsing context";

/// The start of an item that declares the response variable `R`, to which
/// the interactions of content kept as written are bound.
const BEFORE_BODY_DECLARING_R: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="R" cardinality="single" base-type="string"/><qti-item-body>"#;

/// A custom interaction whose content is `content`.
fn custom(content: &str) -> String {
    format!(
        r#"<qti-custom-interaction response-identifier="R" xmlns:v="urn:example:vendor">{content}</qti-custom-interaction>"#
    )
}

/// The diagnostic of `attribute`, the first attribute of the HTML element
/// `element`, which the XSD does not declare on it and which is not named
/// `data-*`.
fn undeclared(element: &str, attribute: &str) -> String {
    format!(
        "{element} does not allow the attribute {attribute}, which the XSD does not declare and \
         is not named data-* (RULE GLOBAL ELEMENT ({element}): Assertion 1)"
    )
}

/// qti/content-model#Script element
#[test]
fn a_script_element_is_rejected() {
    let body = "<script>alert(1)</script>";
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(1, "script is not allowed here in qti-item-body".to_owned())]
    );
}

/// The test of interpretation INT-003 of the conformance suite.
/// qti/content-model#Event-handler attribute
#[test]
fn an_event_handler_attribute_is_rejected() {
    let body = r#"<div onclick="steal()">a</div><p ONMOUSEOVER="steal()">b</p>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                support::column(body, "onclick"),
                "div does not allow the event-handler attribute onclick".to_owned()
            ),
            (
                support::column(body, "onclick"),
                undeclared("div", "onclick")
            ),
            (
                support::column(body, "ONMOUSEOVER"),
                "p does not allow the event-handler attribute ONMOUSEOVER".to_owned()
            ),
            (
                support::column(body, "ONMOUSEOVER"),
                undeclared("p", "ONMOUSEOVER")
            ),
        ]
    );
}

/// The test of interpretation INT-003 of the conformance suite.
/// qti/content-model#Scripting URL
#[test]
fn a_url_with_a_scripting_scheme_is_rejected() {
    let body = concat!(
        r#"<p><a href="javascript:steal()">a</a></p>"#,
        r#"<p><img src="javascript:alert(1)" alt="a"/>"#,
        r#"<img src="a.png" alt="a" longdesc=" JaVa&#9;Script:alert(1)"/></p>"#,
        r#"<div href="vbscript:msgbox(1)">c</div>"#,
        r#"<div xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="javascript:alert(1)">d</div>"#,
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                support::column(body, "href"),
                format!(r#"attribute href of a is "javascript:steal()"; expected {NOT_SCRIPTING}"#)
            ),
            (
                support::column(body, "src"),
                format!(
                    r#"attribute src of img is "javascript:alert(1)"; expected {NOT_SCRIPTING}"#
                )
            ),
            (
                support::column(body, "longdesc"),
                format!(
                    "attribute longdesc of img is \" JaVa\tScript:alert(1)\"; expected {NOT_SCRIPTING}"
                )
            ),
            (
                support::column(body, r#"href="vbscript"#),
                format!(
                    r#"attribute href of div is "vbscript:msgbox(1)"; expected {NOT_SCRIPTING}"#
                )
            ),
            (
                support::column(body, r#"href="vbscript"#),
                undeclared("div", "href")
            ),
            (
                support::column(body, "xlink:href"),
                format!(
                    r#"attribute xlink:href of div is "javascript:alert(1)"; expected {NOT_SCRIPTING}"#
                )
            ),
            (
                support::column(body, "xlink:href"),
                undeclared("div", "xlink:href")
            ),
        ]
    );
}

#[test]
fn a_scripting_url_in_any_image_candidate_is_rejected() {
    let srcset = "mars-640.png 640w, javascript:alert(1) 1280w";
    let body = format!(
        r#"<p><picture><source srcset="{srcset}"/><img src="mars.png" alt="Mars"/></picture></p>"#
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, &body),
        [(
            support::column(&body, "srcset"),
            format!(
                r#"attribute srcset of source is "{srcset}"; expected image candidates whose URLs' schemes are not javascript or vbscript"#
            )
        )]
    );
}

/// The test of interpretation INT-003 of the conformance suite.
#[test]
fn script_like_text_outside_urls_is_kept() {
    let body = r#"<p data-note="javascript:alert(1)"><img src="images/javascript.png" alt="javascript: a language"/></p>"#;
    let item = AssessmentItem::read(&format!(
        "{BEFORE_BODY}{body}</qti-item-body></qti-assessment-item>"
    ))
    .expect("the item reads");
    let hrefs: Vec<&str> = item
        .asset_references()
        .iter()
        .map(|reference| reference.href)
        .collect();
    assert_eq!(hrefs, ["images/javascript.png"]);
    let written = item.to_xml();
    assert!(
        written.contains(r#"data-note="javascript:alert(1)""#),
        "{written}"
    );
}

/// The test of interpretation INT-012 of the conformance suite.
#[test]
fn a_script_element_in_content_kept_as_written_is_rejected() {
    let body = custom("<v:panel><v:script>steal()</v:script></v:panel>");
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY_DECLARING_R, &body),
        [(
            support::column(&body, "<v:script"),
            "v:script is not allowed: content kept as written holds no script element".to_owned()
        )]
    );
}

/// The test of interpretation INT-012 of the conformance suite.
/// qti/content-model#Browsing context in content kept as written
#[test]
fn an_element_that_opens_a_browsing_context_is_rejected_in_content_kept_as_written() {
    let body = custom(concat!(
        r#"<v:panel><iframe xmlns="" src="https://example.org/"/></v:panel>"#,
        r#"<v:FRAME/><embed xmlns="" src="a.swf"/><object xmlns="" data="a.html"/>"#,
        r#"<form xmlns="" action="https://example.org/"/>"#,
    ));
    let column = |text: &str| support::column(&body, text);
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY_DECLARING_R, &body),
        [
            (column("<iframe"), format!("iframe {BROWSING_CONTEXT}")),
            (column("<v:FRAME"), format!("v:FRAME {BROWSING_CONTEXT}")),
            (column("<embed"), format!("embed {BROWSING_CONTEXT}")),
            (column("<object"), format!("object {BROWSING_CONTEXT}")),
            (column("<form"), format!("form {BROWSING_CONTEXT}")),
        ]
    );
}

/// The test of interpretation INT-012 of the conformance suite.
#[test]
fn an_element_that_moves_or_reloads_the_page_is_rejected_in_content_kept_as_written() {
    let body = custom(concat!(
        r#"<base xmlns="" href="https://example.org/"/>"#,
        r#"<meta xmlns="" http-equiv=" Refresh " content="0; url=https://example.org/"/>"#,
        r#"<meta xmlns="" name="viewport" content="width=device-width"/>"#,
        r#"<link xmlns="" rel="preload import" href="a.html"/>"#,
        r#"<link xmlns="" rel="stylesheet" href="a.css"/>"#,
    ));
    let column = |text: &str| support::column(&body, text);
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY_DECLARING_R, &body),
        [
            (
                column("<base"),
                "base is not allowed: content kept as written holds no base element, which \
                 changes where the URLs of the page resolve"
                    .to_owned()
            ),
            (
                column("<meta"),
                "meta is not allowed: content kept as written holds no meta element that \
                 refreshes the page"
                    .to_owned()
            ),
            (
                column("<link"),
                "link is not allowed: content kept as written holds no link element that \
                 imports a document"
                    .to_owned()
            ),
        ]
    );
}

/// The test of interpretation INT-012 of the conformance suite.
/// qti/content-model#Data URL in content kept as written
#[test]
fn a_data_url_is_rejected_in_content_kept_as_written() {
    let body = concat!(
        r#"<qti-portable-custom-interaction response-identifier="R" custom-interaction-type-identifier="urn:fdc:example.org:pci:gauge" module="gauge">"#,
        "<qti-interaction-markup><template>",
        r#"<a xmlns="" href="data:text/html,&lt;script&gt;steal()&lt;/script&gt;">open</a>"#,
        "</template></qti-interaction-markup></qti-portable-custom-interaction>",
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY_DECLARING_R, body),
        [(
            support::column(body, "href"),
            format!(
                r#"attribute href of a is "data:text/html,<script>steal()</script>"; expected {NOT_KEPT}"#
            )
        )]
    );
}

/// The test of interpretation INT-003 of the conformance suite.
/// The test of interpretation INT-012 of the conformance suite.
#[test]
fn an_animation_that_sets_a_scripting_link_is_rejected() {
    let body = custom(concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><a><set attributeName="href" to="javascript:steal()"/>"#,
        r#"<animate attributeName="href" values="a.html;data:text/html,x"/>"#,
        r#"<animate attributeName="width" to="javascript:steal()"/>"#,
        r#"<SET attributename="href" to="vbscript:steal()"/>"#,
        r#"<set xmlns:x="http://www.w3.org/1999/xlink" attributeName="x:href" to="javascript:steal()"/></a></svg>"#,
    ));
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY_DECLARING_R, &body),
        [
            (
                support::column(&body, "to="),
                format!(r#"attribute to of set is "javascript:steal()"; expected {NOT_KEPT}"#)
            ),
            (
                support::column(&body, "values="),
                format!(
                    r#"attribute values of animate is "a.html;data:text/html,x"; expected {NOT_KEPT}"#
                )
            ),
            (
                support::column(&body, r#"to="vbscript"#),
                format!(r#"attribute to of SET is "vbscript:steal()"; expected {NOT_KEPT}"#)
            ),
            (
                support::column(&body, r#"to="javascript:steal()"/></a>"#),
                format!(r#"attribute to of set is "javascript:steal()"; expected {NOT_KEPT}"#)
            ),
        ]
    );
}
