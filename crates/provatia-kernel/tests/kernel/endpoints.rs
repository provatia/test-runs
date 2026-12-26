//! Every endpoint the description lists, called against the conventions of
//! `specs/services/api-conventions`, and the members of the description.

use serde_json::Value;

use crate::support::endpoints::call_every_endpoint;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{Api, Installation, ObservedKernel};

/// services/api-conventions#Description lists every route
/// services/api-conventions#Unversioned path
/// services/api-conventions#Identifier of the wrong type
/// services/api-conventions#Oversized JSON body
/// services/api-conventions#JSON body nested too deep
/// services/api-conventions#JSON body of very many values
/// services/api-conventions#Null character in a query
/// services/api-conventions#Null character in a JSON body
/// services/api-conventions#Iterating to the end
/// services/api-conventions#Resource created during iteration
/// services/api-conventions#Limit too large
/// services/api-conventions#Same condition on two endpoints
/// services/api-conventions#Limit omitted
/// kernel/operations#Fresh installation
///
/// The router and the description are built from one list of handlers, so a
/// served route is described; here each described operation is served.
///
/// The kernel is a process beside a collector, so that its log and exports
/// are scanned, once it stops, for what the calls carried that they may not
/// hold.
#[tokio::test(flavor = "multi_thread")]
async fn every_endpoint_follows_the_api_conventions() {
    let mut kernel = ObservedKernel::start("PROVATIA_OTLP_ENDPOINT", &EVERY_SCOPE).await;
    call_every_endpoint(&kernel.client).await;
    kernel.stop().await;
}

/// services/api-conventions#Timestamp format
///
/// Every member a response or a request may hold is named in `snake_case`,
/// and every time is described as one, which the client of the tests checks
/// in each response to be an RFC 3339 string in UTC.
#[tokio::test]
async fn every_member_of_the_description_is_snake_case_and_every_time_rfc_3339() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let mut pending = vec![api.description().clone()];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(members) => {
                let object = members.get("type").and_then(Value::as_str) == Some("object");
                if let Some(Value::Object(properties)) =
                    members.get("properties").filter(|_| object)
                {
                    for (name, schema) in properties {
                        assert!(
                            name.bytes().all(|byte| byte.is_ascii_lowercase()
                                || byte.is_ascii_digit()
                                || byte == b'_'),
                            "{name} is snake_case"
                        );
                        if name.ends_with("_at") {
                            let format = schema["format"]
                                .as_str()
                                .or_else(|| schema["oneOf"][0]["format"].as_str());
                            assert_eq!(format, Some("date-time"), "{name}: {schema}");
                        }
                    }
                }
                pending.extend(members.into_values());
            }
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
}
