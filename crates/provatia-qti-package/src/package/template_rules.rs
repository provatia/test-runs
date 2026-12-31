//! Writing the rules of a response processing template into the item that
//! names it, so that the item is scored without the template.

use provatia_qti::xml;
use provatia_qti::{DocumentError, ResponseProcessing};

use super::text_offsets::TextOffsets;

/// `text`, that of an item whose response processing takes its rules from a
/// template, with the rules of `template` as its response processing, in the
/// place of the reference to the template. The rest of the text is unchanged,
/// as is the whole text of an item that writes rules of its own, or has no
/// response processing.
///
/// ```
/// use provatia_qti::ResponseProcessing;
/// use provatia_qti_package::write_template_rules;
///
/// let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///     identifier="mars" title="Mars" time-dependent="false">
///   <qti-response-processing template="https://example.org/half_credit.xml"/>
/// </qti-assessment-item>"#;
/// let half_credit = ResponseProcessing::read(r#"
///     <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
///       <qti-exit-response/>
///     </qti-response-processing>"#)?;
/// assert_eq!(
///     write_template_rules(item, &half_credit)?,
///     r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///     identifier="mars" title="Mars" time-dependent="false">
///   <qti-response-processing xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
///   <qti-exit-response/>
/// </qti-response-processing>
/// </qti-assessment-item>"#
/// );
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns why the text is not a document [`xml::parse`] reads.
pub fn write_template_rules(
    text: &str,
    template: &ResponseProcessing,
) -> Result<String, DocumentError> {
    let root = xml::parse(text)?;
    let reference = root.elements().find(|child| {
        child.name.local == "qti-response-processing" && child.elements().next().is_none()
    });
    let place = reference.and_then(|reference| {
        let start = TextOffsets::new(text).of(reference.position)?;
        Some(start..start + length_of(&text[start..])?)
    });
    let mut written = text.to_owned();
    if let Some(place) = place {
        written.replace_range(place, &template.to_element());
    }
    Ok(written)
}

/// The length of the element that well-formed `text` begins with, which
/// holds no element.
fn length_of(text: &str) -> Option<usize> {
    let mut quote = None;
    let start_tag = 1 + text.find(|character| match (quote, character) {
        (None, '>') => true,
        (None, '"' | '\'') => {
            quote = Some(character);
            false
        }
        (Some(open), _) if open == character => {
            quote = None;
            false
        }
        _ => false,
    })?;
    let mut length = start_tag;
    if text[..start_tag].ends_with("/>") {
        return Some(length);
    }
    loop {
        length += text[length..].find('<')?;
        let markup = &text[length..];
        let end = [("<!--", "-->"), ("<?", "?>"), ("<![CDATA[", "]]>")]
            .into_iter()
            .find(|(start, _)| markup.starts_with(start));
        let Some((start, end)) = end else {
            return Some(length + markup.find('>')? + 1);
        };
        length += start.len() + markup[start.len()..].find(end)? + end.len();
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::AssessmentItem;

    use super::*;

    const RULES: &str = r#"<r:qti-response-processing xmlns:r="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 qti.xsd">
        <r:qti-set-outcome-value identifier="SCORE"><r:qti-base-value base-type="float">0.5</r:qti-base-value></r:qti-set-outcome-value></r:qti-response-processing>"#;

    fn half_credit() -> ResponseProcessing {
        ResponseProcessing::read(RULES).expect("the template is read")
    }

    /// The text of an item, whose elements have the prefix `q`, with
    /// `processing` between comments that name its element.
    fn item(processing: &str) -> String {
        format!(
            "\u{FEFF}<?xml version=\"1.0\"?>\r\n<q:qti-assessment-item xmlns:q=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"é\" time-dependent=\"false\">\r\n\
             <q:qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>\
             <!-- é <q:qti-response-processing> -->{processing}<!-- </q:qti-response-processing> --></q:qti-assessment-item>"
        )
    }

    #[test]
    fn the_rules_of_a_template_stand_where_the_item_named_it() {
        let rules = half_credit();
        for reference in [
            r#"<q:qti-response-processing template="https://example.org/a>b.xml" template-location='a">.xml'/>"#,
            r#"<q:qti-response-processing template="half_credit.xml"></q:qti-response-processing >"#,
            "<q:qti-response-processing\n template=\"half_credit.xml\">\n<!-- </q:x> --><?planets </?><![CDATA[\n]]></q:qti-response-processing>",
        ] {
            let written = write_template_rules(&item(reference), &rules).expect("it is read");
            assert_eq!(written, item(&rules.to_element()), "{reference}");
            let read = AssessmentItem::read(&written).expect("the item reads");
            let processing = read.response_processing.expect("the item is scored");
            assert_eq!(processing.rules, rules.rules, "{reference}");
            assert_eq!(processing.template, None, "{reference}");
        }
    }

    #[test]
    fn an_item_with_rules_of_its_own_or_none_is_unchanged() {
        for processing in [
            "",
            "<q:qti-response-processing template=\"half_credit.xml\"><q:qti-exit-response/></q:qti-response-processing>",
        ] {
            let text = item(processing);
            assert_eq!(
                write_template_rules(&text, &half_credit()),
                Ok(text.clone())
            );
        }
    }
}
