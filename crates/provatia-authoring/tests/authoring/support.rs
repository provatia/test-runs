//! What the tests share: questions built in code, and those that a JSON
//! object states.

use axum::body::Body;
use axum::extract::{FromRequest, Request};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use provatia_api::{InvalidField, Members, RequestError};
use provatia_authoring::members;
use provatia_authoring::questions::choices::AnswerOption;
use provatia_authoring::questions::look::Look;
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::pictures::{Picture, Place, Shape};
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::statements::Column;
use provatia_authoring::questions::{Answers, Asked, Common, Question};
use provatia_qti::Identifier;
use serde_json::Value;

/// The error of a request, which no test answers.
#[derive(Debug)]
struct Refused(RequestError);

impl From<RequestError> for Refused {
    fn from(error: RequestError) -> Self {
        Self(error)
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        panic!("no test answers a request: {}", self.0)
    }
}

/// What `read` reads of the members of `body`, or the members at fault.
async fn stated<T>(
    body: &Value,
    read: impl FnOnce(&mut Members<Refused>) -> Option<T>,
) -> Result<T, Vec<InvalidField>> {
    let request = Request::builder()
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("a request");
    let members = Members::from_request(request, &()).await;
    let mut members = members.expect("an object");
    let read = read(&mut members);
    members.finish(read).map_err(|error| match error {
        Refused(RequestError::Invalid(errors)) => errors,
        Refused(error) => panic!("{error}"),
    })
}

/// The question that `body` states, or the members at fault.
pub(crate) async fn stated_question(body: &Value) -> Result<Question, Vec<InvalidField>> {
    stated(body, members::question).await
}

/// The passage that `body` states, or the members at fault.
pub(crate) async fn stated_passage(body: &Value) -> Result<Passage, Vec<InvalidField>> {
    stated(body, members::passage).await
}

/// The identifier `text`.
pub(crate) fn identifier(text: &str) -> Identifier {
    text.parse().expect("an identifier")
}

/// The points `text`.
pub(crate) fn points(text: &str) -> Points {
    text.parse().expect("points")
}

/// The option `id` whose text is `text`.
pub(crate) fn answer_option(id: &str, text: &str) -> AnswerOption {
    AnswerOption {
        id: identifier(id),
        text: text.parse().expect("a line"),
    }
}

/// The column `id`, which takes `takes` statements.
pub(crate) fn column(id: &str, text: &str, takes: Option<u32>) -> Column {
    Column {
        column: answer_option(id, text),
        takes,
    }
}

/// The question "Which?" of `answers`, which gives `points`.
pub(crate) fn question(points: Option<Points>, answers: Answers) -> Question {
    Question {
        common: Common {
            title: "Which?".to_owned(),
            language: Some("en".parse().expect("a language")),
            passage: None,
            sounds: Vec::new(),
            videos: Vec::new(),
            help: Vec::new(),
            instructions: None,
            explanation: None,
            questions: None,
        },
        asked: Asked {
            text: "<p>Which?</p>".parse().expect("a text"),
            points,
            look: Look::default(),
        },
        answers,
    }
}

/// The identifiers `prefix` 1 to `prefix` 3.
pub(crate) fn three(prefix: &str) -> [Identifier; 3] {
    [1, 2, 3].map(|number| identifier(&format!("{prefix}{number}")))
}

/// The places "p1" to "p3", one of each shape.
pub(crate) fn three_places() -> Vec<Place> {
    let shapes = [
        Shape::Rectangle {
            left: 0,
            top: 0,
            width: 100,
            height: 50,
        },
        Shape::Circle {
            x: 200,
            y: 200,
            radius: 25,
        },
        Shape::Outline {
            corners: vec![[10, 100], [60, 100], [35, 150]],
        },
    ];
    let named = three("p").into_iter().zip(shapes);
    named
        .map(|(id, shape)| Place {
            name: format!("Place \"{id}\""),
            id,
            shape,
        })
        .collect()
}

/// A map of 640 by 480 pixels.
pub(crate) fn picture() -> Picture {
    Picture {
        file: "media/map.png".to_owned(),
        description: "A map".to_owned(),
        width: 640,
        height: 480,
    }
}
