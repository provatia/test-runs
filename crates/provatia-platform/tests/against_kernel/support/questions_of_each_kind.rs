//! A question of each kind, as a request states it, with what is right.

use serde_json::{Value, json};

/// What explains each question of [`kinds`].
pub(crate) const EXPLANATION: &str = "Iron oxide colours its soil.";

/// How to mark the essay and the spoken question of [`marked_kinds`].
pub(crate) const GUIDE: &str = "Names the oxide.";

/// A question of the kind `kind` that states `answers`, and points if they
/// do.
pub(crate) fn question(kind: &str, answers: &Value) -> Value {
    let mut question = json!({
        "kind": kind,
        "language": "en",
        "text": format!("<p>Answer the question {kind} about Mars.</p>"),
    });
    let members = question.as_object_mut().expect("an object");
    members.extend(answers.as_object().expect("an object").clone());
    question
}

/// Questions of each kind that no marker scores, each explained, with the
/// right responses to it and its points. Those about a picture use `picture`,
/// a root and the path of a file in it.
pub(crate) fn kinds(picture: &(String, String)) -> Vec<(Value, Value, f64)> {
    let mut kinds = chosen_or_typed();
    kinds.extend(in_a_text());
    kinds.extend(on_a_picture(picture));
    kinds.push(in_parts());
    for (question, ..) in &mut kinds {
        question["explanation"] = json!(format!("<p>{EXPLANATION}</p>"));
    }
    kinds
}

/// The options that the questions of this module offer.
fn options() -> Value {
    json!([
        { "id": "A", "text": "Venus" },
        { "id": "B", "text": "Mars" },
        { "id": "C", "text": "The <i>red</i> planet" },
    ])
}

/// Questions answered by choosing and by typing, as [`kinds`] gives them.
fn chosen_or_typed() -> Vec<(Value, Value, f64)> {
    let one = json!({ "options": options(), "right": "B", "points": 4 });
    let several = json!({ "options": options(), "right": ["B", "C"], "points": 2 });
    let statements = json!({
        "columns": [{ "id": "T", "text": "True" }, { "id": "F", "text": "False" }],
        "statements": [
            { "id": "S1", "text": "Mars is red.", "right": ["T"] },
            { "id": "S2", "text": "Mars is a star.", "right": ["F"] },
        ],
        "points_for": "each",
    });
    let pairs = json!({
        "as_pairs": true,
        "columns": [
            { "id": "C1", "text": "Jakarta", "takes": 1 },
            { "id": "C2", "text": "Tokyo", "takes": 1 },
            { "id": "C3", "text": "Kyoto", "takes": 1 },
        ],
        "statements": [
            { "id": "S1", "text": "Indonesia", "right": ["C1"] },
            { "id": "S2", "text": "Japan", "right": ["C2", "C3"] },
        ],
        "choose": { "greatest": 3 },
    });
    let number = json!({ "answer": "number", "accepted": ["3.5"], "wrong_costs": 0.5 });
    let text = json!({
        "answer": "text",
        "accepted": ["Olympus Mons", "Mons Olympus"],
        "look": { "width": 20 },
    });
    let to = |response: Value| json!({ "RESPONSE": response });
    vec![
        (
            question("one_answer", &one),
            to(json!({ "base": { "identifier": "B" } })),
            4.0,
        ),
        (
            question("several_answers", &several),
            to(json!({ "list": { "identifier": ["C", "B"] } })),
            2.0,
        ),
        (
            question("statements", &statements),
            to(json!({ "list": { "directedPair": [["S1", "T"], ["S2", "F"]] } })),
            2.0,
        ),
        (
            question("statements", &pairs),
            to(json!({ "list": { "directedPair": [["S2", "C3"], ["S1", "C1"], ["S2", "C2"]] } })),
            1.0,
        ),
        (
            question("typed", &number),
            to(json!({ "base": { "string": "3,50" } })),
            1.0,
        ),
        (
            question("typed", &text),
            to(json!({ "base": { "string": "olympus mons" } })),
            1.0,
        ),
    ]
}

/// The question `question` with the text `text`.
fn with_text(mut question: Value, text: &str) -> Value {
    question["text"] = json!(text);
    question
}

/// Questions of places in a text, as [`kinds`] gives them.
fn in_a_text() -> Vec<(Value, Value, f64)> {
    let gaps = r#"<p>Mars <span id="g1"/> red and <span id="g2"/> two moons.</p>"#;
    // The identifiers of gaps say nothing of their order, and those of the
    // choices are each gap's own.
    let listed = r#"<p>Mars <span id="late"/> red and <span id="early"/> two moons.</p>"#;
    let is = json!([{ "id": "A", "text": "is" }, { "id": "B", "text": "are" }]);
    let has = json!([{ "id": "A", "text": "have" }, { "id": "B", "text": "has" }]);
    let from_list = json!({
        "filled": "from_list",
        "gaps": [
            { "id": "late", "choices": is, "right": "A" },
            { "id": "early", "choices": has, "right": "B" },
        ],
        "points_for": "each",
    });
    let from_bank = json!({
        "filled": "from_bank",
        "bank": [
            { "id": "A", "text": "is", "uses": 1 },
            { "id": "B", "text": "has", "uses": 1 },
            { "id": "C", "text": "was" },
        ],
        "gaps": [{ "id": "g1", "right": "A" }, { "id": "g2", "right": "B" }],
        "look": { "words_side": "top" },
    });
    let typed = json!({
        "filled": "typed",
        "gaps": [
            { "id": "g1", "answer": "text", "accepted": ["is"], "width": 5 },
            { "id": "g2", "answer": "text", "accepted": ["has", "owns"], "width": 3 },
        ],
        "dashes": true,
        "points": 2,
    });
    let words = r#"<p>Mars <span id="w1">are</span> the <span id="w2">fourth</span> planet.</p>"#;
    let marked = json!({ "right": ["w1"], "choose": { "greatest": 1 } });
    let base = |value: &str| json!({ "base": { "string": value } });
    vec![
        (
            with_text(question("gaps", &from_list), listed),
            json!({ "late": { "base": { "identifier": "A" } }, "early": { "base": { "identifier": "B" } } }),
            2.0,
        ),
        (
            with_text(question("gaps", &from_bank), gaps),
            json!({ "RESPONSE": { "list": { "directedPair": [["A", "g1"], ["B", "g2"]] } } }),
            1.0,
        ),
        (
            with_text(question("gaps", &typed), gaps),
            json!({ "g1": base("IS"), "g2": base("owns") }),
            2.0,
        ),
        (
            with_text(question("words", &marked), words),
            json!({ "RESPONSE": { "base": { "identifier": "w1" } } }),
            1.0,
        ),
    ]
}

/// Questions of places on `picture`, a root and the path of a file in it, as
/// [`kinds`] gives them.
fn on_a_picture((root, file): &(String, String)) -> Vec<(Value, Value, f64)> {
    let picture = json!({ "file": file, "description": "Mars", "width": 60, "height": 40 });
    let north =
        json!({ "id": "N", "name": "North", "shape": "circle", "x": 30, "y": 5, "radius": 5 });
    let south = json!({
        "id": "S", "name": "South", "shape": "rectangle", "left": 0, "top": 20, "width": 60, "height": 20,
    });
    let west = json!({
        "id": "W", "name": "West", "shape": "outline", "corners": [[0, 0], [20, 0], [0, 20]],
    });
    let labelled = |place: &Value, right: &str| {
        let mut place = place.clone();
        place["right"] = json!(right);
        place
    };
    let places = json!({
        "root": root,
        "picture": picture,
        "places": [north, south, west],
        "right": ["N", "S"],
        "points_for": "each",
    });
    let labels = json!({
        "root": root,
        "picture": picture,
        "places": [labelled(&north, "A"), labelled(&west, "B")],
        "bank": [
            { "id": "A", "text": "Ice" },
            { "id": "B", "text": format!("<img src=\"{file}\" alt=\"Dust\"/>") },
        ],
    });
    vec![
        (
            question("places", &places),
            json!({ "RESPONSE": { "list": { "identifier": ["S", "N"] } } }),
            2.0,
        ),
        (
            question("labels", &labels),
            json!({ "RESPONSE": { "list": { "directedPair": [["A", "N"], ["B", "W"]] } } }),
            1.0,
        ),
    ]
}

/// A question that gives its points where each of its parts is right, as
/// [`kinds`] gives it.
fn in_parts() -> (Value, Value, f64) {
    let parts = json!({
        "points": 3,
        "parts": [
            {
                "id": "p1",
                "kind": "words",
                "text": "<p>Mars <span id=\"w1\">are</span> <span id=\"w2\">red</span>.</p>",
                "right": ["w1"],
            },
            {
                "id": "p2",
                "kind": "one_answer",
                "text": "<p>What should it say?</p>",
                "options": options(),
                "right": "B",
                "look": { "labels": "numbers" },
            },
        ],
    });
    let responses = json!({
        "p1": { "list": { "identifier": ["w1"] } },
        "p2": { "base": { "identifier": "B" } },
    });
    (question("parts", &parts), responses, 3.0)
}

/// Questions of each kind that a marker scores.
pub(crate) fn marked_kinds() -> [Value; 2] {
    let guide = format!("<p>{GUIDE}</p>");
    [
        question(
            "essay",
            &json!({ "least_words": 100, "greatest_words": 250, "points": 10, "guide": guide }),
        ),
        question(
            "spoken",
            &json!({ "prepare_seconds": 15, "speak_seconds": 45, "points": 5, "guide": guide }),
        ),
    ]
}
