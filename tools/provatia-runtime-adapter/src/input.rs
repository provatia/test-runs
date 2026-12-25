//! Decoding the inputs of input requests and applying them to the open
//! session.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, File, Identifier, OutcomeDeclaration, VariableValue,
    binding, enumeration,
};
use provatia_qti_runtime::{
    ExternalScore, ItemKey, ItemSession, Move, Restored, StageOutcomes, TestContent, TestSession,
    Timestamp,
};
use provatia_service::log::chain;
use serde_json::Value as Json;

use crate::session::{self, ContentError, OpenSession};

/// What became of an input the runtime was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// The runtime accepted the input.
    Accepted,
    /// The runtime rejected the input. The protocol's answer to a rejected
    /// input carries no reason, so the rejection itself is dropped.
    Rejected,
    /// The runtime does not apply inputs of this kind, for the reason given:
    /// the protocol's `pending`.
    Pending(String),
}

impl From<bool> for Applied {
    fn from(accepted: bool) -> Self {
        if accepted {
            Applied::Accepted
        } else {
            Applied::Rejected
        }
    }
}

/// Applies an input to the open session.
///
/// # Errors
///
/// Returns why the input cannot be read or does not apply to the session.
pub fn apply(running: &mut OpenSession, input: &Json, at: Timestamp) -> Result<Applied, String> {
    let kind = input["type"]
        .as_str()
        .ok_or_else(|| format!("the input {input} has no type"))?;
    let kind = Input::from_token(kind)
        .ok_or_else(|| format!("{kind} is no type of input of the protocol"))?;
    let accepted = match running {
        OpenSession::Item {
            content,
            delivered,
            session,
        } => match kind {
            Input::Begin => session.begin(content, at).is_ok(),
            Input::Submit => match end_attempt_interaction(input)? {
                Some(interaction) => session.end_attempt(content, at, &interaction).is_ok(),
                None => session.submit(content, at).is_ok(),
            },
            Input::Respond => match responses(content.item(), input)? {
                Some(values) => session.respond(content, values).is_ok(),
                None => false,
            },
            Input::Suspend => session.suspend(content, at).is_ok(),
            Input::Resume => session.resume(content, at).is_ok(),
            Input::Restore => {
                let saved = session.save();
                match ItemSession::restore(content, &saved) {
                    Ok(restored) => {
                        **session = restored;
                        true
                    }
                    Err(error) => {
                        return Err(format!("the saved session does not restore: {error}"));
                    }
                }
            }
            Input::Play => session.play(content, &interaction(input)?).is_ok(),
            Input::Reevaluate => {
                let path = input["document"]
                    .as_str()
                    .ok_or_else(|| format!("{input} names no document"))?;
                let version = match session::version(path) {
                    Ok(version) => version,
                    Err(ContentError::Pending(reason)) => return Ok(Applied::Pending(reason)),
                    Err(ContentError::Error(message)) => return Err(message),
                };
                let shown = delivered.as_deref().unwrap_or(content);
                let accepted = session.reevaluate(content, shown, &version).is_ok();
                if accepted {
                    let before = std::mem::replace(content, Box::new(version));
                    delivered.get_or_insert(before);
                }
                accepted
            }
            Input::ExternalScore => {
                match external_score(&content.item().outcome_declarations, input)? {
                    Some((outcome, value)) => {
                        session.score_externally(content, &outcome, value).is_ok()
                    }
                    None => false,
                }
            }
            Input::Comment => {
                return Ok(Applied::Pending(
                    "the runtime takes comments on the items of a test".to_owned(),
                ));
            }
            Input::Navigate
            | Input::EndTestPart
            | Input::EndTest
            | Input::GrantTime
            | Input::Stage
            | Input::NoStage
            | Input::Terminate => {
                return Err(format!(
                    "the input {input} does not apply to an item session"
                ));
            }
        },
        OpenSession::Test { content, session } => {
            return apply_to_test(content, session, kind, input, at);
        }
    };
    Ok(accepted.into())
}

/// Applies an input of `kind`, `input`, to `session`, a test session of
/// `content`, which carries from then on the version of an item the session
/// is re-evaluated against.
fn apply_to_test(
    content: &mut TestContent,
    session: &mut TestSession,
    kind: Input,
    input: &Json,
    at: Timestamp,
) -> Result<Applied, String> {
    let accepted = match kind {
        Input::Begin => session.begin(content, at).is_ok(),
        // The fixtures give these to the current item.
        Input::Submit | Input::Respond | Input::Play | Input::Comment => {
            let Some((key, item)) = session
                .position(content)
                .map(|position| (position.key.clone(), position.item))
            else {
                return Ok(Applied::Rejected);
            };
            match kind {
                Input::Respond => match responses(item.item(), input)? {
                    Some(values) => session.respond(content, at, &key, values).is_ok(),
                    None => false,
                },
                Input::Play => session
                    .play(content, at, &key, &interaction(input)?)
                    .is_ok(),
                Input::Comment => session.comment(content, at, &key, &text(input)?).is_ok(),
                _ => match end_attempt_interaction(input)? {
                    Some(interaction) => {
                        session.end_attempt(content, at, &key, &interaction).is_ok()
                    }
                    None => session.submit(content, at, &key).is_ok(),
                },
            }
        }
        Input::Navigate => session.navigate(content, at, target(input)?).is_ok(),
        Input::EndTestPart => session.end_test_part(content, at).is_ok(),
        Input::EndTest => session.end_test(content, at).is_ok(),
        Input::Suspend => session.suspend(content, at).is_ok(),
        Input::Resume => session.resume(content, at).is_ok(),
        Input::GrantTime => {
            let (scope, time) = granted(input)?;
            session.grant_time(content, at, &scope, time).is_ok()
        }
        Input::Terminate => session.terminate(content, at).is_ok(),
        Input::Restore => {
            // The protocol's restore follows a restart: the session is saved
            // and replaced by the one its saved form restores, every item
            // with it.
            let saved = session.save();
            match TestSession::restore(content, &saved, Restored::All) {
                Ok(restored) => {
                    *session = restored;
                    true
                }
                Err(error) => return Err(format!("the saved session does not restore: {error}")),
            }
        }
        Input::NoStage => {
            let section = input["section"]
                .as_str()
                .and_then(|section| section.parse::<Identifier>().ok())
                .ok_or_else(|| format!("{input} names no section"))?;
            session.no_stage(content, at, &section).is_ok()
        }
        Input::Stage => match stage(content, input)? {
            Some((section, items, outcomes)) => session
                .stage(content, at, &section, &items, outcomes)
                .is_ok(),
            None => false,
        },
        Input::ExternalScore => match external_score_in(content, input)? {
            Some(score) => session.score_externally(content, at, [score]).is_ok(),
            None => false,
        },
        Input::Reevaluate => {
            let key = named_item(input)?;
            let path = input["document"]
                .as_str()
                .ok_or_else(|| format!("{input} names no document"))?;
            let version = match session::version(path) {
                Ok(version) => version,
                Err(ContentError::Pending(reason)) => return Ok(Applied::Pending(reason)),
                Err(ContentError::Error(message)) => return Err(message),
            };
            let accepted = session.reevaluate(content, at, &key, &version).is_ok();
            // The session runs with the version from then on.
            if accepted {
                *content = content
                    .with_item_version(&key.reference, version)
                    .map_err(|error| chain(&error))?;
            }
            accepted
        }
    };
    Ok(accepted.into())
}

enumeration! {
    /// The inputs of the runtime fixture format, whose tokens are their
    /// `type`, as the fixtures' JSON Schema lists them.
    Input {
        Begin = "begin",
        Respond = "respond",
        Submit = "submit",
        Navigate = "navigate",
        EndTestPart = "endTestPart",
        EndTest = "endTest",
        Suspend = "suspend",
        Resume = "resume",
        GrantTime = "grantTime",
        Stage = "stage",
        NoStage = "noStage",
        Terminate = "terminate",
        Restore = "restore",
        ExternalScore = "externalScore",
        Play = "play",
        Comment = "comment",
        Reevaluate = "reevaluate",
    }
}

/// The response variable of the end-attempt interaction a submit input
/// ends the attempt through, if it names one.
fn end_attempt_interaction(input: &Json) -> Result<Option<Identifier>, String> {
    match &input["endAttemptInteraction"] {
        Json::Null => Ok(None),
        named => named
            .as_str()
            .and_then(|interaction| interaction.parse().ok())
            .map(Some)
            .ok_or_else(|| format!("{named} names no end-attempt interaction")),
    }
}

/// The response variable of the interaction a play input names.
fn interaction(input: &Json) -> Result<Identifier, String> {
    input["interaction"]
        .as_str()
        .and_then(|interaction| interaction.parse().ok())
        .ok_or_else(|| format!("{input} names no interaction"))
}

/// The section, the item references, and the outcome values of a stage
/// input.
type Stage = (Identifier, Vec<Identifier>, StageOutcomes);

/// What the stage input `input` to a session of `content` gives, or `None`
/// for a value that is not one of its outcome's declaration, which the
/// runtime would reject.
fn stage(content: &TestContent, input: &Json) -> Result<Option<Stage>, String> {
    let identifier = |value: &Json| {
        value
            .as_str()
            .and_then(|text| text.parse::<Identifier>().ok())
            .ok_or_else(|| format!("{value} is not an identifier"))
    };
    let section = identifier(&input["section"])?;
    let items = input["items"]
        .as_array()
        .ok_or("the stage has no items")?
        .iter()
        .map(identifier)
        .collect::<Result<Vec<_>, _>>()?;
    let test = content.test();
    let Some(of_test) = reported(&input["outcomes"], |outcome| {
        test.outcome_declaration(outcome)
    })?
    else {
        return Ok(None);
    };
    let mut outcomes = StageOutcomes {
        test: of_test,
        ..StageOutcomes::default()
    };
    for (item, given) in input["itemOutcomes"].as_object().into_iter().flatten() {
        let item = identifier(&Json::from(item.as_str()))?;
        let held = content.item(&item);
        let Some(of_item) = reported(given, |outcome| {
            held?
                .item()
                .outcome_declarations
                .iter()
                .find(|declaration| declaration.identifier == *outcome)
        })?
        else {
            return Ok(None);
        };
        outcomes.items.insert(item, of_item);
    }
    Ok(Some((section, items, outcomes)))
}

/// The outcome variables `given`, an object of values by identifier, each
/// read as `declaration` declares it, or as its own shape says; `None` for a
/// value that is not one of its declaration.
fn reported<'d>(
    given: &Json,
    declaration: impl Fn(&Identifier) -> Option<&'d OutcomeDeclaration>,
) -> Result<Option<BTreeMap<Identifier, VariableValue>>, String> {
    let mut outcomes = BTreeMap::new();
    for (name, value) in given.as_object().into_iter().flatten() {
        let outcome: Identifier = name
            .parse()
            .map_err(|_| format!("{name} is not an identifier"))?;
        let (cardinality, base_type) = declaration(&outcome).map_or_else(
            || shape(value),
            |declaration| (declaration.cardinality, declaration.base_type),
        );
        let Ok(value) = binding::from_json(value, cardinality, base_type) else {
            return Ok(None);
        };
        outcomes.insert(outcome, value);
    }
    Ok(Some(outcomes))
}

/// The cardinality and base type `value`, a value in the JSON binding, has
/// of itself, where no declaration states them: a `list`, which does not say
/// whether it is ordered, is read as a multiple one.
fn shape(value: &Json) -> (Cardinality, Option<BaseType>) {
    let (cardinality, held) = if let Some(list) = value.get("list") {
        (Cardinality::Multiple, list)
    } else if value.get("record").is_some() {
        return (Cardinality::Record, None);
    } else {
        (Cardinality::Single, &value["base"])
    };
    let base_type = held
        .as_object()
        .and_then(|held| held.keys().next())
        .and_then(|token| BaseType::from_token(token));
    (cardinality, base_type)
}

/// The timed unit a grantTime input names, and the time it grants.
fn granted(input: &Json) -> Result<(Identifier, Duration), String> {
    let scope = input["scope"]
        .as_str()
        .and_then(|scope| scope.parse().ok())
        .ok_or_else(|| format!("{input} names no timed unit"))?;
    let time = input["seconds"]
        .as_f64()
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .ok_or_else(|| format!("{input} grants no number of seconds"))?;
    Ok((scope, time))
}

/// The text of a comment input.
fn text(input: &Json) -> Result<String, String> {
    input["text"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{input} has no text"))
}

/// The move a navigate input names.
fn target(input: &Json) -> Result<Move, String> {
    Ok(match &input["target"] {
        Json::String(target) if target == "next" => Move::Next,
        Json::String(target) if target == "previous" => Move::Previous,
        target => Move::To(
            target["item"]
                .as_str()
                .and_then(|key| key.parse().ok())
                .ok_or_else(|| format!("{target} is not a navigation target"))?,
        ),
    })
}

/// The item an input names by its `item` member.
fn named_item(input: &Json) -> Result<ItemKey, String> {
    input["item"]
        .as_str()
        .and_then(|key| key.parse().ok())
        .ok_or_else(|| format!("{input} names no item"))
}

/// Decodes an external score input for the item it names, or without one for
/// the test, of `content`, or `None` when the test has no such item, and
/// where [`external_score`] gives none.
fn external_score_in(content: &TestContent, input: &Json) -> Result<Option<ExternalScore>, String> {
    let key = if input["item"].is_null() {
        None
    } else {
        Some(named_item(input)?)
    };
    let outcomes = match &key {
        Some(key) => content
            .item(&key.reference)
            .map(|item| &item.item().outcome_declarations),
        None => Some(&content.test().outcome_declarations),
    };
    let Some(outcomes) = outcomes else {
        return Ok(None);
    };
    let score = external_score(outcomes, input)?;
    Ok(score.map(|(outcome, value)| ExternalScore {
        key,
        outcome,
        value,
    }))
}

/// Decodes the outcome and value of an external score input for the item or
/// the test that declares `outcomes`, or `None` when the outcome is not one
/// of them or the value is not one of its type, which the implementation
/// rejects.
fn external_score(
    outcomes: &[OutcomeDeclaration],
    input: &Json,
) -> Result<Option<(Identifier, VariableValue)>, String> {
    let outcome: Identifier = input["outcome"]
        .as_str()
        .and_then(|outcome| outcome.parse().ok())
        .ok_or("externalScore has no outcome")?;
    let Some(declaration) = outcomes
        .iter()
        .find(|declaration| declaration.identifier == outcome)
    else {
        return Ok(None);
    };
    // A rejected input is answered without its reason, as `apply` states.
    Ok(binding::from_json(
        &input["value"],
        declaration.cardinality,
        declaration.base_type,
    )
    .ok()
    .map(|value| (outcome, value)))
}

/// Decodes the responses of a respond input for `item`, or `None` when one
/// names no response variable or does not bind a value of its type, which
/// the implementation rejects.
fn responses(
    item: &AssessmentItem,
    input: &Json,
) -> Result<Option<BTreeMap<Identifier, VariableValue>>, String> {
    let responses = input["responses"]
        .as_object()
        .ok_or("respond has no responses")?;
    let mut values = BTreeMap::new();
    for (name, value) in responses {
        let identifier: Identifier = name
            .parse()
            .map_err(|_| format!("{name} is not an identifier"))?;
        let Some(declaration) = item.response_declaration(&identifier) else {
            return Ok(None);
        };
        // A rejected input is answered without its reason, as `apply`
        // states. The adapter reads no file back, so it keeps no octets,
        // and names each file by its response and its position in the
        // response.
        let mut position = 0;
        let value = binding::from_json_with_files(
            value,
            declaration.cardinality,
            declaration.base_type,
            &mut |file| {
                let reference = format!("{identifier}/{position}");
                position += 1;
                let name = match file.get("name") {
                    Some(name) => Some(name.as_str()?.to_owned()),
                    None => None,
                };
                Some(File {
                    reference,
                    media_type: file.get("mime")?.as_str()?.parse().ok()?,
                    name,
                })
            },
        )
        .ok();
        let Some(value) = value else {
            return Ok(None);
        };
        values.insert(identifier, value);
    }
    Ok(Some(values))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::session::open_fixture;

    /// What became of `input` given at the start of the fixtures' day.
    fn applied(running: &mut OpenSession, input: &Json) -> Result<&'static str, String> {
        let at = Timestamp::from_unix_milliseconds(1_767_603_600_000);
        apply(running, input, at).map(|applied| match applied {
            Applied::Accepted => "accepted",
            Applied::Rejected => "rejected",
            Applied::Pending(_) => "pending",
        })
    }

    #[test]
    fn a_response_the_item_declares_no_variable_for_or_of_another_type_is_rejected() {
        let mut running =
            open_fixture("item", "choice/single-selection/item.xml").expect("the item opens");
        assert_eq!(
            applied(&mut running, &json!({ "type": "begin" })),
            Ok("accepted")
        );
        let respond = |responses: Json| json!({ "type": "respond", "responses": responses });
        for (responses, outcome) in [
            (
                json!({ "RESPONSE": { "base": { "identifier": "ChoiceA" } } }),
                "accepted",
            ),
            (
                json!({ "ANSWER": { "base": { "identifier": "ChoiceA" } } }),
                "rejected",
            ),
            (
                json!({ "RESPONSE": { "base": { "integer": 1 } } }),
                "rejected",
            ),
        ] {
            assert_eq!(
                applied(&mut running, &respond(responses.clone())),
                Ok(outcome),
                "{responses}"
            );
        }
        assert_eq!(
            applied(&mut running, &json!({ "type": "respond" })),
            Err("respond has no responses".to_owned())
        );
    }

    #[test]
    fn an_input_of_a_kind_the_runtime_does_not_apply_is_pending() {
        let mut item =
            open_fixture("item", "choice/single-selection/item.xml").expect("the item opens");
        assert_eq!(
            applied(
                &mut item,
                &json!({ "type": "comment", "text": "Mars is red." })
            ),
            Ok("pending")
        );
        assert_eq!(
            applied(&mut item, &json!({ "type": "endTest" })),
            Err(r#"the input {"type":"endTest"} does not apply to an item session"#.to_owned())
        );
        assert_eq!(
            applied(&mut item, &json!({ "type": "submitt" })),
            Err("submitt is no type of input of the protocol".to_owned())
        );
        let mut test =
            open_fixture("test", "submission/individual/test.xml").expect("the test opens");
        assert_eq!(
            applied(&mut test, &json!({ "type": "reevaluate", "item": "I1" })),
            Err(r#"{"item":"I1","type":"reevaluate"} names no document"#.to_owned())
        );
    }

    #[test]
    fn a_navigation_names_the_next_or_previous_item_or_an_item_by_its_reference() {
        let mut running =
            open_fixture("test", "submission/individual/test.xml").expect("the test opens");
        let navigate = |target: Json| json!({ "type": "navigate", "target": target });
        for (target, outcome) in [
            (json!("previous"), "rejected"),
            (json!({ "item": "I2" }), "accepted"),
            (json!("next"), "rejected"),
            (json!("previous"), "accepted"),
        ] {
            assert_eq!(
                applied(&mut running, &navigate(target.clone())),
                Ok(outcome),
                "{target}"
            );
        }
        assert_eq!(
            applied(&mut running, &navigate(json!({ "section": "S1" }))),
            Err(r#"{"section":"S1"} is not a navigation target"#.to_owned())
        );
    }
}
