//! The results of the items of an adaptive section in the JSON form CAT
//! 1.0 prescribes for the `itemResult` of an assessment result (CAT 1.0
//! REST binding, section 5.3.4; implementation guide, sections 4.3.1 and
//! 4.3.3).

use std::collections::BTreeMap;

use provatia_qti::results::SessionStatus;
use provatia_qti::{Canonical, Identifier, VariableValue, Views};
use serde_json::{Map, Value as Json, json};

use super::{ItemKey, StageRequest, TestContent, TestSession};
use crate::item_session::{BuiltIn, ItemContent, ItemSession, ItemState};

impl TestSession {
    /// The results the stage request `request` reports to the CAT engine,
    /// as the `itemResult` array of an assessment result in the JSON form
    /// of CAT 1.0, one for each item it reports, in the order presented:
    /// its identifier; its `sequenceIndex` among the items its section
    /// presented, from 1; as its `datestamp`, the time its session last
    /// stopped interacting, which for an item skipped or ended by a time
    /// limit is when that happened, or else the time of the request; its
    /// `sessionStatus`; the built-in outcome variables `numAttempts`,
    /// `duration`, and `completionStatus`; and the candidate's comment, if
    /// any. An item the candidate responded to also reports its response and
    /// template variables, its declared outcome variables, and those the engine
    /// has set that it does not declare; one the candidate skipped, or gave
    /// no response before a time limit ended it, reports the status `initial`
    /// and the built-in variables alone (implementation guide, section 4.3.1,
    /// and interpretation INT-060).
    /// In a test part that submits its items simultaneously, the result is
    /// that of the item as if the part ended now, while its session stays
    /// open (section 2.4). `None` when a time to report is outside the years
    /// 0000 to 9999, which RFC 3339 writes.
    #[must_use]
    pub fn item_results(&self, content: &TestContent, request: &StageRequest) -> Option<Json> {
        let sequence: BTreeMap<ItemKey, usize> = self
            .items_of(content, &request.section)
            .into_iter()
            .enumerate()
            .map(|(index, key)| (key, index.saturating_add(1)))
            .collect();
        request
            .reported
            .iter()
            .filter_map(|key| {
                let (_, place) = content.place(&key.reference)?;
                let mut item = self.item_session(content, key)?;
                if content.simultaneous(&place.test_part) {
                    item.to_mut().close(&place.item, request.requested);
                }
                let datestamp = item
                    .stopped_interacting()
                    .unwrap_or(request.requested)
                    .to_rfc3339();
                Some(datestamp.map(|datestamp| {
                    ResultOf {
                        key,
                        content: &place.item,
                        item: &item,
                        sequence: sequence.get(key).copied().unwrap_or(0),
                        datestamp,
                    }
                    .json()
                }))
            })
            .collect()
    }
}

/// The result of one item of a stage request.
struct ResultOf<'r> {
    key: &'r ItemKey,
    content: &'r ItemContent,
    item: &'r ItemSession,
    /// Its place among the items its section presented, from 1.
    sequence: usize,
    /// When its result stands, in RFC 3339.
    datestamp: String,
}

impl ResultOf<'_> {
    /// The `itemResult`: an item the candidate gave no response reports the
    /// built-in outcome variables alone, with no response variable and no
    /// `SCORE` (implementation guide, section 4.3.1).
    fn json(&self) -> Json {
        let ResultOf {
            key, content, item, ..
        } = self;
        let mut result = Map::new();
        result.insert("identifier".to_owned(), json!(key.to_string()));
        result.insert("sequenceIndex".to_owned(), json!(self.sequence));
        result.insert("datestamp".to_owned(), json!(self.datestamp));
        let responded = item.responded(content);
        result.insert(
            "sessionStatus".to_owned(),
            json!(session_status(item, responded).token()),
        );
        if let Some(comment) = item.comment() {
            result.insert("candidateComment".to_owned(), json!(comment));
        }
        let orders: BTreeMap<&Identifier, &[Identifier]> = item.choice_orders().collect();
        let responses: Vec<Json> = content
            .response_identifiers()
            .filter_map(|identifier| {
                let mut variable = declared(content, item, identifier)?;
                if let Some(order) = orders.get(identifier) {
                    let order: Vec<&str> = order.iter().map(Identifier::as_str).collect();
                    variable.insert("choiceSequence".to_owned(), json!(order));
                }
                let correct = item.correct_response(content, identifier);
                if !correct.is_null() {
                    variable.insert(
                        "correctResponse".to_owned(),
                        json!({ "value": values(&correct) }),
                    );
                }
                let given = item.variable(identifier).unwrap_or(VariableValue::Null);
                variable.insert(
                    "candidateResponse".to_owned(),
                    json!({ "value": values(&given) }),
                );
                Some(Json::Object(variable))
            })
            .collect();
        let valued = |identifiers: Vec<&Identifier>| -> Vec<Json> {
            identifiers
                .into_iter()
                .filter_map(|identifier| {
                    let mut variable = declared(content, item, identifier)?;
                    let value = item.variable(identifier).unwrap_or(VariableValue::Null);
                    if !value.is_null() {
                        variable.insert("value".to_owned(), json!(values(&value)));
                    }
                    Some(Json::Object(variable))
                })
                .collect()
        };
        let built_ins = BuiltIn::ALL.iter().map(|built_in| built_in.identifier());
        if !responded {
            result.insert(
                "outcomeVariables".to_owned(),
                json!(valued(built_ins.collect())),
            );
            return Json::Object(result);
        }
        let templates = valued(content.template_identifiers().collect());
        let undeclared = item
            .engine_outcomes()
            .map(|(identifier, _)| identifier)
            .filter(|identifier| content.declared(identifier).is_none());
        let outcomes = valued(
            built_ins
                .chain(content.outcome_identifiers())
                .chain(undeclared)
                .collect(),
        );
        result.insert("responseVariables".to_owned(), json!(responses));
        if !templates.is_empty() {
            result.insert("templateVariables".to_owned(), json!(templates));
        }
        result.insert("outcomeVariables".to_owned(), json!(outcomes));
        Json::Object(result)
    }
}

/// The identifier, cardinality, base type, and views of the variable
/// `identifier` of `item`, a session of `content`, or `None` when it
/// declares none. The views declared for an outcome "must be copied to the
/// report" (CAT 1.0 information model, section 7.1.9.4).
fn declared(
    content: &ItemContent,
    item: &ItemSession,
    identifier: &Identifier,
) -> Option<Map<String, Json>> {
    let (cardinality, base_type) = item.variable_type(content, identifier)?;
    let mut variable = Map::new();
    variable.insert("identifier".to_owned(), json!(identifier.as_str()));
    variable.insert("cardinality".to_owned(), json!(cardinality.token()));
    if let Some(base_type) = base_type {
        variable.insert("baseType".to_owned(), json!(base_type.token()));
    }
    let views = content
        .outcome_declaration(identifier)
        .and_then(|declaration| declaration.view.as_ref());
    if let Some(Views(views)) = views.filter(|views| !views.0.is_empty()) {
        let views: Vec<&str> = views.iter().map(|view| view.token()).collect();
        variable.insert("view".to_owned(), json!(views));
    }
    Some(variable)
}

/// The CAT session status of `item`, which the candidate `responded` to or
/// not: `initial` before a response, as for an item skipped or ended by a
/// time limit with none, `final` once it has closed, and
/// `pendingSubmission` while it may still take a response.
fn session_status(item: &ItemSession, responded: bool) -> SessionStatus {
    if !responded {
        SessionStatus::Initial
    } else if item.state() == ItemState::Closed {
        SessionStatus::Final
    } else {
        SessionStatus::PendingSubmission
    }
}

/// `value` as a list of the binding's `VariableValue`: one entry for each
/// value of a container, and for each field of a record, with its field
/// identifier and base type; none for NULL.
fn values(value: &VariableValue) -> Vec<Json> {
    value
        .entries()
        .map(|(field, single)| match field {
            None => json!({ "value": single.canonical() }),
            Some(field) => json!({
                "fieldIdentifier": field.as_str(),
                "baseType": single.base_type().token(),
                "value": single.canonical(),
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use provatia_qti::{Pair, Single};

    use super::*;

    #[test]
    fn a_value_is_a_list_of_entries_with_the_field_and_base_type_of_a_record() {
        let identifier = |text: &'static str| Identifier::from_static(text);
        let cases = [
            (VariableValue::Null, json!([])),
            (
                VariableValue::Single(Single::Duration(60.0)),
                json!([{ "value": "60" }]),
            ),
            (
                VariableValue::Ordered(vec![
                    Single::Identifier(identifier("B")),
                    Single::Identifier(identifier("A")),
                ]),
                json!([{ "value": "B" }, { "value": "A" }]),
            ),
            (
                VariableValue::Single(Single::Pair(Pair {
                    first: identifier("A"),
                    second: identifier("B"),
                })),
                json!([{ "value": "A B" }]),
            ),
            (
                VariableValue::Record(vec![(identifier("floatValue"), Single::Float(2.5))]),
                json!([{ "fieldIdentifier": "floatValue", "baseType": "float", "value": "2.5" }]),
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(Json::from(values(&value)), expected, "{value:?}");
        }
    }
}
