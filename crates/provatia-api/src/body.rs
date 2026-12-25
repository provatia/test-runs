//! Request bodies: the media type a body is declared as, a body read within
//! its length and its time, and the rest of a refused one.

use std::pin::Pin;
use std::time::Duration;

use axum::body::{Body, Bytes, HttpBody};
use axum::http::{HeaderMap, header};

use crate::error::RequestError;

/// The maximum size of a JSON body or QTI document, in bytes: 2 MiB, far
/// above any QTI document or JSON body. Larger content arrives as a content
/// package.
pub const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

/// The maximum size of a content package an import takes, in bytes:
/// 128 MiB, room for one asset of the 100 MB a file may have and the
/// documents beside it. The kernel refuses a longer one, and so does the
/// assessment platform, which passes an import on to the kernel.
pub const MAX_PACKAGE_BYTES: usize = 128 * 1024 * 1024;

/// The media type of the body of every `PATCH` request: a JSON merge patch
/// (RFC 7396), whose members replace those of the resource and whose omitted
/// members leave the resource's as they are.
pub const MERGE_PATCH: &str = "application/merge-patch+json";

/// The longest the body of an upload or a package may take to arrive, its
/// storing included: 10 minutes, in which a candidate file of 20 MB arrives
/// in 3.6 minutes at the 750 kbit/s of the reference device of
/// `specs/player/performance`, and a package of 128 MiB at 1.8 Mbit/s.
/// Chosen, not measured; a slow client holds no more than this of an
/// instance's time and memory.
pub const MAX_BODY_READ_TIME: Duration = Duration::from_mins(10);

/// The longest a JSON body or a QTI document may take to arrive: 1 minute, in
/// which a body of [`MAX_DOCUMENT_BYTES`] arrives in 23 s at the 750 kbit/s
/// of the reference device of `specs/player/performance`. Chosen, not
/// measured; a client sending slowly holds no more than this of an instance's
/// time.
pub const MAX_DOCUMENT_READ_TIME: Duration = Duration::from_mins(1);

/// How long the rest of a refused body is waited for when none of it
/// arrives: 5 s, the default `lingering_timeout` of nginx, which reads the
/// rest of a body for the same reason (nginx documentation,
/// "`ngx_http_core_module`").
const MAX_SILENCE: Duration = Duration::from_secs(5);

/// Refuses a body that is not declared as `media_type`, saying `expected`.
///
/// # Errors
///
/// Refuses the body as [`RequestError::UnsupportedMediaType`].
///
/// # Examples
///
/// ```
/// use axum::http::HeaderMap;
///
/// let headers = HeaderMap::new();
/// assert!(provatia_api::require_media_type(&headers, "application/zip", "a zip archive").is_err());
/// ```
pub fn require_media_type(
    headers: &HeaderMap,
    media_type: &str,
    expected: &'static str,
) -> Result<(), RequestError> {
    if declared_media_type(headers)
        .is_some_and(|declared| declared.eq_ignore_ascii_case(media_type))
    {
        Ok(())
    } else {
        Err(RequestError::UnsupportedMediaType {
            expected,
            accept_patch: None,
        })
    }
}

/// The next chunk of the data of `body`, or `None` at its end. A body that
/// the client does not finish sending is refused.
///
/// # Errors
///
/// Refuses a body that cannot be read as [`RequestError::Unreadable`].
///
/// # Examples
///
/// ```
/// use axum::body::Body;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let mut body = Body::from("data");
/// let chunk = provatia_api::next_chunk(&mut body).await.unwrap().unwrap();
/// assert_eq!(&chunk[..], b"data");
/// assert!(provatia_api::next_chunk(&mut body).await.is_none());
/// # });
/// ```
pub async fn next_chunk(body: &mut Body) -> Option<Result<Bytes, RequestError>> {
    loop {
        let frame = std::future::poll_fn(|context| Pin::new(&mut *body).poll_frame(context)).await;
        match frame? {
            Ok(frame) => {
                // A trailer frame carries no data.
                if let Ok(data) = frame.into_data() {
                    return Some(Ok(data));
                }
            }
            Err(error) => return Some(Err(RequestError::Unreadable(error))),
        }
    }
}

/// The result of `reading`, which reads a body, or the refusal of a body not
/// received within `deadline`, which drops it.
///
/// # Errors
///
/// Returns the error of `reading`, or refuses a body too slow as
/// [`RequestError::Slow`].
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let read = provatia_api::received(Duration::from_secs(1), async { Ok::<_, provatia_api::RequestError>(7) });
/// assert_eq!(read.await.unwrap(), 7);
/// # });
/// ```
pub async fn received<T, E: From<RequestError>>(
    deadline: Duration,
    reading: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    tokio::time::timeout(deadline, reading)
        .await
        .unwrap_or_else(|_| Err(RequestError::Slow(deadline).into()))
}

/// The whole of `body`, a JSON body or a QTI document, as [`read_limited`]
/// reads it: at most `MAX_DOCUMENT_BYTES`, 2 MiB, received within
/// `MAX_DOCUMENT_READ_TIME`, 1 minute.
///
/// # Errors
///
/// Refuses what [`read_limited`] refuses.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let read = provatia_api::read_document(Body::from("<qti-assessment-item/>")).await;
/// assert_eq!(read.unwrap(), "<qti-assessment-item/>");
/// # });
/// ```
pub async fn read_document(body: Body) -> Result<Bytes, RequestError> {
    read_limited(body, MAX_DOCUMENT_BYTES, MAX_DOCUMENT_READ_TIME).await
}

/// The whole of `body`, of at most `max_bytes`, received within `deadline`.
/// What is left of one too long is read and dropped, up to twice
/// `max_bytes`, as [`discard_rest`] does, so that a client sending up to
/// twice the limit reads why it is refused.
///
/// # Errors
///
/// Refuses a body longer than `max_bytes` as [`RequestError::TooLarge`],
/// and one that cannot be read or arrives too slowly.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use axum::body::Body;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let minute = Duration::from_mins(1);
/// assert!(provatia_api::read_limited(Body::from("four"), 4, minute).await.is_ok());
/// assert!(provatia_api::read_limited(Body::from("five!"), 4, minute).await.is_err());
/// # });
/// ```
pub async fn read_limited(
    mut body: Body,
    max_bytes: usize,
    deadline: Duration,
) -> Result<Bytes, RequestError> {
    let read = received(deadline, collect(&mut body, max_bytes)).await;
    if let Err(refused) = &read
        && matches!(refused, RequestError::TooLarge)
    {
        discard_rest(&mut body, 2 * max_bytes).await;
    }
    read
}

/// The whole of `body`, refused before it is read when it declares more than
/// `max_bytes`, and otherwise once it runs past them, so that no more of it
/// is held.
async fn collect(body: &mut Body, max_bytes: usize) -> Result<Bytes, RequestError> {
    require_length(body, max_bytes)?;
    // The declared length at once, since a vector that grows as chunks come
    // may take twice what it holds.
    let declared = HttpBody::size_hint(body).lower();
    let mut read = Vec::with_capacity(usize::try_from(declared).unwrap_or_default());
    while let Some(chunk) = next_chunk(body).await {
        let chunk = chunk?;
        if read.len() + chunk.len() > max_bytes {
            return Err(RequestError::TooLarge);
        }
        read.extend_from_slice(&chunk);
    }
    Ok(Bytes::from(read))
}

/// The most of `body` that [`read_limited`] with `max_bytes` holds: the
/// length the body declares, `Content-Length`, where it is less than
/// `max_bytes`, and `max_bytes` otherwise.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
///
/// assert_eq!(provatia_api::held_length(&Body::from("four"), 1024), 4);
/// assert_eq!(provatia_api::held_length(&Body::from("four"), 2), 2);
/// ```
#[must_use]
pub fn held_length(body: &Body, max_bytes: usize) -> usize {
    HttpBody::size_hint(body)
        .exact()
        .and_then(|exact| usize::try_from(exact).ok())
        .map_or(max_bytes, |exact| exact.min(max_bytes))
}

/// Refuses `body` when the length its request declares, `Content-Length`,
/// is longer than `max_bytes`, before any of it is read.
///
/// # Errors
///
/// Refuses a body declared longer than `max_bytes` as
/// [`RequestError::TooLarge`].
///
/// # Examples
///
/// ```
/// use axum::body::Body;
///
/// assert!(provatia_api::require_length(&Body::from("four"), 4).is_ok());
/// assert!(provatia_api::require_length(&Body::from("four"), 3).is_err());
/// ```
pub fn require_length(body: &Body, max_bytes: usize) -> Result<(), RequestError> {
    let declared = HttpBody::size_hint(body).lower();
    if usize::try_from(declared).map_or(true, |declared| declared > max_bytes) {
        Err(RequestError::TooLarge)
    } else {
        Ok(())
    }
}

/// Reads and drops what is left of `body`, up to `max_bytes`, for an
/// endpoint that answers before it has read its body whole. A connection
/// closed with bytes unread can be reset by TCP, which may erase the answer
/// from the client's buffers before the client reads it (RFC 9112 §9.6), so
/// the answer waits until the client has sent the rest. A body longer than
/// `max_bytes`, one of which nothing arrives for `MAX_SILENCE`, 5 s, and one not
/// received within [`MAX_BODY_READ_TIME`] is left, and its connection closed.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let mut body = Body::from("rest");
/// provatia_api::discard_rest(&mut body, 1024).await;
/// assert!(provatia_api::next_chunk(&mut body).await.is_none());
/// # });
/// ```
pub async fn discard_rest(body: &mut Body, max_bytes: usize) {
    let reading = async {
        let mut read: usize = 0;
        while read <= max_bytes {
            match tokio::time::timeout(MAX_SILENCE, next_chunk(body)).await {
                Ok(Some(Ok(chunk))) => read += chunk.len(),
                // A body that cannot be read, has ended, or has stopped
                // arriving leaves nothing to wait for.
                Ok(Some(Err(_)) | None) | Err(_) => return,
            }
        }
    };
    // The answer is sent whether or not the rest came in time.
    let _ = tokio::time::timeout(MAX_BODY_READ_TIME, reading).await;
}

/// The media type the request's `Content-Type` declares, without its
/// parameters.
pub(crate) fn declared_media_type(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(str::trim)
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use futures_util::{StreamExt as _, stream};
    use tokio::time::Instant;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_rest_of_a_refused_body_that_stops_arriving_is_left() {
        let mut body = Body::from_stream(stream::pending::<Result<Bytes, Infallible>>());
        let began = Instant::now();
        discard_rest(&mut body, 1024).await;
        assert_eq!(began.elapsed(), MAX_SILENCE);
    }

    /// Half of a body, and then nothing.
    fn stopped() -> Body {
        let half = stream::iter([Ok::<_, Infallible>(Bytes::from_static(b"{ \"title\":"))]);
        Body::from_stream(half.chain(stream::pending()))
    }

    /// services/api-conventions#Body that stops arriving
    #[tokio::test(start_paused = true)]
    async fn a_document_that_stops_arriving_is_refused_after_a_minute() {
        let began = Instant::now();
        let refused = read_document(stopped()).await.expect_err("a refusal");
        assert_eq!(began.elapsed(), Duration::from_secs(60));
        assert_eq!(refused.to_string(), "the body was not received within 60 s");
    }

    /// services/api-conventions#Package that stops arriving
    #[tokio::test(start_paused = true)]
    async fn a_package_that_stops_arriving_is_refused_after_ten_minutes() {
        let began = Instant::now();
        let read = read_limited(stopped(), MAX_PACKAGE_BYTES, MAX_BODY_READ_TIME).await;
        assert!(matches!(read, Err(RequestError::Slow(_))), "{read:?}");
        assert_eq!(began.elapsed(), Duration::from_secs(600));
    }
}
