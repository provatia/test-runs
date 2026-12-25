//! The reports of the open session that answer each request.

use std::time::Duration;

use provatia_qti::content::{BodyPart, ShowHide};
use provatia_qti::xml::{self, Element, Node};
use provatia_qti::{AssessmentItem, Cardinality, Identifier, View, binding};
use provatia_qti_runtime::{
    Feedback, ItemContent, ItemSession, ItemState, TestContent, TestSession, Timestamp,
};
use provatia_runtime_adapter::OpenSession;
use serde_json::{Map, Value as Json, json};

/// The report of the session's state, variables, and, for a test, position,
/// moves, and the time left at `at`, the time of the request.
pub(crate) fn report(running: &OpenSession, at: Timestamp) -> Json {
    match running {
        OpenSession::Item {
            content, session, ..
        } => {
            let presented = session.presented(content, Feedback::Shown);
            json!({ "item": item_report(content, session, &presented) })
        }
        OpenSession::Test { content, session } => test_report(content, session, at),
    }
}

/// The report of a test's session: its state, outcome values, position,
/// moves, and the time left at `at`, and the report of each item it
/// presents.
fn test_report(content: &TestContent, session: &TestSession, at: Timestamp) -> Json {
    let remaining: Map<String, Json> = session
        .remaining(content, at)
        .into_iter()
        .map(|(scope, left)| (scope.to_string(), left.map_or(Json::Null, seconds)))
        .collect();
    let variables: Map<String, Json> = session
        .outcomes()
        .map(|(identifier, value)| {
            // An outcome a CAT engine set may have no declaration.
            let cardinality = content
                .test()
                .outcome_declaration(identifier)
                .map(|declaration| declaration.cardinality)
                .or_else(|| value.cardinality())
                .unwrap_or(Cardinality::Single);
            (identifier.to_string(), binding::to_json(value, cardinality))
        })
        .collect();
    let items: Map<String, Json> = session
        .presented_items(content)
        .filter_map(|(key, item)| {
            let item_session = session.item_session(content, key)?;
            // In a test, the item is presented as its item session control
            // allows; with no review allowed, nothing of it is presented.
            let presented = session
                .presented(content, key)
                .unwrap_or_else(|| AssessmentItem {
                    item_body: None,
                    modal_feedbacks: Vec::new(),
                    ..item.item().clone()
                });
            let mut report = item_report(item, &item_session, &presented);
            let shown = session
                .item_control(content, key)
                .is_some_and(|control| control.show_solution);
            report["solutionAvailable"] =
                Json::Bool(shown && item_session.state() == ItemState::Closed);
            Some((key.to_string(), report))
        })
        .collect();
    let feedback: Vec<Json> = session
        .feedback(content)
        .into_iter()
        .map(|feedback| {
            json!({
                "access": feedback.access.token(),
                "outcome": feedback.outcome_identifier.as_str(),
                "identifier": feedback.identifier.as_str(),
                "showHide": feedback.show_hide.token(),
            })
        })
        .collect();
    let rubric_blocks: Map<String, Json> = View::ALL
        .iter()
        .map(|view| {
            let ids: Vec<Json> = session
                .rubric_blocks(content, *view)
                .iter()
                .filter_map(|block| block.id().map(|id| Json::from(id.as_str())))
                .collect();
            (view.token().to_owned(), Json::from(ids))
        })
        .collect();
    let stage_request = session.stage_request(content).map(|request| {
        json!({
            "section": request.section.as_str(),
            "itemResults": session.item_results(content, &request),
        })
    });
    let moves = session.moves(content, at);
    json!({ "test": {
        "state": session.state().token(),
        "position": session.position(content).map(|position| json!({
            "testPart": position.test_part.as_str(),
            "item": position.key.to_string(),
        })),
        "moves": {
            "next": moves.next,
            "previous": moves.previous,
            "items": moves.items.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "endTestPart": moves.end_test_part,
            "endTest": moves.end_test,
        },
        "variables": variables,
        "presented": session
            .presented_items(content)
            .map(|(key, _)| key.to_string())
            .collect::<Vec<_>>(),
        "items": items,
        "remaining": remaining,
        "feedback": feedback,
        "rubricBlocks": rubric_blocks,
        "stageRequest": stage_request,
    }})
}

/// `duration` in seconds: a whole number where it is one.
fn seconds(duration: Duration) -> Json {
    if duration.subsec_millis() == 0 {
        Json::from(duration.as_secs())
    } else {
        Json::from(duration.as_secs_f64())
    }
}

/// The report of an item's session: its state, variable values, choice
/// orders, feedback, the outcomes awaiting an external score, the
/// candidate's comment, and the item as `presented`, with its solution where
/// the session shows one.
fn item_report(content: &ItemContent, session: &ItemSession, presented: &AssessmentItem) -> Json {
    let variables: Map<String, Json> = session
        .variable_identifiers()
        .filter_map(|identifier| {
            let value = session.variable(identifier)?;
            let (cardinality, _) = session.variable_type(content, identifier)?;
            Some((
                identifier.to_string(),
                binding::to_json(&value, cardinality),
            ))
        })
        .collect();
    let order: Map<String, Json> = session
        .choice_orders()
        .map(|(response, order)| {
            (
                response.to_string(),
                order
                    .iter()
                    .map(|choice| Json::from(choice.as_str()))
                    .collect(),
            )
        })
        .collect();
    let awaiting: Vec<Json> = session
        .awaiting_external_scores(content)
        .into_iter()
        .map(|(outcome, kind)| json!({ "outcome": outcome.as_str(), "kind": kind.token() }))
        .collect();
    let mut report = json!({
        "state": session.state().token(),
        "variables": variables,
        "order": order,
        "feedback": feedback_report(presented),
        "awaitingExternalScore": awaiting,
        "comment": session.comment(),
        "presented": presented_report(content.item(), presented),
    });
    if let Some(solution) = session.solution(content) {
        report["solution"] = solution
            .iter()
            .filter_map(|(identifier, value)| {
                let (cardinality, _) = session.variable_type(content, identifier)?;
                Some((identifier.to_string(), binding::to_json(value, cardinality)))
            })
            .collect::<Map<String, Json>>()
            .into();
    }
    report
}

/// The report of the feedback `presented`, the item as presented, holds:
/// each feedback block and inline feedback of its body, in document order,
/// then each modal feedback, as its element and the attributes that decide
/// when it is shown, `show-hide` with its default, `show`.
fn feedback_report(presented: &AssessmentItem) -> Vec<Json> {
    let report = |element: &str,
                  outcome: &Identifier,
                  identifier: &Identifier,
                  show_hide: Option<ShowHide>| {
        json!({
            "element": element,
            "outcome": outcome.as_str(),
            "identifier": identifier.as_str(),
            "showHide": show_hide.unwrap_or(ShowHide::Show).token(),
        })
    };
    let mut feedback = Vec::new();
    if let Some(body) = &presented.item_body {
        body.visit(|part| match part {
            BodyPart::FeedbackBlock(block) => feedback.push(report(
                "qti-feedback-block",
                &block.outcome_identifier,
                &block.identifier,
                block.show_hide,
            )),
            BodyPart::FeedbackInline(inline) => feedback.push(report(
                "qti-feedback-inline",
                &inline.outcome_identifier,
                &inline.identifier,
                inline.show_hide,
            )),
            _ => {}
        });
    }
    feedback.extend(presented.modal_feedbacks.iter().map(|modal| {
        report(
            "qti-modal-feedback",
            &modal.outcome_identifier,
            &modal.identifier,
            Some(modal.show_hide),
        )
    }));
    feedback
}

/// The report of each element of `item` that carries an `id`, by its `id`,
/// as `presented`, the item as presented, holds it: its local name as
/// `element`, its text as `text`, each run of whitespace read as one space
/// and the text trimmed, and, for an `object`, its parameters by name as
/// `parameters`; or `null` where `presented` holds no element with that
/// `id`.
fn presented_report(item: &AssessmentItem, presented: &AssessmentItem) -> Json {
    let written = item.to_xml();
    // The report of a test holds one of every item it presents, after each
    // step, and parsing took most of its time.
    if !written.contains(" id=") {
        return Json::Object(Map::new());
    }
    // The model writes well-formed XML, which parses, so a failed parse,
    // which would report nothing, cannot occur.
    let mut shown = Map::new();
    if let Ok(root) = xml::parse(&presented.to_xml()) {
        identified(&root, &mut |id, element| {
            shown.insert(id.to_owned(), element_report(element));
        });
    }
    let mut report = Map::new();
    if let Ok(root) = xml::parse(&written) {
        identified(&root, &mut |id, _| {
            report.insert(id.to_owned(), shown.remove(id).unwrap_or(Json::Null));
        });
    }
    report.into()
}

/// Calls `visit` with each element under `element`, itself included, that
/// carries an `id`, with that `id`.
fn identified<'e>(element: &'e Element, visit: &mut impl FnMut(&'e str, &'e Element)) {
    if let Some(id) = element.attribute(None, "id") {
        visit(&id.value, element);
    }
    for child in element.elements() {
        identified(child, visit);
    }
}

/// The report of `element` as [`presented_report`] states it.
fn element_report(element: &Element) -> Json {
    let mut text = String::new();
    append_text(element, &mut text);
    let mut report = json!({
        "element": element.name.local,
        "text": text.split_whitespace().collect::<Vec<_>>().join(" "),
    });
    if element.name.local == "object" {
        report["parameters"] = element
            .elements()
            .filter(|child| child.name.local == "param")
            .filter_map(|param| {
                let name = param.attribute(None, "name")?;
                let value = param.attribute(None, "value")?;
                Some((name.value.clone(), Json::from(value.value.as_str())))
            })
            .collect::<Map<String, Json>>()
            .into();
    }
    report
}

/// Appends the text of `element`, that of the elements inside it included,
/// to `text`.
fn append_text(element: &Element, text: &mut String) {
    for node in &element.content {
        match node {
            Node::Text { text: run, .. } => text.push_str(run),
            Node::Element(child) => append_text(child, text),
        }
    }
}

#[cfg(test)]
mod tests {
    use provatia_runtime_adapter::open_fixture;
    use serde_json::json;

    use super::*;

    #[test]
    fn an_item_report_holds_the_state_variables_order_and_awaited_scores() {
        let running =
            open_fixture("item", "choice/single-selection/item.xml").expect("the item opens");
        assert_eq!(
            report(
                &running,
                Timestamp::from_unix_milliseconds(1_767_603_600_000)
            ),
            json!({ "item": {
                "state": "initial",
                "variables": {
                    "numAttempts": { "base": { "integer": 0 } },
                    "duration": { "base": { "duration": "PT0S" } },
                    "completionStatus": { "base": { "identifier": "not_attempted" } },
                    "QTI_CONTEXT": { "record": null },
                    "RESPONSE": { "base": null },
                    "SCORE": { "base": { "float": 0.0 } },
                },
                "order": { "RESPONSE": ["ChoiceA", "ChoiceB", "ChoiceC"] },
                "feedback": [],
                "awaitingExternalScore": [],
                "presented": {},
                "comment": null,
            }})
        );
    }

    #[test]
    fn a_test_report_holds_the_position_moves_variables_and_item_sessions() {
        let running =
            open_fixture("test", "submission/individual/test.xml").expect("the test opens");
        let report = report(
            &running,
            Timestamp::from_unix_milliseconds(1_767_603_600_000),
        );
        let test = &report["test"];
        assert_eq!(test["state"], "initial");
        assert_eq!(test["position"], json!({ "testPart": "P1", "item": "I1" }));
        assert_eq!(
            test["moves"],
            json!({
                "next": true,
                "previous": false,
                "items": ["I1", "I2"],
                "endTestPart": true,
                "endTest": true,
            })
        );
        assert_eq!(test["presented"], json!(["I1", "I2"]));
        assert_eq!(
            test["variables"]["SCORE"],
            json!({ "base": { "float": 0.0 } })
        );
        assert_eq!(test["items"]["I2"]["state"], "initial");
    }
}
