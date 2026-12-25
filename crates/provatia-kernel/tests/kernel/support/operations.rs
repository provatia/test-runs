//! The operations of the API, which the scope, isolation, and convention
//! tests each call: each with the kind of secret it takes, the scope an API
//! credential needs for it, its body, and whether it lists resources a page
//! at a time, as `specs/kernel/api-conventions`, `specs/kernel/access`
//! "Read scopes" and "Write scopes", and the specs of each resource give
//! them.

/// Every scope an API credential may carry.
pub(crate) const EVERY_SCOPE: [&str; 9] = [
    "content:read",
    "content:write",
    "deliveries:read",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
    "results:score",
    "events:read",
];

/// Every operation of the description, by its `operationId`.
pub(crate) const OPERATIONS: &[Operation] = &[
    operation("get_openapi_description", Kind::Open, Body::Empty, false),
    operation("get_asset", Kind::Open, Body::Empty, false),
    operation(
        "get_request_credential",
        Kind::Credential,
        Body::Empty,
        false,
    ),
    operation(
        "list_content",
        Kind::Management("content:read"),
        Body::Empty,
        true,
    ),
    operation(
        "list_content_references",
        Kind::Management("content:read"),
        Body::Empty,
        true,
    ),
    operation(
        "list_topics",
        Kind::Management("content:read"),
        Body::Empty,
        true,
    ),
    operation(
        "create_root",
        Kind::Management("content:write"),
        Body::Json,
        false,
    ),
    operation(
        "get_root_file",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "create_asset",
        Kind::Management("content:write"),
        Body::Binary(&["*/*"]),
        false,
    ),
    operation(
        "import_package",
        Kind::Management("content:write"),
        Body::Binary(&["application/zip"]),
        false,
    ),
    operation(
        "export_content",
        Kind::Management("content:read"),
        Body::Json,
        false,
    ),
    operation(
        "create_item",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_item",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "update_item",
        Kind::Management("content:write"),
        Body::MergePatch,
        false,
    ),
    operation(
        "delete_item",
        Kind::Management("content:write"),
        Body::Empty,
        false,
    ),
    operation(
        "create_item_version",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_item_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "describe_item_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "create_test",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_test",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "delete_test",
        Kind::Management("content:write"),
        Body::Empty,
        false,
    ),
    operation(
        "create_test_version",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_test_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "describe_test_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "create_section",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_section",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "delete_section",
        Kind::Management("content:write"),
        Body::Empty,
        false,
    ),
    operation(
        "create_section_version",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_section_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "describe_section_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "create_stimulus",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_stimulus",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "delete_stimulus",
        Kind::Management("content:write"),
        Body::Empty,
        false,
    ),
    operation(
        "create_stimulus_version",
        Kind::Management("content:write"),
        Body::Document,
        false,
    ),
    operation(
        "get_stimulus_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "describe_stimulus_version",
        Kind::Management("content:read"),
        Body::Empty,
        false,
    ),
    operation(
        "list_deliveries",
        Kind::Management("deliveries:read"),
        Body::Empty,
        true,
    ),
    operation(
        "create_delivery",
        Kind::Management("deliveries:write"),
        Body::Json,
        false,
    ),
    operation(
        "get_delivery",
        Kind::Management("deliveries:read"),
        Body::Empty,
        false,
    ),
    operation(
        "update_delivery",
        Kind::Management("deliveries:write"),
        Body::MergePatch,
        false,
    ),
    operation(
        "close_delivery",
        Kind::Management("deliveries:write"),
        Body::Empty,
        false,
    ),
    operation(
        "delete_delivery",
        Kind::Management("deliveries:write"),
        Body::Empty,
        false,
    ),
    operation(
        "rescore_delivery",
        Kind::Management("deliveries:write"),
        Body::Json,
        false,
    ),
    operation(
        "list_attempts",
        Kind::Management("attempts:read"),
        Body::Empty,
        true,
    ),
    operation(
        "start_attempt",
        Kind::Management("attempts:write"),
        Body::Json,
        false,
    ),
    operation(
        "get_attempt",
        Kind::Management("attempts:read"),
        Body::Empty,
        false,
    ),
    operation(
        "get_attempt_trail",
        Kind::Management("attempts:read"),
        Body::Empty,
        true,
    ),
    operation(
        "issue_candidate_session_token",
        Kind::Management("attempts:write"),
        Body::Json,
        false,
    ),
    operation(
        "revoke_candidate_session_tokens",
        Kind::Management("attempts:write"),
        Body::Empty,
        false,
    ),
    operation(
        "set_attempt_review_policy",
        Kind::Management("deliveries:write"),
        Body::Json,
        false,
    ),
    operation(
        "suspend_attempt",
        Kind::Management("attempts:write"),
        Body::Json,
        false,
    ),
    operation(
        "resume_attempt",
        Kind::Management("attempts:write"),
        Body::Empty,
        false,
    ),
    operation(
        "terminate_attempt",
        Kind::Management("attempts:write"),
        Body::Empty,
        false,
    ),
    operation(
        "grant_time",
        Kind::Management("attempts:write"),
        Body::Json,
        false,
    ),
    operation(
        "erase_candidate",
        Kind::Management("attempts:write"),
        Body::Json,
        false,
    ),
    operation(
        "get_result",
        Kind::Management("results:read"),
        Body::Empty,
        false,
    ),
    operation(
        "list_results",
        Kind::Management("results:read"),
        Body::Empty,
        true,
    ),
    operation(
        "get_result_revision",
        Kind::Management("results:read"),
        Body::Empty,
        false,
    ),
    operation(
        "get_result_item",
        Kind::Management("results:read"),
        Body::Empty,
        false,
    ),
    operation(
        "supply_external_scores",
        Kind::Management("results:score"),
        Body::Json,
        false,
    ),
    operation(
        "get_file",
        Kind::Management("results:read"),
        Body::Empty,
        false,
    ),
    operation(
        "list_events",
        Kind::Management("events:read"),
        Body::Empty,
        true,
    ),
    operation("get_candidate_session", Kind::Candidate, Body::Empty, false),
    operation("get_current_item", Kind::Candidate, Body::Empty, false),
    operation("save_responses", Kind::Candidate, Body::Json, false),
    operation("play_media", Kind::Candidate, Body::Json, false),
    operation("save_comment", Kind::Candidate, Body::Json, false),
    operation(
        "upload_file",
        Kind::Candidate,
        Body::Binary(&["*/*"]),
        false,
    ),
    operation("get_candidate_file", Kind::Candidate, Body::Empty, false),
    operation("move_candidate", Kind::Candidate, Body::Json, false),
    operation("submit_item", Kind::Candidate, Body::Json, false),
    operation("take_break", Kind::Candidate, Body::Json, false),
    operation("return_from_break", Kind::Candidate, Body::Json, false),
    operation("end_attempt", Kind::Candidate, Body::Empty, false),
    operation("get_attempt_review", Kind::Candidate, Body::Empty, false),
    operation("get_attempt_state", Kind::Candidate, Body::Empty, false),
    operation("create_tenant", Kind::Operator, Body::Json, false),
    operation("list_tenants", Kind::Operator, Body::Empty, true),
    operation("get_tenant", Kind::Operator, Body::Empty, false),
    operation("suspend_tenant", Kind::Operator, Body::Empty, false),
    operation("reinstate_tenant", Kind::Operator, Body::Empty, false),
    operation("get_tenant_usage", Kind::Operator, Body::Empty, false),
    operation("issue_credential", Kind::Operator, Body::Json, false),
    operation("list_credentials", Kind::Operator, Body::Empty, true),
    operation("get_credential", Kind::Operator, Body::Empty, false),
    operation("revoke_credential", Kind::Operator, Body::Empty, false),
];

/// An operation of the API.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operation {
    /// Its `operationId`.
    pub(crate) id: &'static str,
    pub(crate) kind: Kind,
    pub(crate) body: Body,
    /// Whether it lists resources a page at a time.
    pub(crate) list: bool,
}

/// The kind of an operation, by the secret it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An API credential with the scope given.
    Management(&'static str),
    /// An API credential, whatever its scopes.
    Credential,
    /// A candidate session token.
    Candidate,
    /// The operator credential.
    Operator,
    /// None: the asset route, which a grant in its path authorises, and the
    /// description itself.
    Open,
}

/// The body an operation takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// None.
    Empty,
    /// A JSON object, `application/json`.
    Json,
    /// A JSON merge patch, `application/merge-patch+json`.
    MergePatch,
    /// A QTI document, `application/xml`.
    Document,
    /// A content package or a file of the media types listed, whose limits
    /// are their own.
    Binary(&'static [&'static str]),
}

/// The operation `id`, of `kind`, taking `body`, and listing resources a
/// page at a time when `list` holds.
const fn operation(id: &'static str, kind: Kind, body: Body, list: bool) -> Operation {
    Operation {
        id,
        kind,
        body,
        list,
    }
}
