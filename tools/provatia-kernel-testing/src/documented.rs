//! The check that each request a service under test sent the kernel is to an
//! endpoint `docs/kernel-api/openapi.json` documents, with a query and a body
//! it describes, and with the service's API credential.

use reqwest::{Method, Url};
use serde_json::Value;

use crate::recording::Recorded;

/// Fails unless each of `requests` is to an endpoint
/// `docs/kernel-api/openapi.json` documents, with a query and a body it
/// describes, and carries `credential` as its bearer token.
///
/// # Panics
///
/// Panics at the first request that is not.
pub fn check_documented(requests: &[Recorded], credential: &str) {
    let description: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/kernel-api/openapi.json"
    )))
    .expect("the API description");
    let bearer = format!("Bearer {credential}");
    for request in requests {
        let operation = operation(&description, &request.method, &request.path)
            .unwrap_or_else(|| panic!("{request:?} is to no documented endpoint"));
        check_query(&description, operation, request);
        check_body(&description, operation, request);
        assert!(
            request.authorization.as_deref() == Some(bearer.as_str()),
            "{request:?} carries another credential than the service's"
        );
    }
}

/// The operation `docs/kernel-api/openapi.json` documents for `method` at
/// `path`, a parameter such as `{delivery}` standing for one segment.
fn operation<'a>(description: &'a Value, method: &Method, path: &str) -> Option<&'a Value> {
    let segments: Vec<&str> = path.split('/').collect();
    description["paths"]
        .as_object()
        .expect("the description's paths")
        .iter()
        .filter(|(template, _)| {
            let parts: Vec<&str> = template.split('/').collect();
            parts.len() == segments.len()
                && parts.iter().zip(&segments).all(|(part, segment)| {
                    (part.starts_with('{') && part.ends_with('}') && !segment.is_empty())
                        || part == segment
                })
        })
        .find_map(|(_, operations)| operations.get(method.as_str().to_lowercase()))
}

/// Fails unless `instance` is valid against `schema`, a schema of
/// `description` that may refer to its components.
fn validate(description: &Value, schema: &Value, instance: &Value, request: &Recorded) {
    let mut root = schema.clone();
    root["components"] = description["components"].clone();
    let validator = jsonschema::draft202012::new(&root).expect("the described schema compiles");
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "{request:?}: {errors:?} in {instance}");
}

/// Fails unless each query parameter of `request` is one `operation`
/// describes, with a value its schema allows. A query value is text, so it
/// is read as the type its schema names before it is validated.
fn check_query(description: &Value, operation: &Value, request: &Recorded) {
    let Some(query) = &request.query else {
        return;
    };
    let pairs = Url::parse(&format!("http://kernel.invalid/?{query}")).expect("a query");
    for (name, value) in pairs.query_pairs() {
        let parameter = operation["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|parameter| parameter["in"] == "query" && parameter["name"] == *name)
            .unwrap_or_else(|| panic!("{request:?} names the undescribed parameter {name}"));
        let schema = &parameter["schema"];
        let named = schema["$ref"]
            .as_str()
            .and_then(|reference| reference.strip_prefix("#/components/schemas/"))
            .map_or(schema, |component| {
                &description["components"]["schemas"][component]
            });
        let instance = match named["type"].as_str() {
            Some("integer" | "number" | "boolean") => serde_json::from_str(&value)
                .unwrap_or_else(|_| panic!("{request:?}: {name} is not a {}", named["type"])),
            _ => Value::String(value.into_owned()),
        };
        validate(description, schema, &instance, request);
    }
}

/// Fails unless the body of `request`, when it has one, is of a media type
/// `operation` describes, and, when that is JSON, a merge patch included, one
/// its schema allows. A member the schema does not name passes this check:
/// the kernel refuses it itself (the API guide's conventions), and the test
/// then fails on the service's request.
fn check_body(description: &Value, operation: &Value, request: &Recorded) {
    if request.body.is_empty() {
        return;
    }
    let media_type = request.media_type.as_deref().unwrap_or("application/json");
    let described = &operation["requestBody"]["content"][media_type];
    assert!(
        described.is_object(),
        "{} {} sends a body of {media_type}, which its operation does not describe",
        request.method,
        request.path
    );
    if media_type == "application/json" || media_type.ends_with("+json") {
        let body: Value = serde_json::from_slice(&request.body).expect("a JSON body");
        validate(description, &described["schema"], &body, request);
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Bytes;

    use super::*;

    #[test]
    #[should_panic(expected = "is not of type")]
    fn a_merge_patch_the_description_does_not_allow_fails_the_check() {
        check_documented(
            &[Recorded {
                method: Method::PATCH,
                path: "/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29".to_owned(),
                query: None,
                authorization: Some("Bearer pvk".to_owned()),
                media_type: Some("application/merge-patch+json".to_owned()),
                traceparent: None,
                body: Bytes::from_static(br#"{ "title": 7 }"#),
            }],
            "pvk",
        );
    }
}
