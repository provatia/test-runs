//! The memory that the members of a JSON body take, counted by the allocator
//! of this process, which therefore runs one test.

use axum::body::Body;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use peak_alloc::PeakAlloc;
use provatia_api::{Members, RequestError};

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

/// The most that the members of one body take, whatever its shape: 15,000
/// objects of one member, within the bound of its values, take 10 MB.
const LIMIT: usize = 12 * 1024 * 1024;

#[derive(Debug)]
struct Refused(RequestError);

impl From<RequestError> for Refused {
    fn from(error: RequestError) -> Self {
        Self(error)
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        StatusCode::BAD_REQUEST.into_response()
    }
}

#[tokio::test]
async fn the_members_of_a_body_of_any_shape_take_no_more_than_12_mib() {
    let list = |name: &str, entry: &str, count: usize| {
        format!(r#"{{"{name}":[{}]}}"#, vec![entry; count].join(","))
    };
    let long = "n".repeat(16 * 1024);
    for (shape, body) in [
        ("objects", list("a", r#"{"":0}"#, 14_998)),
        ("numbers", list("a", "0", 29_998)),
        ("text", format!(r#"{{"a":"{}"}}"#, "a".repeat(2_000_000))),
        // Each string is named by a pointer that holds the name of its list.
        ("strings holding U+0000", list(&long, r#""\u0000""#, 29_998)),
    ] {
        let request = Request::builder()
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("a request");
        let before = ALLOCATOR.current_usage();
        ALLOCATOR.reset_peak_usage();
        match Members::<Refused>::from_request(request, &()).await {
            Ok(members) => drop(members.fingerprint("create", &[])),
            Err(Refused(refused)) => drop(refused),
        }
        let peak = ALLOCATOR.peak_usage().saturating_sub(before);
        assert!((1..LIMIT).contains(&peak), "{shape}: {peak} bytes");
    }
}
