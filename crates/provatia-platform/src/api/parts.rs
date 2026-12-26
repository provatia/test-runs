//! An answer that is sent as it is written, a part at a time.

use std::error::Error;

use axum::body::{Body, Bytes};
use futures_util::stream::{self, BoxStream};
use futures_util::{StreamExt, TryStreamExt};
use provatia_service::transactions::unless_server_gone;

use super::problem::ApiError;

/// The body that sends each of `parts` once it is written. The first is
/// written before the answer begins, so that what prevents it is answered with
/// its problem; a later failure ends the answer before its last chunk, which a
/// client reads as incomplete.
///
/// # Errors
///
/// Returns the failure of the first part.
pub(crate) async fn body_of<P: Into<Bytes> + Default + Send + 'static>(
    mut parts: BoxStream<'static, Result<P, ApiError>>,
) -> Result<Body, ApiError> {
    let first = parts.try_next().await?.unwrap_or_default();
    let first = stream::once(async { Ok::<_, Box<dyn Error + Send + Sync>>(first) });
    let rest = stream::unfold(Some(parts), async |parts| {
        let mut parts = parts?;
        match unless_server_gone(parts.try_next()).await {
            Ok(part) => part.map(|part| (Ok(part), Some(parts))),
            Err(_) => Some((Err("the answer ends before its last part".into()), None)),
        }
    });
    Ok(Body::from_stream(first.chain(rest)))
}
