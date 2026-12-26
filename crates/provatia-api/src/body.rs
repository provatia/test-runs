//! Request bodies: the media type a body is declared as, and a body read
//! within its length and its time.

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
/// members leave the resource's as they are, within an object too
/// ([`ObjectPatch`](crate::ObjectPatch)).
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

/// Refuses a body that is not declared as `media_type`, saying `expected`.
///
/// # Errors
///
/// Refuses the body as [`RequestError::UnsupportedMediaType`].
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
pub async fn read_document(body: Body) -> Result<Bytes, RequestError> {
    read_limited(body, MAX_DOCUMENT_BYTES, MAX_DOCUMENT_READ_TIME).await
}

/// The whole of `body`, of at most `max_bytes`, received within `deadline`.
///
/// # Errors
///
/// Refuses a body longer than `max_bytes` as [`RequestError::TooLarge`],
/// and one that cannot be read or arrives too slowly.
pub async fn read_limited(
    mut body: Body,
    max_bytes: usize,
    deadline: Duration,
) -> Result<Bytes, RequestError> {
    received(deadline, collect(&mut body, max_bytes)).await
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
pub fn require_length(body: &Body, max_bytes: usize) -> Result<(), RequestError> {
    let declared = HttpBody::size_hint(body).lower();
    if usize::try_from(declared).map_or(true, |declared| declared > max_bytes) {
        Err(RequestError::TooLarge)
    } else {
        Ok(())
    }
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

    use axum::http::HeaderValue;
    use futures_util::{StreamExt as _, stream};
    use tokio::time::Instant;

    use super::*;

    #[test]
    fn a_media_type_is_compared_whatever_its_case_and_parameters() {
        let required = |declared| {
            let declared = (header::CONTENT_TYPE, HeaderValue::from_static(declared));
            require_media_type(
                &HeaderMap::from_iter([declared]),
                "application/zip",
                "a ZIP",
            )
        };
        assert!(required("Application/ZIP; name=a.zip").is_ok());
        assert!(required("application/zipper").is_err());
    }

    #[tokio::test]
    async fn a_body_is_read_up_to_its_length_whether_or_not_it_states_one() {
        let in_chunks = |text: &'static [u8]| {
            let chunks = text.chunks(2).map(Bytes::from_static);
            Body::from_stream(stream::iter(chunks.map(Ok::<_, Infallible>)))
        };
        for (body, is_read) in [
            (Body::from("four"), true),
            (in_chunks(b"four"), true),
            (Body::from("five!"), false),
            (in_chunks(b"five!"), false),
        ] {
            let read = read_limited(body, 4, MAX_DOCUMENT_READ_TIME).await;
            assert_eq!(read.is_ok(), is_read, "{read:?}");
        }
    }

    #[tokio::test]
    async fn a_body_holds_what_it_states_or_the_most_it_may() {
        for (body, held) in [
            ("four".into(), 4),
            ("four".repeat(3).into(), 8),
            (stopped(), 8),
        ] {
            assert_eq!(held_length(&body, 8), held);
        }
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
