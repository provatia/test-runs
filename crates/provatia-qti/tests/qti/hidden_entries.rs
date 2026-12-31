//! The entries of a mapping that no answer reaches.

use provatia_qti::AssessmentItem;

use crate::support;

/// The entries that no answer reaches in the mappings of `item`, each variable
/// as `variable: keys`.
fn written(item: &AssessmentItem) -> Vec<String> {
    let hidden = item.hidden_entries().into_iter();
    hidden
        .map(|hidden| format!("{}: {}", hidden.variable, hidden.keys.join(", ")))
        .collect()
}

/// qti/content-inspection#Exact spelling after any
#[test]
fn an_entry_is_hidden_by_one_before_it_that_takes_all_its_answers() {
    let any = |key: &str, points: &str| {
        format!(r#"<qti-map-entry map-key="{key}" mapped-value="{points}"/>"#)
    };
    let exact =
        |key: &str, points: &str| any(key, points).replace("/>", r#" case-sensitive="true"/>"#);
    for (base_type, entries, expected) in [
        ("string", any("York", "0.5") + &exact("York", "1"), "York"),
        ("string", exact("York", "1") + &any("York", "0.5"), ""),
        ("string", any("York", "1") + &any("YORK ", "0"), "YORK "),
        ("string", any("York", "1") + &any("york", "1.0"), ""),
        ("string", exact("York", "1") + &exact("york", "0.5"), ""),
        ("string", exact("York", "1") + &exact("York", "0.5"), "York"),
        (
            "string",
            exact("York", "1") + &any("york", "0.5") + &exact("YORK", "0") + &exact("York", "1"),
            "YORK",
        ),
        (
            "string",
            any("York", "0.5") + &exact("York", "0.5") + &exact("York", "1"),
            "York",
        ),
        ("string", exact("10", "1") + &any("10", "0.5"), "10"),
        ("identifier", any("A", "1") + &any("a", "0"), ""),
        ("identifier", any("A", "1") + &any("A", "0"), "A"),
        ("integer", any("5", "1") + &any("+5", "0"), "+5"),
        ("pair", any("A B", "1") + &any("B A", "0"), "B A"),
        ("directedPair", any("A B", "1") + &any("B A", "0"), ""),
        ("float", any("NaN", "1") + &any("NaN", "0"), ""),
    ] {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-response-declaration identifier="PLAIN" cardinality="single" base-type="string"/>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="{base_type}"><qti-mapping>{entries}</qti-mapping></qti-response-declaration>
</qti-assessment-item>"#
        ))
        .unwrap_or_else(|error| panic!("{entries}: {error}"));
        let expected: Vec<_> = (!expected.is_empty())
            .then(|| format!("RESPONSE: {expected}"))
            .into_iter()
            .collect();
        assert_eq!(written(&item), expected, "{base_type} {entries}");
    }
}

#[test]
fn of_the_examples_and_the_items_here_only_these_have_an_entry_that_no_answer_reaches() {
    const EXAMPLES: &str = "conformance/sources/qti-examples/qtiv3-examples/";
    let mut reported = Vec::new();
    for directory in [
        "conformance/sources/qti-examples",
        "conformance/fixtures",
        "content",
    ] {
        for path in support::documents_under(directory) {
            let Ok(item) = AssessmentItem::read(&support::document(&path)) else {
                continue;
            };
            for hidden in written(&item) {
                reported.push(format!("{path}: {hidden}"));
            }
        }
    }
    let expected = [
        format!("{EXAMPLES}items/shared-vocabulary/Items/Item_QTI3_RichardTake3_01/text_entry_qti3.xml: RESPONSE: york"),
        format!("{EXAMPLES}packaging/items/text_entry.xml: RESPONSE: york"),
        "conformance/fixtures/runtime/response-processing/first-map-entry/item.xml: ANY_FIRST: York".to_owned(),
    ];
    assert_eq!(reported, expected);
}
