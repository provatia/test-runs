//! The refusal of a query that holds what its endpoint does not take: a
//! parameter that the API's description does not name for it, or a value that
//! holds U+0000.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::{MatchedPath, Query, Request};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::{InvalidField, RequestError};
use crate::null_characters;

/// The query parameters that the endpoints of an API take.
#[derive(Debug, Clone)]
pub struct TakenParameters {
    /// Their names, by the template of the endpoint's path, as Axum writes it,
    /// and by its method. An endpoint that is not here ignores what it does
    /// not take.
    names: Arc<HashMap<String, HashMap<Method, Vec<String>>>>,
    /// The characters of the longest name.
    longest: usize,
}

impl TakenParameters {
    /// Those of `names`, by the path and the method of each endpoint.
    pub(crate) fn new(names: HashMap<String, HashMap<Method, Vec<String>>>) -> Self {
        let each = names.values().flat_map(HashMap::values).flatten();
        Self {
            longest: each.map(String::len).max().unwrap_or_default(),
            names: Arc::new(names),
        }
    }

    /// Those of the endpoint that answers `method` at `path`; `None` for one
    /// that takes any query, and for a method that no endpoint takes. A `HEAD`
    /// is answered by what answers a `GET`.
    fn of(&self, path: &str, method: &Method) -> Option<&[String]> {
        let method = if method == Method::HEAD {
            &Method::GET
        } else {
            method
        };
        self.names.get(path)?.get(method).map(Vec::as_slice)
    }

    /// `name`, cut where it is longer than any that the API has: somebody may
    /// have typed a secret in its place, which no answer repeats.
    fn shown(&self, name: &str) -> String {
        match name.char_indices().nth(self.longest) {
            Some((end, _)) => format!("{}…", &name[..end]),
            None => name.to_owned(),
        }
    }

    /// What is wrong with each parameter `given` to the endpoint that answers
    /// `method` at `path`.
    fn faults(&self, path: &str, method: &Method, given: &[(String, String)]) -> Vec<InvalidField> {
        let taken = self.of(path, method);
        given
            .iter()
            .filter_map(|(name, value)| {
                let detail = if taken.is_some_and(|taken| !taken.contains(name)) {
                    "is not a parameter of this endpoint"
                } else if value.contains('\0') {
                    null_characters::DETAIL
                } else {
                    return None;
                };
                Some(InvalidField::new(self.shown(name), detail))
            })
            .collect()
    }
}

/// The middleware that refuses, with the service's error `E`, a request whose
/// query gives a parameter that its endpoint does not take, or a value that
/// holds U+0000, naming each such parameter. It stands within the router of
/// [`router_and_description`](crate::router_and_description), which says what
/// each endpoint takes.
pub async fn refuse_invalid_query<E>(
    Extension(taken): Extension<TakenParameters>,
    matched: MatchedPath,
    request: Request,
    next: Next,
) -> Response
where
    E: From<RequestError> + IntoResponse,
{
    // Every query is read as pairs of text, in which U+FFFD stands for what is
    // not UTF-8.
    let given = Query::<Vec<(String, String)>>::try_from_uri(request.uri());
    let invalid = given.map_or_else(
        |_| Vec::new(),
        |Query(given)| taken.faults(matched.as_str(), request.method(), &given),
    );
    if invalid.is_empty() {
        next.run(request).await
    } else {
        E::from(RequestError::Invalid(invalid)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::StatusCode;
    use axum::middleware;
    use tower::ServiceExt;
    use utoipa_axum::router::OpenApiRouter;
    use utoipa_axum::routes;

    use super::*;

    /// The parameters refused, whose names the answer holds.
    struct Refused(String);

    impl From<RequestError> for Refused {
        fn from(error: RequestError) -> Self {
            let RequestError::Invalid(invalid) = error else {
                panic!("a query is refused as invalid");
            };
            let named: Vec<String> = invalid.into_iter().map(|fault| fault.field).collect();
            Self(named.join(" "))
        }
    }

    impl IntoResponse for Refused {
        fn into_response(self) -> Response {
            (StatusCode::UNPROCESSABLE_ENTITY, self.0).into_response()
        }
    }

    #[utoipa::path(
        get,
        path = "/moons",
        params(("title" = String, Query), ("limit" = u8, Query)),
        responses()
    )]
    async fn list() {}

    #[utoipa::path(post, path = "/moons", responses())]
    async fn create() {}

    #[utoipa::path(get, path = "/files/{*path}", responses())]
    async fn file() {}

    /// The status of the answer to `method` at `path`, and its text.
    async fn answer(method: Method, path: &str) -> (StatusCode, String) {
        let endpoints = OpenApiRouter::new()
            .routes(routes!(list, create))
            .routes(routes!(file))
            .route_layer(middleware::from_fn(refuse_invalid_query::<Refused>));
        let (router, _) =
            crate::router_and_description(OpenApiRouter::new().nest("/v1", endpoints));
        let request = Request::builder().method(method).uri(path);
        let request = request.body(Body::empty()).expect("a request");
        let answer = router.oneshot(request).await.expect("an answer");
        let status = answer.status();
        let text = to_bytes(answer.into_body(), 1024).await.expect("a body");
        (status, String::from_utf8(text.into()).expect("a text"))
    }

    /// services/api-conventions#Misspelt filter
    /// services/api-conventions#File of content with a query
    #[tokio::test]
    async fn each_parameter_that_an_endpoint_does_not_take_is_named() {
        for (method, path, refused) in [
            (Method::GET, "/v1/moons", ""),
            (Method::GET, "/v1/moons?title=Mars&%6Cimit=5", ""),
            (
                Method::GET,
                "/v1/moons?titel=Mars&limit=5&%6Cimti=5",
                "titel limti",
            ),
            (Method::GET, "/v1/moons?pvk_0123456789", "pvk_0…"),
            (Method::GET, "/v1/moons?title", ""),
            (Method::GET, "/v1/moons?titel", "titel"),
            (Method::POST, "/v1/moons?title=Mars", "title"),
            (Method::GET, "/v1/files/fonts/icons.woff2?v=4.7", ""),
        ] {
            let status = if refused.is_empty() {
                StatusCode::OK
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            };
            assert_eq!(
                answer(method, path).await,
                (status, refused.to_owned()),
                "{path}"
            );
        }
        for (method, path, status) in [
            (Method::HEAD, "/v1/moons?title=Mars", StatusCode::OK),
            (
                Method::HEAD,
                "/v1/moons?titel=Mars",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                Method::PATCH,
                "/v1/moons?titel=Mars",
                StatusCode::METHOD_NOT_ALLOWED,
            ),
        ] {
            assert_eq!(
                answer(method.clone(), path).await.0,
                status,
                "{method} {path}"
            );
        }
    }

    /// services/api-conventions#Null character in a query
    #[tokio::test]
    async fn each_parameter_whose_value_holds_a_null_character_is_named() {
        for (path, refused) in [
            ("/v1/moons?title=Mars%00&limit=%00", "title limit"),
            ("/v1/moons?title=Mars&limit=%00", "limit"),
            ("/v1/files/fonts/icons.woff2?v=%00", "v"),
        ] {
            let (status, named) = answer(Method::GET, path).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
            assert_eq!(named, refused, "{path}");
        }
        let (status, _) = answer(Method::GET, "/v1/moons?title=Mars%2500").await;
        assert_eq!(status, StatusCode::OK);
    }
}
