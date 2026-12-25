//! The resources a request's path names, by their identifiers.

use std::str::FromStr;

use axum::extract::{FromRequestParts, Path};
use axum::http::request::Parts;
use provatia_api::{ResourceIdError, from_path};

use super::problem::ApiError;

/// The resource the path of a request names. A path that cannot be decoded
/// is refused with `malformed_request`, and an identifier of another type
/// with `not_found`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathId<T>(pub(crate) T);

impl<S, T> FromRequestParts<S> for PathId<T>
where
    S: Send + Sync,
    T: FromStr<Err = ResourceIdError>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let Path(id) = Path::<String>::from_request_parts(parts, state).await?;
        Ok(Self(from_path(&id)?))
    }
}

/// The resource the path of a request names, and the one it names within
/// it, each refused as [`PathId`] refuses one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathIds<T, U>(pub(crate) T, pub(crate) U);

impl<S, T, U> FromRequestParts<S> for PathIds<T, U>
where
    S: Send + Sync,
    T: FromStr<Err = ResourceIdError>,
    U: FromStr<Err = ResourceIdError>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let Path((outer, inner)) =
            Path::<(String, String)>::from_request_parts(parts, state).await?;
        Ok(Self(from_path(&outer)?, from_path(&inner)?))
    }
}
