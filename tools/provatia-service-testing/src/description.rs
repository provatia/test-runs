//! An OpenAPI 3.1 description that a test checks the responses of a
//! service against: a response's status and media type, or a range
//! including it, must be described for its operation, and its JSON body
//! must match the described schema, with no member the schema does not
//! name, the code of a problem must be one the response's description
//! names, and the response must carry each header field described for it,
//! and no other but those every answer may carry.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use jsonschema::Validator;
use reqwest::header::HeaderName;
use reqwest::{Method, StatusCode};
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::exchange::Exchange;

/// The media type of a problem details document, whose code the description
/// of its response names.
const PROBLEM_MEDIA_TYPE: &str = "application/problem+json";

/// A service's OpenAPI description, with the validators of the schemas a
/// test has checked a response against.
pub struct Description {
    document: Value,
    /// The validators of each schema, as written and with its objects
    /// closed, by its text: every operation refuses with the same one, and to
    /// compile it takes a test without optimisation a part of a second.
    validators: Mutex<HashMap<String, [Validator; 2]>>,
}

impl Description {
    /// The description `document`, an OpenAPI 3.1 document.
    #[must_use]
    pub fn new(document: Value) -> Self {
        Self {
            document,
            validators: Mutex::new(HashMap::new()),
        }
    }

    /// The document as given, from which a test reads the operations it
    /// calls.
    #[must_use]
    pub fn document(&self) -> &Value {
        &self.document
    }

    /// Whether `path` fills the parameters of a path template the
    /// description names.
    ///
    /// # Panics
    ///
    /// Panics if the description has no paths.
    #[must_use]
    pub fn fills_parameters(&self, path: &str) -> bool {
        self.templates()
            .any(|template| template.contains('{') && matches(template, path))
    }

    /// Fails unless the description describes the answer of `exchange`, with
    /// each header field it promises for the status. A path no endpoint has
    /// must be answered 404 with a `Problem`. A CORS preflight is exempt: by
    /// it a browser asks whether it may call an operation.
    ///
    /// # Panics
    ///
    /// Panics, failing the test, unless the response is described, or if
    /// the description has no paths or a schema that does not compile.
    pub fn check(&self, exchange: &Exchange<'_>) {
        let Exchange {
            method,
            path,
            status,
            body,
            ..
        } = *exchange;
        let content_type = exchange.content_type();
        if method == Method::OPTIONS {
            return;
        }
        let Some(template) = self.templates().find(|template| matches(template, path)) else {
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
            assert_eq!(content_type, PROBLEM_MEDIA_TYPE, "{method} {path}");
            let schema = json!({ "$ref": "#/components/schemas/Problem" });
            self.validate("not found", &schema, &json_of(body), path);
            return;
        };
        let operation = &self.document["paths"][template][method.as_str().to_ascii_lowercase()];
        assert!(
            operation.is_object(),
            "{method} {template} is not described"
        );
        let described = &operation["responses"][status.as_str()];
        assert!(
            described.is_object(),
            "{method} {template} does not describe the status {status}"
        );
        check_fields(exchange, template, &described["headers"]);
        if body.is_empty() {
            assert!(
                described["content"].is_null() || method == Method::HEAD,
                "{method} {template} {status} is described with a body and answered without one"
            );
            return;
        }
        let range = content_type
            .split_once('/')
            .map_or_else(String::new, |(kind, _)| format!("{kind}/*"));
        let Some(media) = [content_type, &range, "*/*"]
            .into_iter()
            .map(|key| &described["content"][key])
            .find(|media| media.is_object())
        else {
            panic!("{method} {template} {status} does not describe {content_type}");
        };
        if content_type.ends_with("json") {
            let key = format!("{method} {template} {status} {content_type}");
            let body = json_of(body);
            self.validate(&key, &media["schema"], &body, path);
            if let Some(code) = body["code"]
                .as_str()
                .filter(|_| content_type == PROBLEM_MEDIA_TYPE)
            {
                let described = described["description"].as_str().unwrap_or_default();
                assert!(
                    described.contains(&format!("`{code}`")),
                    "{method} {template} does not describe the code {code} of a {status}: \
                     {described}"
                );
            }
        }
    }

    /// Fails unless each JSON example of `page`, a page of the API's guide, is
    /// one of a schema the description names. An example behind a command is
    /// left out: it is what the command prints, which the run of the guide
    /// checks.
    ///
    /// # Panics
    ///
    /// Panics, failing the test, at the first example that is none, or if the
    /// description names no schemas or one that does not compile.
    pub fn check_examples(&self, page: &str) {
        let schemas = self.document["components"]["schemas"]
            .as_object()
            .expect("the description names schemas");
        let named: Vec<Value> = schemas
            .keys()
            .map(|name| json!({ "$ref": format!("#/components/schemas/{name}") }))
            .collect();
        let any = json!({ "anyOf": named });
        // Text and blocks take turns.
        let parts: Vec<&str> = page.split("```").collect();
        let printed = |block: usize| {
            block > 2 && parts[block - 1].trim().is_empty() && parts[block - 2].starts_with("sh\n")
        };
        for block in (1..parts.len()).step_by(2).filter(|block| !printed(*block)) {
            if let Some(example) = parts[block].strip_prefix("json\n") {
                self.validate("a schema", &any, &json_of(example.as_bytes()), "an example");
            }
        }
    }

    /// The path templates of the description.
    fn templates(&self) -> impl Iterator<Item = &str> {
        self.document["paths"]
            .as_object()
            .expect("the description has paths")
            .keys()
            .map(String::as_str)
    }

    /// Validates `instance` against `schema`, a schema of the description,
    /// as written, as a client's validator reads it, and with its objects
    /// closed, which refuses a member the description does not name.
    fn validate(&self, key: &str, schema: &Value, instance: &Value, path: &str) {
        let mut held = self
            .validators
            .lock()
            .expect("the validators are not poisoned");
        let validators = held.entry(schema.to_string()).or_insert_with(|| {
            let mut root = schema.clone();
            root["components"] = self.document["components"].clone();
            let compile = |schema: &Value| {
                // Formats are annotations unless asked for (JSON Schema
                // 2020-12 Validation, section 7.2). A service writes each
                // time in UTC.
                jsonschema::draft202012::options()
                    .should_validate_formats(true)
                    .with_format("date-time", |time| {
                        time.ends_with('Z') && OffsetDateTime::parse(time, &Rfc3339).is_ok()
                    })
                    .build(schema)
                    .expect("the described schema compiles")
            };
            let written = compile(&root);
            merge_compositions(&mut root, &self.document["components"]);
            close_objects(&mut root);
            [written, compile(&root)]
        });
        let errors: Vec<String> = validators
            .iter()
            .flat_map(|validator| validator.iter_errors(instance))
            .map(|error| error.to_string())
            .collect();
        // A failure under the lock would fail every later test of the process.
        drop(held);
        assert!(
            errors.is_empty(),
            "{key} for {path}: {errors:?} in {instance}"
        );
    }
}

/// The header fields that an answer to any request may carry, which no
/// operation describes: those of HTTP's own framing, of the services'
/// security, and of requests from other origins.
const GENERAL_FIELDS: [&str; 14] = [
    "access-control-allow-credentials",
    "access-control-allow-origin",
    "access-control-expose-headers",
    "cache-control",
    "connection",
    "content-length",
    "content-security-policy",
    "content-type",
    "date",
    "referrer-policy",
    "strict-transport-security",
    "transfer-encoding",
    "vary",
    "x-content-type-options",
];

/// Fails unless the answer of `exchange` to the operation at `template`
/// carries the header fields `described` holds, and no other but the
/// [`GENERAL_FIELDS`]. A description that begins with "With" or "For" says
/// in which case the answer carries its field.
fn check_fields(exchange: &Exchange<'_>, template: &str, described: &Value) {
    let Exchange { method, status, .. } = *exchange;
    let described: Vec<(HeaderName, &Value)> = described
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, field)| (name.parse().expect("a header field's name"), field))
        .collect();
    for (name, field) in &described {
        let text = field["description"].as_str().unwrap_or_default();
        let conditional = text.starts_with("With ") || text.starts_with("For ");
        assert!(
            conditional || exchange.headers.contains_key(name),
            "{method} {template} {status} is described with {name} and answered without it"
        );
    }
    for name in exchange.headers.keys() {
        assert!(
            GENERAL_FIELDS.contains(&name.as_str())
                || described.iter().any(|(described, _)| described == name),
            "{method} {template} {status} does not describe the header field {name}"
        );
    }
}

impl fmt::Debug for Description {
    /// Omits the document and the validators, which are long.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Description").finish_non_exhaustive()
    }
}

/// The JSON `body` holds.
fn json_of(body: &[u8]) -> Value {
    serde_json::from_slice(body).expect("the body is JSON")
}

/// Whether `path` matches the path template `template`. A parameter stands
/// for one segment, except a final `{path}`, which by the kernel's
/// convention takes the rest of the path, `/` included.
fn matches(template: &str, path: &str) -> bool {
    let (template, path): (Vec<&str>, Vec<&str>) =
        (template.split('/').collect(), path.split('/').collect());
    let parameter = |segment: &str| segment.starts_with('{') && segment.ends_with('}');
    let segments_match = |expected: &&str, actual: &&str| {
        expected == actual || (parameter(expected) && !actual.is_empty())
    };
    match template.split_last() {
        Some((&"{path}", leading)) => {
            path.len() > leading.len()
                && leading
                    .iter()
                    .zip(&path)
                    .all(|(expected, actual)| segments_match(expected, actual))
                && path[leading.len()..]
                    .iter()
                    .all(|segment| !segment.is_empty())
        }
        _ => {
            template.len() == path.len()
                && template
                    .iter()
                    .zip(&path)
                    .all(|(expected, actual)| segments_match(expected, actual))
        }
    }
}

/// Replaces, in `schema`, each `allOf` of object schemas, written in place
/// or named among `components`, by the one object schema they compose, or by
/// one for each alternative of a `oneOf` among them, so that closing it
/// forbids only the members none of them names.
fn merge_compositions(schema: &mut Value, components: &Value) {
    match schema {
        Value::Object(object) => {
            if let Some(Value::Array(parts)) = object.remove("allOf") {
                // The one schema composed so far, or each alternative of it,
                // where a part is a `oneOf`.
                let mut composed = vec![(Vec::new(), Map::new())];
                for part in &parts {
                    let alternatives = alternatives(part, components);
                    composed = composed
                        .iter()
                        .flat_map(|before| {
                            alternatives
                                .iter()
                                .map(|alternative| extended(before, alternative))
                        })
                        .collect();
                }
                let mut composed: Vec<Value> = composed
                    .into_iter()
                    .map(|(required, properties)| {
                        json!({ "type": "object", "required": required, "properties": properties })
                    })
                    .collect();
                if composed.len() == 1 {
                    let only = composed.remove(0);
                    object.extend(only.as_object().cloned().unwrap_or_default());
                } else {
                    object.insert("oneOf".to_owned(), Value::Array(composed));
                }
            }
            object
                .values_mut()
                .for_each(|value| merge_compositions(value, components));
        }
        Value::Array(array) => array
            .iter_mut()
            .for_each(|value| merge_compositions(value, components)),
        _ => {}
    }
}

/// The object schemas of which `schema`, written in place or named among
/// `components`, is one, their compositions merged: those of its `oneOf`, and
/// of an alternative that is a `oneOf` itself, or it alone.
fn alternatives(schema: &Value, components: &Value) -> Vec<Value> {
    let named = (schema["$ref"].as_str())
        .and_then(|reference| reference.strip_prefix("#/components/schemas/"));
    let mut schema = named
        .map_or(schema, |name| &components["schemas"][name])
        .clone();
    merge_compositions(&mut schema, components);
    match schema["oneOf"].as_array() {
        Some(parts) => (parts.iter())
            .flat_map(|part| alternatives(part, components))
            .collect(),
        None => vec![schema],
    }
}

/// The required members and the properties `before`, with those of `part`, an
/// object schema.
fn extended(
    (required, properties): &(Vec<Value>, Map<String, Value>),
    part: &Value,
) -> (Vec<Value>, Map<String, Value>) {
    let (mut required, mut properties) = (required.clone(), properties.clone());
    required.extend(part["required"].as_array().cloned().unwrap_or_default());
    properties.extend(part["properties"].as_object().cloned().unwrap_or_default());
    (required, properties)
}

/// Forbids, in every object schema of `schema`, members it does not name.
fn close_objects(schema: &mut Value) {
    match schema {
        Value::Object(object) => {
            if object.contains_key("properties") && !object.contains_key("additionalProperties") {
                object.insert("additionalProperties".to_owned(), Value::Bool(false));
            }
            object.values_mut().for_each(close_objects);
        }
        Value::Array(array) => array.iter_mut().for_each(close_objects),
        _ => {}
    }
}
