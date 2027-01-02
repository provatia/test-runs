//! What the answers to an item score when it runs, beside what the library
//! reads of its document without running it.

use std::collections::BTreeMap;
use std::slice;

use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, Cost, Identifier, Penalty, ResponseDeclaration, Single,
    VariableValue,
};
use provatia_qti_runtime::{ItemContent, ItemInputError, ItemSession, Timestamp};

/// The score that the item `document` gives `responses`, if it takes them.
///
/// # Errors
///
/// Returns why the item does not take them.
///
/// # Panics
///
/// Panics if `document` is no item that runs and sets a `SCORE`.
pub fn score_by(
    document: &str,
    responses: BTreeMap<Identifier, VariableValue>,
) -> Result<f64, ItemInputError> {
    let item = AssessmentItem::read(document).expect("an item");
    score(&ItemContent::new(item).expect("the item runs"), responses)
}

/// The score that the item of `content` gives `responses`, if it takes them.
fn score(
    content: &ItemContent,
    responses: BTreeMap<Identifier, VariableValue>,
) -> Result<f64, ItemInputError> {
    let mut session = ItemSession::new(content, 1);
    let at = |seconds: i64| Timestamp::from_unix_milliseconds(seconds * 1_000);
    session.begin(content, at(0)).expect("the item begins");
    session.respond(content, responses)?;
    session.submit(content, at(1)).expect("the item ends");
    match session.variable(&Identifier::from_static("SCORE")) {
        Some(VariableValue::Single(Single::Float(score))) => Ok(score),
        other => panic!("{other:?} is no score"),
    }
}

/// Checks that [`AssessmentItem::answer_scores`] reads of the item `document`,
/// which processing scores, what its answers get: each value of a response
/// that takes one, and otherwise each right value, or word of a text, after
/// those before it, and a wrong value in the place of the last.
///
/// # Panics
///
/// Panics where the two differ, and as [`score_by`] does.
pub fn assert_scores_are_read_as_run(document: &str) {
    let item = AssessmentItem::read(document).expect("an item");
    let read = item.answer_scores();
    let content = ItemContent::new(item.clone()).expect("the item runs");
    let run = |of: &[(&ResponseDeclaration, &[Single])]| {
        let responses = of.iter().map(|(declaration, values)| {
            let mut values = values.to_vec();
            let value = match declaration.cardinality {
                Cardinality::Single => VariableValue::Single(values.remove(0)),
                Cardinality::Ordered => VariableValue::Ordered(values),
                _ => VariableValue::Multiple(values),
            };
            (declaration.identifier.clone(), value)
        });
        score(&content, responses.collect()).ok()
    };
    assert_eq!(run(&[]), Some(0.0), "no answer scores nothing: {document}");
    let responses = item.response_declarations.iter();
    let whole: Vec<_> = responses
        .filter_map(|declaration| Some((declaration, right(declaration)?)))
        .collect();
    // A wrong value may take what right ones gave, and leave no answer below 0.
    let takes_points = whole.iter().any(|(declaration, right)| {
        let offered = offered(document, declaration, right);
        let mut alone = offered.iter().map(slice::from_ref);
        alone.any(|value| run(&[(declaration, value)]).is_some_and(|score| score < 0.0))
    });
    assert_eq!(
        item.penalty(),
        takes_points.then_some(Penalty {
            wrong_answer: Cost::Points,
            no_answer: Cost::Nothing,
        }),
        "{read:?}: {document}"
    );
    let mut found = Vec::new();
    let mut apart = 0.0;
    for (declaration, right) in &whole {
        let of = |values: &[Single]| run(&[(declaration, values)]);
        let offered = offered(document, declaration, right);
        apart += of(right).expect("the right answer is taken");
        let mut grown = vec![0.0];
        grown.extend(growing(right).iter().filter_map(|values| of(values)));
        let part_way = &grown[..grown.len() - 1];
        // What each answer gives, and whether a wrong one is among them.
        let (scores, is_wrong_seen) = if declaration.cardinality == Cardinality::Single
            && part_way.iter().all(|score| *score <= 0.0)
        {
            let each = offered.iter().map(slice::from_ref);
            (each.filter_map(of).collect(), true)
        } else {
            let mut gains: Vec<f64> = grown.windows(2).map(|pair| pair[1] - pair[0]).collect();
            // The bound of 0 hides what a wrong value takes away from nothing.
            let others = &right[..right.len() - 1];
            let before = (!others.is_empty()).then(|| of(others)).flatten();
            let wrong = offered.iter().filter(|value| !right.contains(value));
            let taken = wrong.filter_map(|value| {
                Some(of(&[others, slice::from_ref(value)].concat())? - before?)
            });
            let count = gains.len();
            gains.extend(taken);
            let is_wrong_seen = gains.len() > count;
            (gains, is_wrong_seen)
        };
        let least = scores.iter().copied().fold(f64::INFINITY, f64::min);
        let most = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if (least, most) == (0.0, 0.0) {
            continue;
        }
        let near = |one: f64, other: f64| (one - other).abs() < 1e-9;
        let known = found.len();
        found
            .extend(read.iter().filter(|of| {
                near(of.maximum, most) && (!is_wrong_seen || near(of.minimum, least))
            }));
        assert!(
            found.len() > known,
            "{least} to {most} is not read, but {read:?}: {document}"
        );
    }
    // What several responses give only together.
    let whole: Vec<_> = whole
        .iter()
        .map(|(declaration, right)| (*declaration, right.as_slice()))
        .collect();
    let together = run(&whole).expect("the right answers are taken") - apart;
    let others: Vec<_> = read.iter().filter(|of| !found.contains(of)).collect();
    assert!(
        others
            .iter()
            .all(|of| of.minimum == 0.0 && of.maximum <= together + 1e-9),
        "{others:?} is read, and no answer gets it: {document}"
    );
    assert!(!read.is_empty(), "nothing is read: {document}");
}

/// The answer `right` as it grows, value by value, and a text word by word.
fn growing(right: &[Single]) -> Vec<Vec<Single>> {
    if let [Single::String(text)] = right {
        let ends = text.match_indices(' ').map(|(end, _)| end);
        let texts = ends.chain([text.len()]).map(|end| text[..end].to_owned());
        return texts.map(|text| vec![Single::String(text)]).collect();
    }
    (1..=right.len())
        .map(|count| right[..count].to_vec())
        .collect()
}

/// The values of the correct response to `declaration`, if it has any.
fn right(declaration: &ResponseDeclaration) -> Option<Vec<Single>> {
    let correct = declaration.correct_response.as_ref()?;
    let value = VariableValue::from_declared(declaration.cardinality, &correct.values);
    let values: Vec<_> = value.singles().cloned().collect();
    (!values.is_empty()).then_some(values)
}

/// Values that a candidate may give for `declaration` in the item `document`,
/// the `right` ones among them; it may not take each.
fn offered(document: &str, declaration: &ResponseDeclaration, right: &[Single]) -> Vec<Single> {
    let options = [
        "qti-simple-choice ",
        "qti-inline-choice ",
        "qti-hottext ",
        "qti-hotspot-choice ",
        "qti-simple-associable-choice ",
        "qti-associable-hotspot ",
        "qti-gap ",
        "qti-gap-text ",
        "qti-gap-img ",
    ];
    let elements = document.split('<');
    let elements = elements.filter(|element| options.iter().any(|name| element.starts_with(name)));
    let names: Vec<&str> = elements
        .filter_map(|element| element.split(r#" identifier=""#).nth(1)?.split('"').next())
        .collect();
    let base_type = declaration.base_type.expect("a response of one type");
    let texts: Vec<String> = match base_type {
        BaseType::Identifier => names.iter().map(ToString::to_string).collect(),
        BaseType::Pair | BaseType::DirectedPair => names
            .iter()
            .flat_map(|one| names.iter().map(move |other| format!("{one} {other}")))
            .collect(),
        _ => vec!["\u{a7}".to_owned(), "-987654".to_owned()],
    };
    let values = texts
        .iter()
        .filter_map(|text| Single::parse(base_type, text).ok());
    values.chain(right.iter().cloned()).collect()
}
