//! The problems of the API's operations, as its description lists them: an
//! operation states those that are its own, and [`describe_problems`] adds
//! the others.

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use provatia_api::operations_mut;
use provatia_api::responses::{challenged, described, unauthenticated};
use utoipa::IntoResponses;
use utoipa::openapi::path::Operation;
use utoipa::openapi::response::Response as DescribedResponse;
use utoipa::openapi::{OpenApi, RefOr};

/// The response of a kernel that does not answer, which an operation that
/// asks the kernel states.
pub(crate) struct KernelProblems;

impl IntoResponses for KernelProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([described(
            StatusCode::SERVICE_UNAVAILABLE,
            "The kernel did not answer, or failed: `kernel_unavailable`; or the database did not answer in time: \
             `temporarily_unavailable`; the request may be repeated",
        )])
    }
}

/// The response of a kernel that does not answer, and of other readings of
/// results that leave no turn ([`crate::results::turn`]).
pub(crate) struct ReadingProblems;

impl IntoResponses for ReadingProblems {
    fn responses() -> BTreeMap<String, RefOr<DescribedResponse>> {
        BTreeMap::from([described(
            StatusCode::SERVICE_UNAVAILABLE,
            "The kernel did not answer, or failed: `kernel_unavailable`; or the database did not answer in time, or \
             others leave no turn to read results: `temporarily_unavailable`; the request may be repeated",
        )])
    }
}

// What the 403 response of an operation states beside the scopes it needs.

/// No assignment covers the entry the path names.
pub(crate) const ENTRY_NOT_ASSIGNED: &str = "no assignment of the staff member covers the entry, in an examination with rooms: `not_assigned`";
/// No assignment covers the entry, or the room it is given.
pub(crate) const ENTRY_OR_ROOM_NOT_ASSIGNED: &str = "no assignment of the staff member covers the entry, in an examination with rooms, or the room that the request gives an entry without one: `not_assigned`";
/// No assignment covers an entry of the examination the path names.
pub(crate) const EXAMINATION_NOT_ASSIGNED: &str = "no assignment of the staff member covers one of its entries, in an examination with rooms: `not_assigned`";
/// The assignments do not cover the whole examination the path names.
pub(crate) const ROOMS_NOT_ASSIGNED: &str = "no assignment of the staff member covers every room, in an examination with rooms: `not_assigned`";
/// No assignment covers an entry of the candidate record the path names.
pub(crate) const RECORD_NOT_ASSIGNED: &str = "every entry of the record is in an examination with rooms, and no assignment of the staff member covers one: `not_assigned`";
/// The marker is not one of those chosen for the examination.
pub(crate) const NOT_CHOSEN: &str =
    "an administrator chose others to mark the examination: `not_assigned`";
/// The request is none of an administrator.
pub(crate) const NO_ADMINISTRATOR: &str = "the request is no staff session of a staff member who holds the administrator role: `administrator_required`";
/// The request is none of an administrator who confirmed who they are.
pub(crate) const NO_CONFIRMED_ADMINISTRATOR: &str = "the request is no staff session of a staff member who holds the administrator role: `administrator_required`; or its staff member did not confirm who they are within the last 10 minutes: `confirmation_required`";

/// Adds to each operation of `description` the problems that follow from the
/// secrets of its security requirements: 401, that it has none that is
/// valid, and 403, that the secret lacks a scope, that a request that
/// changes something comes from another origin, that a candidate's browser
/// is not the one the examination asks for, and, of one that asks the
/// kernel, that the organisation is suspended. Each that takes anything
/// reads the database, and so answers 500 and 503.
pub(crate) fn describe_problems(description: &mut OpenApi) {
    for (method, operation) in operations_mut(description) {
        let secrets = Secrets::of(operation);
        let takes_nothing = operation.security.is_none()
            && operation.parameters.is_none()
            && operation.request_body.is_none();
        let responses = &mut operation.responses.responses;
        if !takes_nothing {
            for (status, response) in [
                described(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "The assessment platform failed; the request may be repeated: `internal_error`",
                ),
                described(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "The database did not answer in time; the request may be repeated: `temporarily_unavailable`",
                ),
            ] {
                responses.entry(status).or_insert(response);
            }
        }
        let stated = |status: &str| match responses.get(status) {
            Some(RefOr::T(response)) => Some(response.description.as_str()),
            _ => None,
        };
        let asks_the_kernel =
            stated("503").is_some_and(|stated| stated.contains("`kernel_unavailable`"));
        let refused = secrets.refusals(stated("403"), &method, asks_the_kernel);
        let unauthenticated = secrets.unauthenticated(&refused);
        if !refused.is_empty() {
            responses.extend([described(StatusCode::FORBIDDEN, &refused)]);
        }
        if let Some((status, response)) = unauthenticated {
            responses.entry(status).or_insert(response);
        }
    }
}

/// The secrets an operation takes: the scopes that each alternative of its
/// security requirements asks of each.
struct Secrets(Vec<BTreeMap<String, Vec<String>>>);

impl Secrets {
    /// Those of `operation`.
    fn of(operation: &Operation) -> Self {
        let requirements =
            serde_json::to_value(operation.security.iter().flatten().collect::<Vec<_>>());
        Self(
            requirements
                .and_then(serde_json::from_value)
                .expect("a security requirement is an object of scopes by scheme"),
        )
    }

    /// The scopes each alternative asks of the secret `scheme`, for each
    /// alternative that takes it.
    fn scopes<'a>(&'a self, scheme: &'a str) -> impl Iterator<Item = &'a [String]> {
        self.0
            .iter()
            .filter_map(move |requirement| requirement.get(scheme).map(Vec::as_slice))
    }

    /// Whether the operation takes the secret `scheme`.
    fn take(&self, scheme: &str) -> bool {
        self.scopes(scheme).next().is_some()
    }

    /// The words of the 403 response of an operation that states `stated`
    /// for it, is requested by `method`, and asks the kernel where
    /// `asks_the_kernel` holds; none for one that refuses nobody so.
    fn refusals(&self, stated: Option<&str>, method: &Method, asks_the_kernel: bool) -> String {
        let mut refusals: Vec<String> = Vec::new();
        let states_scopes = stated.is_some_and(|stated| stated.contains("`missing_scope`"));
        let alternatives: Vec<String> = self
            .scopes("staff_session")
            .filter(|scopes| !scopes.is_empty())
            .map(|scopes| format!("`{}`", scopes.join("` or `")))
            .collect();
        if !alternatives.is_empty() && !states_scopes {
            let both = if alternatives.len() > 1 { "both " } else { "" };
            refusals.push(format!(
                "the staff session or the platform credential lacks {both}{}: `missing_scope`",
                alternatives.join(" and ")
            ));
        }
        refusals.extend(stated.map(str::to_owned));
        if self.take("entry_token") && stated.is_none() {
            refusals.push(
                "the examination is taken in Safe Exam Browser, and the request came from another browser while \
                 the entry waits or its attempt is open, which suspends the attempt: `safe_exam_browser_required`"
                    .to_owned(),
            );
        }
        if self.take("staff_session") && *method != Method::GET {
            refusals.push(
                "the request comes from another origin than the assessment platform's: `cross_origin_request`"
                    .to_owned(),
            );
        }
        if asks_the_kernel {
            refusals.push(
                "the operator has suspended the organisation: `organization_suspended`".to_owned(),
            );
        }
        let mut words = refusals.join("; or ");
        if let Some(first) = words.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        words
    }

    /// The 401 response of an operation whose 403 response says `refused`,
    /// where it takes a secret.
    fn unauthenticated(&self, refused: &str) -> Option<(String, RefOr<DescribedResponse>)> {
        let scoped = self
            .scopes("staff_session")
            .any(|scopes| !scopes.is_empty());
        if scoped || refused.contains("`administrator_required`") {
            Some(unauthenticated(
                "No staff session or platform credential, or one that ended, was revoked, or expired: \
                 `unauthenticated`",
            ))
        } else if self.take("staff_session") {
            Some(challenged(
                StatusCode::UNAUTHORIZED,
                "No staff session, or one that ended: `unauthenticated`",
                "The challenge `Cookie realm=\"staff_session\"`; no scheme is registered for a cookie",
            ))
        } else if self.take("sign_in_link") {
            Some(unauthenticated(
                "No sign-in link, or one that expired or was used up: `unauthenticated`",
            ))
        } else if self.take("entry_token") {
            Some(unauthenticated(
                "No entry token, or one that expired or was ended: `unauthenticated`",
            ))
        } else {
            None
        }
    }
}
