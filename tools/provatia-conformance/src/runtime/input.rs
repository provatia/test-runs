//! Applying the inputs of a fixture to the open session.

use std::collections::BTreeMap;
use std::mem;
use std::path::PathBuf;
use std::time::Duration;

use provatia_qti::Identifier;
use provatia_qti_runtime::{
    ExternalScore, ItemContent, ItemKey, ItemSession, Move, Restored, StageOutcomes, TestContent,
    TestSession, Timestamp,
};
use serde::Deserialize;
use serde_json::Value as Json;

use super::value::{Type, bound, bound_each};
use super::{OpenSession, Refusal, content};

/// Values in the JSON binding, by the identifiers of their variables.
type Values = BTreeMap<Identifier, Json>;

/// An input, by its `type`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Input {
    Begin,
    Respond {
        responses: Values,
    },
    Submit {
        end_attempt_interaction: Option<Identifier>,
    },
    Navigate {
        target: Target,
    },
    EndTestPart,
    EndTest,
    Terminate,
    Suspend,
    Resume,
    GrantTime {
        scope: Identifier,
        seconds: f64,
    },
    Stage {
        section: Identifier,
        items: Vec<Identifier>,
        #[serde(default)]
        outcomes: Values,
        #[serde(default)]
        item_outcomes: BTreeMap<Identifier, Values>,
    },
    NoStage {
        section: Identifier,
    },
    ExternalScore {
        item: Option<String>,
        outcome: Identifier,
        value: Json,
    },
    Reevaluate {
        item: Option<String>,
        document: PathBuf,
    },
    Comment {
        text: String,
    },
    Play {
        interaction: Identifier,
    },
    /// What [`apply`] does before every input.
    Restore,
}

/// Where a navigation leads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Target {
    Next,
    Previous,
    Item(String),
}

/// Applies `input`, given at `at`, to the open session, restored from what it
/// saves: a delivery system keeps a session saved between two inputs, so what
/// the saved form lacks fails the fixture that needs it.
///
/// # Errors
///
/// When the runtime rejects the input or does not run the version of an item
/// that it names, or when it does not read or is none for such a session.
pub fn apply(running: &mut OpenSession, input: &Json, at: Timestamp) -> Result<(), Refusal> {
    let input = super::read(input)?;
    match running {
        OpenSession::Item {
            content,
            delivered,
            session,
        } => {
            **session = ItemSession::restore(content, &session.save())
                .map_err(|error| error.to_string())?;
            to_item(content, delivered, session, input, at)
        }
        OpenSession::Test {
            content, session, ..
        } => {
            **session = TestSession::restore(content, &session.save(), Restored::All)
                .map_err(|error| error.to_string())?;
            to_test(content, session, input, at)
        }
    }
}

fn to_item(
    content: &mut ItemContent,
    delivered: &mut Option<Box<ItemContent>>,
    session: &mut ItemSession,
    input: Input,
    at: Timestamp,
) -> Result<(), Refusal> {
    let applied = match input {
        Input::Begin => session.begin(content, at),
        Input::Respond { responses } => {
            let responses = bound_each(responses, |variable| {
                session.variable_type(content, variable)
            })?;
            session.respond(content, responses)
        }
        Input::Submit {
            end_attempt_interaction: Some(interaction),
        } => session.end_attempt(content, at, &interaction),
        Input::Submit { .. } => session.submit(content, at),
        Input::Suspend => session.suspend(content, at),
        Input::Resume => session.resume(content, at),
        Input::Play { interaction } => session.play(content, &interaction),
        Input::ExternalScore {
            item: None,
            outcome,
            value,
        } => {
            let value = bound(&value, session.variable_type(content, &outcome))?;
            session.score_externally(content, &outcome, value)
        }
        Input::Reevaluate {
            item: None,
            document,
        } => {
            let version = content::item_content(&document)?;
            let shown = delivered.as_deref().unwrap_or(content);
            let applied = session.reevaluate(content, shown, &version);
            if applied.is_ok() {
                let before = mem::replace(content, version);
                delivered.get_or_insert_with(|| Box::new(before));
            }
            applied
        }
        Input::Restore => Ok(()),
        _ => return Err("the input is none for the session of an item".into()),
    };
    applied.map_err(|_| Refusal::Rejected)
}

fn to_test(
    content: &mut TestContent,
    session: &mut TestSession,
    input: Input,
    at: Timestamp,
) -> Result<(), Refusal> {
    let applied = match input {
        Input::Begin => session.begin(content, at),
        Input::Respond { responses } => {
            let key = current(content, session)?;
            let item = content
                .item(&key.reference)
                .zip(session.item_session(content, &key));
            let responses = bound_each(responses, |variable| {
                let (item, session) = item.as_ref()?;
                session.variable_type(item, variable)
            })?;
            session.respond(content, at, &key, responses)
        }
        Input::Submit {
            end_attempt_interaction,
        } => {
            let key = current(content, session)?;
            match end_attempt_interaction {
                Some(interaction) => session.end_attempt(content, at, &key, &interaction),
                None => session.submit(content, at, &key),
            }
        }
        Input::Play { interaction } => {
            let key = current(content, session)?;
            session.play(content, at, &key, &interaction)
        }
        Input::Comment { text } => {
            let key = current(content, session)?;
            session.comment(content, at, &key, &text)
        }
        Input::Navigate { target } => {
            let to = match target {
                Target::Next => Move::Next,
                Target::Previous => Move::Previous,
                Target::Item(item) => Move::To(key(&item)?),
            };
            session.navigate(content, at, to)
        }
        Input::EndTestPart => session.end_test_part(content, at),
        Input::EndTest => session.end_test(content, at),
        Input::Terminate => session.terminate(content, at),
        Input::Suspend => session.suspend(content, at),
        Input::Resume => session.resume(content, at),
        Input::GrantTime { scope, seconds } => {
            let time = Duration::try_from_secs_f64(seconds).map_err(|error| error.to_string())?;
            session.grant_time(content, at, &scope, time)
        }
        Input::Stage {
            section,
            items,
            outcomes,
            item_outcomes,
        } => {
            let outcomes = StageOutcomes {
                test: bound_each(outcomes, |variable| type_in_test(content, None, variable))?,
                items: item_outcomes
                    .into_iter()
                    .map(|(item, outcomes)| {
                        let declared = |variable: &_| type_in_test(content, Some(&item), variable);
                        let outcomes = bound_each(outcomes, declared)?;
                        Ok((item, outcomes))
                    })
                    .collect::<Result<_, Refusal>>()?,
            };
            session.stage(content, at, &section, &items, outcomes)
        }
        Input::NoStage { section } => session.no_stage(content, at, &section),
        Input::ExternalScore {
            item,
            outcome,
            value,
        } => {
            let key = item.as_deref().map(key).transpose()?;
            let item = key.as_ref().map(|key| &key.reference);
            let value = bound(&value, type_in_test(content, item, &outcome))?;
            let score = ExternalScore {
                key,
                outcome,
                value,
            };
            session.score_externally(content, at, [score])
        }
        Input::Reevaluate { item, document } => {
            let key = key(&item.ok_or("the input names no item")?)?;
            let version = content::item_content(&document)?;
            let applied = session.reevaluate(content, at, &key, &version);
            if applied.is_ok() {
                *content = content
                    .with_item_version(&key.reference, version)
                    .map_err(|error| error.to_string())?;
            }
            applied
        }
        Input::Restore => Ok(()),
    };
    applied.map_err(|_| Refusal::Rejected)
}

/// The item the candidate is at. An input to it is rejected where there is
/// none, as once the test has ended.
fn current(content: &TestContent, session: &TestSession) -> Result<ItemKey, Refusal> {
    let position = session.position(content).ok_or(Refusal::Rejected)?;
    Ok(position.key.clone())
}

fn key(item: &str) -> Result<ItemKey, Refusal> {
    item.parse()
        .map_err(|error| Refusal::Error(format!("{item}: {error}")))
}

/// The type of the outcome `outcome` of the item `item`, or of the test.
fn type_in_test(
    content: &TestContent,
    item: Option<&Identifier>,
    outcome: &Identifier,
) -> Option<Type> {
    let declaration = match item {
        Some(item) => content.item(item)?.item().outcome_declaration(outcome),
        None => content.test().outcome_declaration(outcome),
    }?;
    Some((declaration.cardinality, declaration.base_type))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_input_that_is_none_for_the_session_is_an_error_not_a_rejection() {
        let item = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../conformance/fixtures/runtime/choice/single-selection/item.xml"
        );
        let request = json!({
            "subject": { "item": item },
            "session": { "at": "2026-01-05T09:00:00Z", "seed": 1 },
        });
        let mut misspelt = request.clone();
        misspelt["session"]["partSchedules"] = json!([]);
        let opened = crate::open(&misspelt);
        assert!(matches!(opened, Err(Refusal::Error(_))), "{opened:?}");
        let (mut running, at) = crate::open(&request).expect("the item opens");
        for input in [
            json!({ "type": "endTest" }),
            json!({ "type": "submitted" }),
            json!({ "type": "respond" }),
            json!({ "type": "submit", "interaction": "HINT" }),
        ] {
            let applied = apply(&mut running, &input, at);
            assert!(
                matches!(applied, Err(Refusal::Error(_))),
                "{input}: {applied:?}"
            );
        }
    }
}
