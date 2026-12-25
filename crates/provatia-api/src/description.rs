//! The description of an API, gathered from its handlers, with the
//! corrections it needs beyond what utoipa writes.

use axum::Router;
use utoipa::openapi::path::Operation;
use utoipa::openapi::request_body::RequestBody;
use utoipa::openapi::schema::{Schema, SchemaType, Type};
use utoipa::openapi::{OpenApi, RefOr, Required};
use utoipa_axum::router::OpenApiRouter;

/// The router of `endpoints`, and their description, corrected: a path that
/// ends in Axum's catch-all `{*path}` is written `{path}`, as OpenAPI writes
/// a parameter, whose own description says it may contain `/`; and a request
/// body an operation may omit is described by its schema alone.
///
/// utoipa writes the body of an `Option` as its schema or `null`, while a
/// body that is sent is never `null`: what an omitted body means is that
/// the request body is not required, which the description already says.
///
/// # Examples
///
/// ```
/// use utoipa_axum::router::OpenApiRouter;
/// use utoipa_axum::routes;
///
/// #[derive(utoipa::ToSchema)]
/// struct Close {
///     /// Why, when the client says.
///     reason: Option<String>,
/// }
///
/// #[utoipa::path(post, path = "/close/{*path}", request_body(content = Option<Close>, content_type = "application/json"), responses((status = 204)))]
/// async fn close() {}
///
/// let (_, description) = provatia_api::described::<()>(OpenApiRouter::new().routes(routes!(close)));
/// let description = description.to_json().unwrap();
/// assert!(description.contains(r#""/close/{path}""#));
/// assert!(description.contains(r##""schema":{"$ref":"#/components/schemas/Close"}"##));
/// ```
pub fn described<S>(endpoints: OpenApiRouter<S>) -> (Router<S>, OpenApi)
where
    S: Clone + Send + Sync + 'static,
{
    let (router, mut description) = endpoints.split_for_parts();
    description.paths.paths = std::mem::take(&mut description.paths.paths)
        .into_iter()
        .map(|(template, item)| (template.replace("{*", "{"), item))
        .collect();
    for Operation { request_body, .. } in operations_mut(&mut description) {
        if let Some(RefOr::T(body)) = request_body {
            describe_by_schema(body);
        }
    }
    (router, description)
}

/// Every operation of `description`.
pub fn operations_mut(description: &mut OpenApi) -> impl Iterator<Item = &mut Operation> {
    description.paths.paths.values_mut().flat_map(|item| {
        [
            &mut item.get,
            &mut item.put,
            &mut item.post,
            &mut item.delete,
            &mut item.options,
            &mut item.head,
            &mut item.patch,
            &mut item.trace,
        ]
        .into_iter()
        .flatten()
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
