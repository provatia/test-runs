# provatia-api

What the HTTP APIs of the kernel and of the assessment platform share, so that a client meets the same conditions, codes, and words in both: how a request is read and refused. What the binaries share as processes is in [`provatia-service`](../provatia-service/README.md). The LTI tool takes `Id` and `resource!` from it, for the identifiers it gives to learning platforms. It owns no table.

## Use

```rust
use axum::body::Body;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use provatia_api::{Id, Members, RequestError, member};
use serde_json::json;

provatia_api::resource!(Examination, "exm", "an examination", "ExaminationId");

/// A service's error, which answers a refusal with its own document.
#[derive(Debug)]
struct ServiceError(RequestError);

impl From<RequestError> for ServiceError {
    fn from(error: RequestError) -> Self {
        Self(error)
    }
}

impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let document = json!({ "code": "invalid_request", "detail": self.0.to_string() });
        provatia_api::problem_response(StatusCode::UNPROCESSABLE_ENTITY, document, None)
    }
}

# tokio::runtime::Runtime::new().unwrap().block_on(async {
let request = Request::builder()
    .header("content-type", "application/json")
    .body(Body::from(r#"{"examination": "cnd_00000000000000000000000000"}"#))
    .unwrap();
let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
let examination = members.required("examination", member::identifier::<Id<Examination>>);
let ServiceError(refused) = members.finish(examination).unwrap_err();
let RequestError::Invalid(errors) = refused else { unreachable!() };
assert_eq!(errors[0].field, "/examination");
assert_eq!(errors[0].detail, "expected the identifier of an examination, which begins with exm_");
# });
```

## Exports

| Export | Holds |
|---|---|
| `Members`, `MergePatch`, `member` | A JSON body or merge patch read member by member, so that each fault is named, and the readers of members |
| `ObjectPatch`, `merge_patch` | What a merge patch changes of an object within a resource, whose schema follows from the object's, and the merge itself |
| `EntityTag`, `Tagged`, `IfMatch` | A change made on the resource as it was read: the `ETag` of what a merge patch of it changes, and the `If-Match` a `PATCH` is refused without |
| `read_document`, `read_limited`, `next_chunk`, and what stands beside them | A body read within its length and its time |
| `parameter`, `PageQuery`, `Page`, `refuse_invalid_query`, `refuse_method` | Query parameters, cursor pagination, and the refusals of a parameter that an endpoint does not take and of a method that no endpoint takes |
| `Id`, `Resource`, `resource!`, `from_path` | Identifiers, `<prefix>_<base32>`, one of another type refused by its prefix; with the feature `sqlx`, a statement binds and reads one as a `uuid` |
| `named_values!` | An enumeration with the name of each value, whose comment describes it in the API description; with the feature `sqlx`, a statement binds and reads one by its name, and a stored name of none is an error that names the column and the name |
| `bearer_token`, `new_secret`, `secret_owner`, `secret_digest` | The secrets an API issues, `<owner>_<random>`, and the header that carries one |
| `idempotency_key`, `fingerprint`, `EventPosition`, `EventPositionKey` | What idempotency keys and event logs have in common |
| `text` | A text that a client gives, bounded in characters and without control characters |
| `RequestError`, `RequestCode`, `InvalidField`, `problem_response` | A refusal both APIs answer alike, and the problem details document |
| `safe_exam_browser` | The check of the hashes of Safe Exam Browser's keys that a request carries |
| `cors` | Cross-origin access |
| `router_and_description`, `describe_request_problems`, `responses`, `QtiValue` | The description of an API, and what it needs beyond `utoipa`, such as the problems that follow from what an operation takes, which no handler states, and the schema of a value in the JSON binding of QTI values |

## How it works

```mermaid
flowchart LR
  request["Request"] --> members["Members, read off the asynchronous workers"]
  members -- "each member read" --> value["The service's request type"]
  members -- "RequestError" --> service["The service's error,<br/>with the code of the same name"]
  service --> response["problem_response"]
```

`Members` and `MergePatch` are generic over the service's error, so a handler takes them as it takes any extractor and is refused with that error.

## Tests

`cargo test --package provatia-api`
