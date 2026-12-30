#![doc = include_str!("../README.md")]

mod bearer;
mod body;
pub mod cors;
mod description;
mod error;
mod event_position;
mod idempotency;
mod identifier;
mod json_bounds;
pub mod member;
mod members;
mod merge_patch;
mod method;
mod named;
mod null_characters;
mod pagination;
pub mod parameter;
mod precondition;
mod problem;
mod qti_value;
mod query;
mod request_problems;
pub mod responses;
pub mod safe_exam_browser;
mod secret;
#[cfg(feature = "sqlx")]
mod stored;
pub mod text;

pub use bearer::bearer_token;
pub use body::{
    MAX_BODY_READ_TIME, MAX_DOCUMENT_BYTES, MAX_DOCUMENT_READ_TIME, MAX_PACKAGE_BYTES, MERGE_PATCH,
    held_length, next_chunk, read_document, read_limited, received, require_length,
    require_media_type,
};
pub use description::{operations_mut, router_and_description};
pub use error::{InvalidField, RequestCode, RequestError, from_path};
pub use event_position::{EVENT_LIFETIME, EventPosition, EventPositionKey};
pub use idempotency::{fingerprint, idempotency_key};
pub use identifier::{Id, Resource, ResourceIdError, base32_decode, written_identifier};
pub use json_bounds::{MAX_NESTING_LEVELS, MAX_VALUES, json_within};
pub use members::{Members, json_pointer};
pub use merge_patch::{MergePatch, ObjectPatch, merge_patch};
pub use method::refuse_method;
pub use named::UnknownNameError;
pub use pagination::{Page, PageQuery, PageRequest};
pub use precondition::{EntityTag, IfMatch, Tagged};
pub use problem::{
    BearerError, MAX_ERRORS_LISTED, ProblemHeader, UNAVAILABLE_RETRY_AFTER, capped, note_omitted,
    problem_response,
};
pub use qti_value::QtiValue;
pub use query::refuse_invalid_query;
pub use request_problems::describe_request_problems;
pub use secret::{new_secret, secret_digest, secret_owner};

/// The crates the macros of this crate expand to paths of, so that a crate
/// that calls them needs neither as a dependency of its own.
#[doc(hidden)]
pub mod __private {
    pub use serde;
    #[cfg(feature = "sqlx")]
    pub use sqlx;
    pub use utoipa;

    pub use crate::named::with_meanings;
    #[cfg(feature = "sqlx")]
    pub use crate::stored::decode_text;
}
