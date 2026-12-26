//! The JSON payloads of the CAT 1.0 REST binding that the kernel sends to a
//! CAT engine and reads from its answers (sections 5 and 6). An answer is
//! read leniently, as the implementation guide, section 6.2, requires: an
//! unrecognised member is ignored, and an optional member may be absent,
//! null, or empty.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::display::Base64Display;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_qti::{BaseType, Cardinality, Identifier, Single, VariableValue};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;
use serde_json::{Value, json};

/// The bytes of the longest identifier an engine may give a section or a
/// session, a chosen value: an identifier names, it holds no state, and a
/// UUID takes 36.
const MAX_ENGINE_IDENTIFIER_BYTES: usize = 256;

/// The Section Data of Create Section (section 5.2.1): the files an
/// adaptive section's selection names.
#[derive(Debug)]
pub(crate) struct SectionData {
    /// The engine's settings for the section.
    pub(crate) section_configuration: Vec<u8>,
    /// The items' QTI Usage Data, when the section names it.
    pub(crate) qti_usagedata: Option<Vec<u8>>,
    /// The items' QTI Metadata, the object of interpretation INT-068, when
    /// the section names it, as its file writes it: held as values, a file
    /// of 16 MiB takes up to 400 MB.
    pub(crate) qti_metadata: Option<Box<RawValue>>,
}

/// The most values of an answer that gives a stage, counted as those of a
/// request's body are: a stage of tens of items and outcome variables holds
/// hundreds. Outcome variables are read as values, of which 2,000 take at
/// most 1 MB, as the bytes of an answer do, while 1 MiB of them took 103
/// MB, and 64 calls run at once.
const MAX_STAGE_VALUES: usize = 2_000;

/// The identifier an engine gave a section or a session: an `NCName`, as
/// the binding's `LUID` is (section 5.2.2), of at most 256 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EngineIdentifier(String);

impl EngineIdentifier {
    /// The identifier `text` is, or `None` when it is no `NCName` or is
    /// longer than the kernel stores.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Self> {
        (text.len() <= MAX_ENGINE_IDENTIFIER_BYTES && text.parse::<Identifier>().is_ok())
            .then(|| Self(text.to_owned()))
    }

    /// The identifier's text.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A candidate session an engine created, with the first stage it answered.
#[derive(Debug, PartialEq)]
pub(crate) struct CreatedSession {
    /// The session's identifier on the engine.
    pub(crate) session: EngineIdentifier,
    /// The first stage.
    pub(crate) stage: Stage,
}

/// A stage an engine answered with (implementation guide, section 4.2).
#[derive(Debug, PartialEq)]
pub(crate) struct Stage {
    /// The identifiers of its items, in the order presented; none when the
    /// engine reports that the section has ended (interpretation INT-069).
    pub(crate) items: Vec<String>,
    /// The outcome variables of the engine's test result, each in the
    /// binding's JSON form (section 5.3.6).
    pub(crate) outcomes: Vec<Value>,
    /// The outcome variables of the engine's item results, in the same form,
    /// with the identifier of the item of each result.
    pub(crate) item_outcomes: Vec<(String, Vec<Value>)>,
    /// The session state the next Submit Results must carry, when the
    /// engine answered one.
    pub(crate) session_state: Option<String>,
}

impl Stage {
    /// The stage of the next items `next_items`, the engine's result
    /// `result`, and the session state `session_state` of an answer; a
    /// session state that is empty is none, as at session-end
    /// (implementation guide, section 4.2).
    fn of(
        next_items: Option<NextItems>,
        result: Option<AssessmentResultAnswer>,
        session_state: Option<String>,
    ) -> Self {
        let (test, items) = result.map_or((None, None), |result| {
            (result.test_result, result.item_result)
        });
        Self {
            items: next_items
                .and_then(|next| next.item_identifiers)
                .unwrap_or_default(),
            outcomes: test
                .and_then(|test| test.outcome_variables)
                .unwrap_or_default(),
            item_outcomes: items
                .unwrap_or_default()
                .into_iter()
                .filter_map(|item| Some((item.identifier, item.outcome_variables?)))
                .collect(),
            session_state: session_state.filter(|state| !state.is_empty()),
        }
    }
}

/// The Section Data of Create Section (section 5.2.1), each file but the
/// metadata in Base64 (implementation guide, section 4.1).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SectionPayload<'a> {
    section_configuration: InBase64<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    qti_usagedata: Option<InBase64<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    qti_metadata: Option<&'a RawValue>,
}

/// Bytes written in Base64 as they are serialized, so that no copy of them
/// is held beside the body.
#[derive(Debug)]
struct InBase64<'a>(&'a [u8]);

impl Serialize for InBase64<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&Base64Display::new(self.0, &BASE64))
    }
}

/// The Section Data `data` as Create Section sends it.
pub(super) fn section(data: &SectionData) -> SectionPayload<'_> {
    SectionPayload {
        section_configuration: InBase64(&data.section_configuration),
        qti_usagedata: data.qti_usagedata.as_deref().map(InBase64),
        qti_metadata: data.qti_metadata.as_deref(),
    }
}

/// The QTI Metadata a section's file `bytes` holds, which must be a JSON
/// object, as the file writes it.
pub(crate) fn metadata(bytes: Vec<u8>) -> Option<Box<RawValue>> {
    let text = String::from_utf8(bytes).ok()?;
    RawValue::from_string(text)
        .ok()
        .filter(|metadata| metadata.get().starts_with('{'))
}

/// The values of the outcome variables `outcomes` an engine reported, each
/// in the binding's JSON form (section 5.3.6), by identifier; `None` when
/// one is not in that form, or holds a value its base type does not write.
pub(crate) fn outcome_values(outcomes: &[Value]) -> Option<BTreeMap<Identifier, VariableValue>> {
    outcomes.iter().map(outcome_value).collect()
}

/// The Session of Create Session (section 5.2.4): the PNP document
/// `pnp_document`, in Base64, when there is one.
pub(super) fn session(pnp_document: Option<&str>) -> Value {
    match pnp_document {
        Some(document) => json!({ "personalNeedsAndPreferences": BASE64.encode(document) }),
        None => json!({}),
    }
}

/// The Results of Submit Results (section 5.2.7): the item results
/// `item_results`, an array of the binding's `ItemResult`, with the session
/// state `session_state` the engine last answered, when it answered one.
pub(super) fn results(item_results: &Value, session_state: Option<&str>) -> Value {
    let mut results = json!({ "assessmentResult": { "itemResult": item_results } });
    if let Some(state) = session_state {
        results["sessionState"] = json!(state);
    }
    results
}

/// The identifier of the section a Create Section answer `body` names, if
/// it names one.
pub(super) fn created_section(body: &[u8]) -> Option<EngineIdentifier> {
    let answer: CreatedSectionAnswer = serde_json::from_slice(body).ok()?;
    EngineIdentifier::parse(&answer.section_identifier)
}

/// The identifiers of the item pool a Get Section answer `body` lists, if
/// it is one.
pub(super) fn section_items(body: &[u8]) -> Option<Vec<String>> {
    let answer: SectionAnswer = serde_json::from_slice(body).ok()?;
    Some(
        answer
            .items
            .and_then(|items| items.item_identifiers)
            .unwrap_or_default(),
    )
}

/// The session and first stage a Create Session answer `body` gives, if it
/// is one.
pub(super) fn created_session(body: &[u8]) -> Option<CreatedSession> {
    if !provatia_api::json_within(body, MAX_STAGE_VALUES) {
        return None;
    }
    let answer: CreatedSessionAnswer = serde_json::from_slice(body).ok()?;
    Some(CreatedSession {
        session: EngineIdentifier::parse(&answer.session_identifier)?,
        stage: Stage::of(answer.next_items, None, answer.session_state),
    })
}

/// The identifier of the session a Create Session answer `body` names, if
/// it names one, whatever the rest of the answer holds: the engine created
/// that session, which the kernel then ends.
pub(super) fn session_identifier(body: &[u8]) -> Option<EngineIdentifier> {
    let answer: SessionIdentifierAnswer = serde_json::from_slice(body).ok()?;
    EngineIdentifier::parse(&answer.session_identifier)
}

/// The stage a Submit Results answer `body` gives, if it is one.
pub(super) fn next_stage(body: &[u8]) -> Option<Stage> {
    if !provatia_api::json_within(body, MAX_STAGE_VALUES) {
        return None;
    }
    let answer: NextStageAnswer = serde_json::from_slice(body).ok()?;
    Some(Stage::of(
        answer.next_items,
        answer.assessment_result,
        answer.session_state,
    ))
}

/// The answer of Create Section (section 6.2.1).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatedSectionAnswer {
    section_identifier: String,
}

/// The answer of Get Section (section 6.10.1), of which only the item pool
/// is read (interpretation INT-071).
#[derive(Deserialize)]
struct SectionAnswer {
    items: Option<NextItems>,
}

/// The answer of Create Session (section 6.4.1).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatedSessionAnswer {
    session_identifier: String,
    next_items: Option<NextItems>,
    session_state: Option<String>,
}

/// The member of an answer of Create Session (section 6.4.1) that names
/// the session.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionIdentifierAnswer {
    session_identifier: String,
}

/// The answer of Submit Results (section 6.12.1).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NextStageAnswer {
    next_items: Option<NextItems>,
    assessment_result: Option<AssessmentResultAnswer>,
    session_state: Option<String>,
}

/// An `ItemSet` or `NextItemSet` (sections 5.2.3 and 5.2.5); its
/// `stageLength` is a hint the kernel does not use.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NextItems {
    item_identifiers: Option<Vec<String>>,
}

/// The engine's `AssessmentResult` (section 5.2.8), of which the outcome
/// variables of its test result and its item results are read, by their own
/// identifiers: the kernel leaves out the mapping that the
/// `variable-identifier-ref` of a declaration "may also be used" for
/// (implementation guide, section 4.3.2).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssessmentResultAnswer {
    test_result: Option<TestResultAnswer>,
    item_result: Option<Vec<ItemResultAnswer>>,
}

/// An `ItemResult` (section 5.3.4).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemResultAnswer {
    identifier: String,
    outcome_variables: Option<Vec<Value>>,
}

/// A `TestResult` (section 5.3.12).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestResultAnswer {
    outcome_variables: Option<Vec<Value>>,
}

/// The identifier and value of `outcome`, an outcome variable in the
/// binding's JSON form: its `cardinality`, its `baseType` unless it is a
/// record, whose values each state their own and their `fieldIdentifier`,
/// or holds no value, which needs none to be read as NULL, and each value
/// as the text of a QTI value of its base type.
fn outcome_value(outcome: &Value) -> Option<(Identifier, VariableValue)> {
    let identifier: Identifier = outcome.get("identifier")?.as_str()?.parse().ok()?;
    let cardinality = Cardinality::from_token(outcome.get("cardinality")?.as_str()?)?;
    let base_type = outcome
        .get("baseType")
        .and_then(Value::as_str)
        .map(BaseType::from_token);
    let entries = match outcome.get("value") {
        None | Some(Value::Null) => Vec::new(),
        Some(values) => values.as_array()?.iter().collect(),
    };
    let single = |entry: &Value, base_type: BaseType| -> Option<Single> {
        let text = entry.get("value")?.as_str()?;
        Single::parse(base_type, text).ok()
    };
    let singles = || -> Option<Vec<Single>> {
        if entries.is_empty() {
            return Some(Vec::new());
        }
        let base_type = base_type??;
        entries
            .iter()
            .map(|entry| single(entry, base_type))
            .collect()
    };
    let value = match cardinality {
        Cardinality::Single => match <[Single; 1]>::try_from(singles()?) {
            Ok([single]) => VariableValue::Single(single),
            Err(singles) if singles.is_empty() => VariableValue::Null,
            Err(_) => return None,
        },
        Cardinality::Multiple => VariableValue::Multiple(singles()?),
        Cardinality::Ordered => VariableValue::Ordered(singles()?),
        Cardinality::Record => VariableValue::Record(
            entries
                .iter()
                .map(|entry| {
                    let field: Identifier = entry.get("fieldIdentifier")?.as_str()?.parse().ok()?;
                    let base_type = BaseType::from_token(entry.get("baseType")?.as_str()?)?;
                    Some((field, single(entry, base_type)?))
                })
                .collect::<Option<_>>()?,
        ),
    };
    Some((identifier, value.normalized()))
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn an_outcome_without_a_value_or_a_base_type_is_null() {
        let outcomes = [
            json!({ "identifier": "THETA", "cardinality": "single" }),
            json!({ "identifier": "SE", "cardinality": "single", "value": null }),
        ];
        assert_eq!(
            outcome_values(&outcomes),
            Some(BTreeMap::from([
                (Identifier::from_static("SE"), VariableValue::Null),
                (Identifier::from_static("THETA"), VariableValue::Null),
            ]))
        );
    }

    #[test]
    fn an_outcome_of_each_cardinality_is_read_in_its_base_type() {
        let outcomes = [
            json!({ "identifier": "THETA", "cardinality": "single", "baseType": "float",
                    "value": [{ "value": "0.5" }] }),
            json!({ "identifier": "SEEN", "cardinality": "multiple", "baseType": "identifier",
                    "value": [{ "value": "I1" }, { "value": "I2" }] }),
            json!({ "identifier": "ORDER", "cardinality": "ordered", "baseType": "integer",
                    "value": [{ "value": "2" }, { "value": "1" }] }),
            json!({ "identifier": "ESTIMATE", "cardinality": "record", "baseType": "string",
                    "value": [
                        { "fieldIdentifier": "theta", "baseType": "float", "value": "1.25" },
                        { "fieldIdentifier": "done", "baseType": "boolean", "value": "true" }
                    ] }),
        ];
        let identifier = |text: &'static str| Identifier::from_static(text);
        assert_eq!(
            outcome_values(&outcomes),
            Some(BTreeMap::from([
                (
                    identifier("THETA"),
                    VariableValue::Single(Single::Float(0.5))
                ),
                (
                    identifier("SEEN"),
                    VariableValue::Multiple(vec![
                        Single::Identifier(identifier("I1")),
                        Single::Identifier(identifier("I2")),
                    ])
                ),
                (
                    identifier("ORDER"),
                    VariableValue::Ordered(vec![Single::Integer(2), Single::Integer(1)])
                ),
                (
                    identifier("ESTIMATE"),
                    VariableValue::Record(vec![
                        (identifier("theta"), Single::Float(1.25)),
                        (identifier("done"), Single::Boolean(true)),
                    ])
                ),
            ]))
        );
    }

    #[test]
    fn an_outcome_not_in_the_binding_s_form_is_not_read() {
        let unread = [
            // A value its base type does not write.
            json!({ "identifier": "THETA", "cardinality": "single", "baseType": "float",
                    "value": [{ "value": "high" }] }),
            // Two values of a single one.
            json!({ "identifier": "THETA", "cardinality": "single", "baseType": "float",
                    "value": [{ "value": "0.5" }, { "value": "0.6" }] }),
            // Values with no base type.
            json!({ "identifier": "SEEN", "cardinality": "multiple",
                    "value": [{ "value": "I1" }] }),
            // A record's field with no base type of its own.
            json!({ "identifier": "ESTIMATE", "cardinality": "record", "baseType": "float",
                    "value": [{ "fieldIdentifier": "theta", "value": "1.25" }] }),
            json!({ "identifier": "THETA", "cardinality": "several" }),
            json!({ "identifier": "1THETA", "cardinality": "single" }),
        ];
        for outcome in unread {
            assert_eq!(
                outcome_values(std::slice::from_ref(&outcome)),
                None,
                "{outcome}"
            );
        }
    }

    #[test]
    fn an_engine_identifier_is_an_ncname_of_at_most_256_bytes() {
        let longest = "S".repeat(MAX_ENGINE_IDENTIFIER_BYTES);
        assert_eq!(
            EngineIdentifier::parse(&longest).map(|parsed| parsed.as_str().to_owned()),
            Some(longest.clone())
        );
        assert_eq!(EngineIdentifier::parse(&format!("{longest}S")), None);
        assert_eq!(EngineIdentifier::parse("1section"), None);
    }

    #[test]
    fn section_data_and_a_session_s_pnp_document_are_sent_in_base64() {
        let data = SectionData {
            section_configuration: b"config".to_vec(),
            qti_usagedata: Some(b"usage".to_vec()),
            qti_metadata: metadata(br#"{ "items": [] }"#.to_vec()),
        };
        assert_eq!(
            serde_json::to_value(section(&data)).expect("a section"),
            json!({
                "sectionConfiguration": "Y29uZmln",
                "qtiUsagedata": "dXNhZ2U=",
                "qtiMetadata": { "items": [] }
            })
        );
        assert_eq!(
            session(Some("<pnp/>")),
            json!({ "personalNeedsAndPreferences": "PHBucC8+" })
        );
        assert_eq!(session(None), json!({}));
        assert_eq!(
            results(&json!([]), Some("state")),
            json!({ "assessmentResult": { "itemResult": [] }, "sessionState": "state" })
        );
    }

    /// Section 6.2 of the implementation guide has a delivery engine ignore
    /// the members it does not recognise and take an optional one that is
    /// null, empty, or absent, and section 4.3.2 the variables of an engine
    /// that are no outcomes.
    #[test]
    fn an_answer_is_read_without_its_optional_members_and_with_members_unknown() {
        let nothing = Stage::of(None, None, None);
        for ended in [
            json!({}),
            json!({ "nextItems": null, "assessmentResult": null, "sessionState": null }),
            json!({
                "nextItems": { "itemIdentifiers": [], "stageLength": null },
                "assessmentResult": { "context": null, "testResult": null, "itemResult": [] },
                "sessionState": ""
            }),
        ] {
            let read = next_stage(ended.to_string().as_bytes());
            assert_eq!(read.as_ref(), Some(&nothing), "{ended}");
        }
        let outcome = json!({ "identifier": "THETA", "cardinality": "single", "scale": "logit" });
        let answer = json!({
            "nextItems": { "itemIdentifiers": ["I1"], "stageLength": 1, "reason": "information" },
            "assessmentResult": {
                "context": { "sourcedId": "C1" },
                "testResult": {
                    "identifier": "T",
                    "responseVariables": [{ "identifier": "RESPONSE" }],
                    "templateVariables": [{ "identifier": "A" }],
                    "outcomeVariables": [outcome]
                }
            },
            "estimate": { "error": 0.3 }
        });
        assert_eq!(
            next_stage(answer.to_string().as_bytes()),
            Some(Stage {
                items: vec!["I1".to_owned()],
                outcomes: vec![outcome],
                item_outcomes: Vec::new(),
                session_state: None,
            })
        );
    }

    /// kernel/adaptive-delivery#Stage of very many values
    #[test]
    fn a_stage_of_more_than_2_000_values_is_not_read() {
        let answer = |outcomes: usize| {
            let outcome = r#"{"identifier":"THETA","cardinality":"single"}"#;
            format!(
                r#"{{"sessionIdentifier":"S","assessmentResult":{{"testResult":{{"outcomeVariables":[{}]}}}}}}"#,
                vec![outcome; outcomes].join(",")
            )
        };
        // The answer, its identifier, two objects, and a list are five of the
        // values.
        assert_eq!(
            next_stage(answer(665).as_bytes()).map(|stage| stage.outcomes.len()),
            Some(665)
        );
        assert!(created_session(answer(665).as_bytes()).is_some());
        assert_eq!(next_stage(answer(1_000).as_bytes()), None);
        assert_eq!(created_session(answer(1_000).as_bytes()), None);
    }

    /// Values would sort the members and write the number anew.
    #[test]
    fn metadata_is_sent_as_its_file_writes_it() {
        let data = SectionData {
            section_configuration: Vec::new(),
            qti_usagedata: None,
            qti_metadata: metadata(br#" {"b": [], "a": 2.50} "#.to_vec()),
        };
        assert_eq!(
            serde_json::to_string(&section(&data)).expect("a section"),
            r#"{"sectionConfiguration":"","qtiMetadata":{"b": [], "a": 2.50}}"#
        );
        for refused in [&b"[]"[..], b"{", b"\xff"] {
            assert!(metadata(refused.to_vec()).is_none(), "{refused:?}");
        }
    }
}
