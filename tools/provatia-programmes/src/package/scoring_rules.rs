//! The rules of response processing that score the responses of an item.

use super::element::{Element, element, empty};
use super::processing::{float, is_null, set, sum, variable};
use super::question::{RESPONSE, Response};

/// The rules that add `points` for each of `expressions` that is true.
pub(super) fn add_where(
    expressions: impl IntoIterator<Item = Element>,
    points: f64,
) -> Vec<Element> {
    let rule =
        |expression| condition([element("qti-response-if", [expression, add(float(points))])]);
    expressions.into_iter().map(rule).collect()
}

/// The rules that add up what each of `responses` gives, 0 for one that is
/// NULL: what its mapping gives, or, where it has none, `correct` for its
/// correct value, which is how the assessment platform writes the choices of
/// one question and reads them again.
pub(super) fn sum_of(responses: &[Response], correct: f64) -> Vec<Element> {
    let rule = |response: &Response| {
        let identifier = &response.identifier;
        let answered = if response.mapping.is_some() {
            element("qti-response-else", [add(mapped(identifier))])
        } else {
            let points = add(float(correct));
            element("qti-response-else-if", [is_correct(identifier), points])
        };
        condition([element("qti-response-if", [is_null(identifier)]), answered])
    };
    responses.iter().map(rule).collect()
}

/// The rules of the response processing template `map_response.xml` of
/// QTI 3, written out so that the explanation's rule follows them: 0 for no
/// response, and the mapping of the response otherwise.
pub(super) fn map_response() -> Vec<Element> {
    vec![condition([
        element(
            "qti-response-if",
            [is_null(RESPONSE), set("SCORE", float(0.0))],
        ),
        element("qti-response-else", [set("SCORE", mapped(RESPONSE))]),
    ])]
}

/// The rules of response processing that score `correct` for the correct
/// response, 0 for none, and `incorrect` for another.
pub(super) fn match_correct(correct: f64, incorrect: f64) -> Vec<Element> {
    let score = |points| set("SCORE", float(points));
    vec![condition([
        element("qti-response-if", [is_null(RESPONSE), score(0.0)]),
        element(
            "qti-response-else-if",
            [is_correct(RESPONSE), score(correct)],
        ),
        element("qti-response-else", [score(incorrect)]),
    ])]
}

/// The rule of the `branches` of a condition.
fn condition(branches: impl IntoIterator<Item = Element>) -> Element {
    element("qti-response-condition", branches)
}

/// The rule that adds `value` to the score.
fn add(value: Element) -> Element {
    set("SCORE", sum([variable("SCORE"), value]))
}

/// Whether the response `identifier` is its correct value.
fn is_correct(identifier: &str) -> Element {
    let correct = empty(format!(r#"qti-correct identifier="{identifier}""#));
    element("qti-match", [variable(identifier), correct])
}

/// What the mapping of the response `identifier` gives for it.
fn mapped(identifier: &str) -> Element {
    empty(format!(r#"qti-map-response identifier="{identifier}""#))
}
