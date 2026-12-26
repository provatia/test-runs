//! The description of an API, gathered from its handlers, with the
//! corrections it needs beyond what utoipa writes.

use axum::http::{Method, StatusCode};
use axum::{Extension, Router};
use utoipa::openapi::path::{Operation, Parameter, ParameterIn, PathItem};
use utoipa::openapi::request_body::RequestBody;
use utoipa::openapi::schema::{Schema, SchemaType, Type};
use utoipa::openapi::{OpenApi, RefOr, Required};
use utoipa_axum::router::OpenApiRouter;

use crate::query::TakenParameters;
use crate::responses::described;

/// Why a body is refused with 408.
const BODY_STOPPED: &str = "Nothing of the body arrived for 1 minute, or, where the endpoint takes at \
    most 2 MiB, it was not whole within 1 minute; the request may be sent again: `request_timeout`";

/// The router of `endpoints`, which tells
/// [`refuse_invalid_query`](crate::refuse_invalid_query) the query parameters
/// that each takes, and their description, corrected: a path that
/// ends in Axum's catch-all `{*path}` is written `{path}`, as OpenAPI writes
/// a parameter, whose own description says it may contain `/`; a request body
/// an operation may omit is described by its schema alone; and an operation
/// that takes a body refuses one that stops arriving.
///
/// utoipa writes the body of an `Option` as its schema or `null`, while a
/// body that is sent is never `null`: what an omitted body means is that
/// the request body is not required, which the description already says.
pub fn router_and_description<S>(endpoints: OpenApiRouter<S>) -> (Router<S>, OpenApi)
where
    S: Clone + Send + Sync + 'static,
{
    let (router, mut description) = endpoints.split_for_parts();
    let router = router.layer(Extension(refuse_other_parameters(&mut description)));
    description.paths.paths = std::mem::take(&mut description.paths.paths)
        .into_iter()
        .map(|(template, item)| (template.replace("{*", "{"), item))
        .collect();
    for (_, operation) in operations_mut(&mut description) {
        if let Some(RefOr::T(body)) = &mut operation.request_body {
            describe_by_schema(body);
            let (status, refusal) = described(StatusCode::REQUEST_TIMEOUT, BODY_STOPPED);
            operation.responses.responses.insert(status, refusal);
        }
    }
    (router, description)
}

/// The query parameters each operation of `description` takes, to which the
/// refusal of any other is added where the operation states no invalid
/// request. An operation at a path that ends in the catch-all has neither: it
/// serves a file of content, to which another file, such as a stylesheet, may
/// refer with a query.
fn refuse_other_parameters(description: &mut OpenApi) -> TakenParameters {
    let paths = description.paths.paths.iter_mut();
    let taken = paths
        .filter(|(template, _)| !template.contains("{*"))
        .map(|(template, item)| {
            let operations = operations_at(item).map(|(method, operation)| {
                let words = if operation.request_body.is_some() {
                    "The query or the body is invalid: `invalid_request`"
                } else {
                    "The query holds a parameter that the endpoint does not take: `invalid_request`"
                };
                let (status, refusal) = described(StatusCode::UNPROCESSABLE_ENTITY, words);
                let stated = &mut operation.responses.responses;
                stated.entry(status).or_insert(refusal);
                let names = parameters(operation)
                    .filter(|parameter| parameter.parameter_in == ParameterIn::Query)
                    .map(|parameter| parameter.name.clone());
                (method, names.collect())
            });
            (template.clone(), operations.collect())
        });
    TakenParameters::new(taken.collect())
}

/// Every operation of `description`, with its method.
pub fn operations_mut(description: &mut OpenApi) -> impl Iterator<Item = (Method, &mut Operation)> {
    description.paths.paths.values_mut().flat_map(operations_at)
}

/// Every operation at the path of `item`, with its method.
fn operations_at(item: &mut PathItem) -> impl Iterator<Item = (Method, &mut Operation)> {
    [
        (Method::GET, &mut item.get),
        (Method::PUT, &mut item.put),
        (Method::POST, &mut item.post),
        (Method::DELETE, &mut item.delete),
        (Method::OPTIONS, &mut item.options),
        (Method::HEAD, &mut item.head),
        (Method::PATCH, &mut item.patch),
        (Method::TRACE, &mut item.trace),
    ]
    .into_iter()
    .filter_map(|(method, operation)| Some((method, operation.as_mut()?)))
}

/// The parameters of `operation`, which a derived description holds none of
/// by reference.
pub(crate) fn parameters(operation: &Operation) -> impl Iterator<Item = &Parameter> {
    let parameters = operation.parameters.iter().flatten();
    parameters.filter_map(|parameter| match parameter {
        RefOr::T(parameter) => Some(parameter),
        RefOr::Ref(_) => None,
    })
}

/// Replaces in `body`, when it is not required, each schema that is a
/// schema or `null`, as utoipa writes an `Option`, by that schema.
fn describe_by_schema(body: &mut RequestBody) {
    if matches!(body.required, Some(Required::True)) {
        return;
    }
    for content in body.content.values_mut() {
        let RefOr::T(content) = content else {
            continue;
        };
        let Some(RefOr::T(Schema::OneOf(one_of))) = &content.schema else {
            continue;
        };
        if let [schema, null] = one_of.items.as_slice()
            && is_null(null)
        {
            content.schema = Some(schema.clone());
        }
    }
}

/// Whether `schema` admits `null` alone.
fn is_null(schema: &RefOr<Schema>) -> bool {
    matches!(
        schema,
        RefOr::T(Schema::Object(object)) if object.schema_type == SchemaType::Type(Type::Null)
    )
}
