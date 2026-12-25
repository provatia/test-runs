//! The rules of response processing that score the responses of an item.

use super::question::Response;

/// The rule that adds the expression `value` to the score.
fn adds(value: &str) -> [String; 6] {
    [
        r#"        <qti-set-outcome-value identifier="SCORE">"#.to_owned(),
        "          <qti-sum>".to_owned(),
        r#"            <qti-variable identifier="SCORE"/>"#.to_owned(),
        format!("            {value}"),
        "          </qti-sum>".to_owned(),
        "        </qti-set-outcome-value>".to_owned(),
    ]
}

/// The number `points`.
fn number(points: f64) -> String {
    format!(r#"<qti-base-value base-type="float">{points}</qti-base-value>"#)
}

/// The rules that add `points` for each of `expressions` that is true.
pub(super) fn add_where(
    expressions: impl IntoIterator<Item = Vec<String>>,
    points: f64,
) -> Vec<String> {
    let mut lines = Vec::new();
    for expression in expressions {
        lines.extend([
            "    <qti-response-condition>".to_owned(),
            "      <qti-response-if>".to_owned(),
        ]);
        lines.extend(expression.into_iter().map(|line| format!("        {line}")));
        lines.extend(adds(&number(points)));
        lines.extend([
            "      </qti-response-if>".to_owned(),
            "    </qti-response-condition>".to_owned(),
        ]);
    }
    lines
}

/// The rules that add up what each of `responses` gives, 0 for one that is
/// NULL: what its mapping gives, or, where it has none, `correct` for its
/// correct value.
pub(super) fn sum_of(responses: &[Response], correct: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for Response {
        identifier,
        mapping,
        ..
    } in responses
    {
        lines.extend([
            "    <qti-response-condition>".to_owned(),
            "      <qti-response-if>".to_owned(),
            "        <qti-is-null>".to_owned(),
            format!(r#"          <qti-variable identifier="{identifier}"/>"#),
            "        </qti-is-null>".to_owned(),
            "      </qti-response-if>".to_owned(),
        ]);
        if mapping.is_some() {
            lines.push("      <qti-response-else>".to_owned());
            lines.extend(adds(&format!(
                r#"<qti-map-response identifier="{identifier}"/>"#
            )));
            lines.push("      </qti-response-else>".to_owned());
        } else {
            lines.push("      <qti-response-else-if>".to_owned());
            lines.extend(matched_response(identifier, "        "));
            lines.extend(adds(&number(correct)));
            lines.push("      </qti-response-else-if>".to_owned());
        }
        lines.push("    </qti-response-condition>".to_owned());
    }
    lines
}

/// The rules of the response processing template `map_response.xml` of
/// QTI 3, written out so that the explanation's rule follows them: 0 for no
/// response, and the mapping of the response otherwise.
pub(super) fn map_response() -> Vec<String> {
    [
        "    <qti-response-condition>",
        "      <qti-response-if>",
        "        <qti-is-null>",
        r#"          <qti-variable identifier="RESPONSE"/>"#,
        "        </qti-is-null>",
        r#"        <qti-set-outcome-value identifier="SCORE">"#,
        r#"          <qti-base-value base-type="float">0.0</qti-base-value>"#,
        "        </qti-set-outcome-value>",
        "      </qti-response-if>",
        "      <qti-response-else>",
        r#"        <qti-set-outcome-value identifier="SCORE">"#,
        r#"          <qti-map-response identifier="RESPONSE"/>"#,
        "        </qti-set-outcome-value>",
        "      </qti-response-else>",
        "    </qti-response-condition>",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The rules of response processing that score `correct` for the correct
/// response, 0 for none, and `incorrect` for another.
pub(super) fn match_correct(correct: f64, incorrect: f64) -> Vec<String> {
    match_all_correct(&["RESPONSE"], correct, incorrect)
}

/// The rules that score a question `correct` points where each of the
/// `responses` is its correct value, 0 where the first is NULL, and
/// `incorrect` otherwise.
pub(super) fn match_all_correct(responses: &[&str], correct: f64, incorrect: f64) -> Vec<String> {
    let set = |points: f64| {
        [
            r#"        <qti-set-outcome-value identifier="SCORE">"#.to_owned(),
            format!("          {}", number(points)),
            "        </qti-set-outcome-value>".to_owned(),
        ]
    };
    let mut lines = vec![
        "    <qti-response-condition>".to_owned(),
        "      <qti-response-if>".to_owned(),
        "        <qti-is-null>".to_owned(),
        r#"          <qti-variable identifier="RESPONSE"/>"#.to_owned(),
        "        </qti-is-null>".to_owned(),
    ];
    lines.extend(set(0.0));
    lines.extend([
        "      </qti-response-if>".to_owned(),
        "      <qti-response-else-if>".to_owned(),
    ]);
    if let [response] = responses {
        lines.extend(matched_response(response, "        "));
    } else {
        lines.push("        <qti-and>".to_owned());
        for response in responses {
            lines.extend(matched_response(response, "          "));
        }
        lines.push("        </qti-and>".to_owned());
    }
    lines.extend(set(correct));
    lines.extend([
        "      </qti-response-else-if>".to_owned(),
        "      <qti-response-else>".to_owned(),
    ]);
    lines.extend(set(incorrect));
    lines.extend([
        "      </qti-response-else>".to_owned(),
        "    </qti-response-condition>".to_owned(),
    ]);
    lines
}

/// The expression, indented by `indent`, that `response` is its correct
/// value.
fn matched_response(response: &str, indent: &str) -> [String; 4] {
    [
        format!("{indent}<qti-match>"),
        format!(r#"{indent}  <qti-variable identifier="{response}"/>"#),
        format!(r#"{indent}  <qti-correct identifier="{response}"/>"#),
        format!("{indent}</qti-match>"),
    ]
}
