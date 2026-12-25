//! The endpoints of score reports: the public lookup of a report by its
//! number and the key set of an organisation, which need no token, and
//! the download of a report and of its PDF document by its candidate, with
//! an entry token.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use provatia_api::{Members, RequestError, from_path};
use provatia_kernel_client::AttemptId;
use provatia_service::transactions::Transaction;
use reqwest::Url;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::document::{self, DocumentRequest};
use super::keys::{self, KeySet};
use super::{Held, NUMBER_SYMBOLS};
use crate::admission::bearer::{Bearer, Presented};
use crate::api::problem::{ApiError, EntryTokenProblems, JsonProblems, Problem, ServiceProblems};
use crate::database::{directory_transaction, organization_transaction};
use crate::examinations::access_codes;
use crate::id::{EntryId, OrganizationId};
use crate::results::candidate::CandidateOutcome;
use crate::safe_exam_browser::Hashes;
use crate::state::{ApiState, PublicUrl};
use crate::turns::{TURN_WAIT, turn};

/// The most bytes a QR code holds in byte mode at the error correction
/// level M: 2,331, of version 40 (DENSO WAVE, "Information capacity and
/// versions of QR Code", read on 2026-12-19).
pub(crate) const MAX_QR_CODE_BYTES: usize = 2_331;

provatia_api::named_values! {
    /// Whether a report is issued.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReportState("a state of a score report", "Whether a score report is issued, or withdrawn since.") {
        /// It holds the values of a final released result.
        Issued = "issued",
        /// It is withdrawn: a value it held changed, its entry was
        /// withdrawn, or its candidate cancelled the result.
        Withdrawn = "withdrawn",
    }
}

provatia_api::named_values! {
    /// Why the result of an attempt has no report.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReportAbsence("a reason a result has no score report", "Why a released result has no score report.") {
        /// A report is issued once the result is final.
        Pending = "pending",
        /// An invigilator terminated the attempt, which has no report.
        Terminated = "terminated",
    }
}

/// A report of an entry, as its examination's results list it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ListedReport)]
pub(crate) struct ListedReport {
    /// Its number.
    number: String,
    /// Whether it is issued.
    state: ReportState,
    /// When it was issued.
    #[serde(with = "time::serde::rfc3339")]
    issued_at: OffsetDateTime,
    /// When it was withdrawn, if it was.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    withdrawn_at: Option<OffsetDateTime>,
}

/// The reports of each of `entries`, of the organisation `transaction` acts
/// for, in the order they were issued.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, Vec<ListedReport>>, sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let rows: Vec<(Uuid, String, OffsetDateTime, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT entry_id, report_number, issued_at, withdrawn_at FROM score_reports
         WHERE entry_id = ANY($1) ORDER BY issued_at, report_number",
    )
    .bind(&entries)
    .fetch_all(transaction)
    .await?;
    let mut listed: HashMap<EntryId, Vec<ListedReport>> = HashMap::new();
    for (entry, number, issued_at, withdrawn_at) in rows {
        listed
            .entry(EntryId::from(entry))
            .or_default()
            .push(ListedReport {
                number,
                state: if withdrawn_at.is_some() {
                    ReportState::Withdrawn
                } else {
                    ReportState::Issued
                },
                issued_at,
                withdrawn_at,
            });
    }
    Ok(listed)
}

/// The number of the issued report of each attempt of `entry` that has one.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_of_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<BTreeMap<AttemptId, String>, sqlx::Error> {
    let issued: Vec<(String, String)> = sqlx::query_as(
        "SELECT attempt_id, report_number FROM score_reports
         WHERE entry_id = $1 AND withdrawn_at IS NULL",
    )
    .bind(entry.uuid())
    .fetch_all(&mut *transaction)
    .await?;
    Ok(issued
        .into_iter()
        .map(|(attempt, number)| (AttemptId::from(attempt), number))
        .collect())
}

/// A report as anyone with its number reads it: while it is issued, the
/// values it holds but the candidate's reference; once withdrawn, when.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = LookedUpReport)]
pub(crate) struct LookedUp {
    /// Its number.
    number: String,
    /// Whether it is issued.
    state: ReportState,
    /// When it was withdrawn, once it is; a withdrawn report shows nothing
    /// else.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    withdrawn_at: Option<OffsetDateTime>,
    /// The organisation's name, while it is issued.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    organization_name: Option<String>,
    /// The examination's title, in the language staff write it in, while it
    /// is issued.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    examination_title: Option<String>,
    /// The candidate's name, while it is issued.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// The entry's number in its examination, while it is issued.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    entry_number: Option<i32>,
    /// When the attempt completed, while it is issued.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    completed_at: Option<OffsetDateTime>,
    /// The outcomes the candidate reads of the result, while it is issued.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    outcomes: Option<Vec<CandidateOutcome>>,
    /// When it was issued, while it is issued.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    issued_at: Option<OffsetDateTime>,
    /// When it was signed again, after the revocation of the key that first
    /// signed it, from which a QR code printed before verifies only on its
    /// lookup page.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    signed_again_at: Option<OffsetDateTime>,
}

/// The refusal of a number that names no report the request may read.
fn no_report() -> ApiError {
    ApiError::not_found("no report has this number")
}

/// A report's row: its organisation, entry, what it holds while issued, its
/// statement, and its times.
type ReportRow = (
    Uuid,
    Uuid,
    Option<sqlx::types::Json<Held>>,
    Option<String>,
    OffsetDateTime,
    Option<OffsetDateTime>,
    Option<OffsetDateTime>,
);

/// The report numbered `typed`, read as an access code is, of whichever
/// organisation.
async fn load(state: &ApiState, typed: &str) -> Result<(String, ReportRow), ApiError> {
    let number = access_codes::read_symbols(typed, NUMBER_SYMBOLS).ok_or_else(no_report)?;
    let mut directory = directory_transaction(state.pool()).await?;
    let organization: Option<Uuid> =
        sqlx::query_scalar("SELECT organization_id FROM score_reports WHERE report_number = $1")
            .bind(&number)
            .fetch_optional(&mut *directory)
            .await?;
    directory.commit().await?;
    let organization = OrganizationId::from(organization.ok_or_else(no_report)?);
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let row = report_row(&mut transaction, &number).await?;
    transaction.commit().await?;
    Ok((number, row.ok_or_else(no_report)?))
}

/// The row of the report numbered `number`, of the organisation
/// `transaction` acts for.
async fn report_row(
    transaction: &mut PgConnection,
    number: &str,
) -> Result<Option<ReportRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT organization_id, entry_id, held, statement, issued_at, signed_again_at, withdrawn_at
         FROM score_reports WHERE report_number = $1",
    )
    .bind(number)
    .fetch_optional(transaction)
    .await
}

#[utoipa::path(
    get,
    path = "/reports/{report_number}",
    operation_id = "look_up_score_report",
    tag = "candidate",
    summary = "Look up a score report",
    description = "The score report of a number, read without a sign-in or a token, the number read without \
                   regard to case, spaces, or hyphens: while it is issued, the organisation's name, the \
                   examination's title, the candidate's name, the entry number, when the attempt completed, the \
                   outcomes with their labels, values, and maxima, when it was issued, and when it was signed again \
                   after a revocation; once it is withdrawn, when, and nothing else. It holds no reference. A number \
                   of no report, or of one erased, is the same 404.",
    params(("report_number" = String, Path, description = "The report's number, of 16 symbols")),
    responses(
        (status = 200, description = "The report", body = LookedUp),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No report has the number: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
)]
pub(crate) async fn look_up(
    State(state): State<ApiState>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<LookedUp>, ApiError> {
    let (number, (_, _, held, _, issued_at, signed_again_at, withdrawn_at)) =
        load(&state, &number?.0).await?;
    Ok(Json(match held {
        Some(held) => {
            let held = held.0;
            LookedUp {
                number,
                state: ReportState::Issued,
                withdrawn_at: None,
                organization_name: Some(held.organization_name),
                examination_title: Some(held.examination_title),
                name: Some(held.name),
                entry_number: Some(held.entry_number),
                completed_at: Some(held.completed_at),
                outcomes: Some(held.outcomes),
                issued_at: Some(issued_at),
                signed_again_at,
            }
        }
        None => LookedUp {
            number,
            state: ReportState::Withdrawn,
            withdrawn_at,
            organization_name: None,
            examination_title: None,
            name: None,
            entry_number: None,
            completed_at: None,
            outcomes: None,
            issued_at: None,
            signed_again_at: None,
        },
    }))
}

#[utoipa::path(
    get,
    path = "/report-keys/{organization}",
    operation_id = "read_report_keys",
    tag = "candidate",
    summary = "Read the report keys of an organisation",
    description = "The public parts of an organisation's report keys, read without a sign-in or a token, as a \
                   JSON Web Key Set (RFC 7517) of Ed25519 keys (RFC 8037): its current key, a key a rotation \
                   stored that signs from a minute after it, and each earlier key, not revoked, that signed a \
                   report still issued. The signature of a report names its key by `kid`. An organisation that has \
                   issued no report has none.",
    params(("organization" = OrganizationId, Path, description = "The organisation")),
    responses(
        (status = 200, description = "The key set", body = KeySet),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No organisation has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
)]
pub(crate) async fn read_keys(
    State(state): State<ApiState>,
    organization: Result<Path<String>, PathRejection>,
) -> Result<Json<KeySet>, ApiError> {
    let unknown = || ApiError::not_found("no organisation has this identifier");
    let organization: OrganizationId = from_path(&organization?.0).map_err(|_| unknown())?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM organizations)")
        .fetch_one(&mut *transaction)
        .await?;
    if !exists {
        return Err(unknown());
    }
    let keys = keys::list(&mut transaction, OffsetDateTime::now_utc()).await?;
    transaction.commit().await?;
    Ok(Json(keys))
}

/// A report as its candidate downloads it, with what its document prints.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CandidateReport)]
pub(crate) struct CandidateReport {
    /// Its number.
    number: String,
    /// The organisation's name.
    organization_name: String,
    /// The examination's title, in the language staff write it in.
    examination_title: String,
    /// The candidate's name.
    name: String,
    /// The candidate's reference.
    reference: String,
    /// The entry's number in its examination.
    #[schema(minimum = 1, maximum = 999_999)]
    entry_number: i32,
    /// When the attempt completed.
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    /// The outcomes the candidate reads of the result.
    outcomes: Vec<CandidateOutcome>,
    /// When the report was issued.
    #[serde(with = "time::serde::rfc3339")]
    issued_at: OffsetDateTime,
    /// The address of its lookup page.
    page: String,
    /// What its QR code holds: the page's address with the signed statement
    /// in its fragment, or, where that is longer than a QR code holds, the
    /// page's address alone.
    qr_code: String,
    /// Whether the QR code holds the signed statement, which a reader then
    /// verifies without a connection; otherwise the report is verified on
    /// its page.
    statement_in_qr_code: bool,
    /// The address of the organisation's report keys.
    keys: String,
}

#[utoipa::path(
    get,
    path = "/entry/reports/{report_number}",
    operation_id = "download_score_report",
    tag = "candidate",
    summary = "Download a score report",
    description = "A score report issued for the entry, with what its document prints: the values the report holds, \
                   its reference included, the address of its lookup page, what its QR code holds, which is that \
                   address with the signed statement in its fragment, or the address alone where the two are longer \
                   than the 2,331 bytes a QR code holds at the error correction level M, and the address of the \
                   organisation's report keys. A number of a report of another entry, withdrawn, or of none, is the \
                   same 404.",
    params(("report_number" = String, Path, description = "The report's number")),
    responses(
        (status = 200, description = "The report", body = CandidateReport),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No issued report of the entry has the number: `not_found`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        ServiceProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn download(
    State(state): State<ApiState>,
    State(PublicUrl(public)): State<PublicUrl>,
    presented: Presented,
    hashes: Hashes,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<CandidateReport>, ApiError> {
    let (bearer, transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let issued = issued_to(transaction, &public, &bearer, &number?.0).await?;
    let held = issued.held;
    Ok(Json(CandidateReport {
        number: issued.number,
        organization_name: held.organization_name,
        examination_title: held.examination_title,
        name: held.name,
        reference: held.reference,
        entry_number: held.entry_number,
        completed_at: held.completed_at,
        outcomes: held.outcomes,
        issued_at: issued.issued_at,
        qr_code: issued.qr_code,
        page: issued.page,
        statement_in_qr_code: issued.statement_in_qr_code,
        keys: issued.keys,
    }))
}

#[utoipa::path(
    post,
    path = "/entry/reports/{report_number}/document",
    operation_id = "download_score_report_document",
    tag = "candidate",
    summary = "Download the PDF document of a score report",
    description = "The PDF document of a score report issued for the entry: one A4 page, tagged, in the language and \
                   the strings the request gives, holding the values the report holds, its reference included, its \
                   number, the dates the request gives as the browser's time zone writes them, its QR code, which \
                   holds what `GET /v1/entry/reports/{report_number}` names, the address of its lookup page, and that of the \
                   organisation's report keys. Its text is drawn in subsets of Noto Sans, Noto Sans JP, Noto Sans KR, \
                   and Noto Sans Arabic. A number of a report of another entry, withdrawn, or of none, is the same \
                   404.",
    params(("report_number" = String, Path, description = "The report's number")),
    request_body(content = DocumentRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "The document, as an attachment named by the report's number", body = Vec<u8>, content_type = "application/pdf", headers(
            ("Content-Disposition" = String, description = "`attachment`, with the file's name"),
        )),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No issued report of the entry has the number: `not_found`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "A member is missing or invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        ServiceProblems,
        (status = 503, description = "The database did not answer in time, or others leave no turn to write the document: `temporarily_unavailable`; the request may be repeated", body = Problem, content_type = "application/problem+json", headers(
            ("Retry-After" = u64, description = "The seconds after which to repeat the request"),
        )),
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn download_document(
    State(state): State<ApiState>,
    State(PublicUrl(public)): State<PublicUrl>,
    presented: Presented,
    hashes: Hashes,
    number: Result<Path<String>, PathRejection>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<impl IntoResponse, ApiError> {
    let (bearer, transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let members = members?;
    let number = number?.0;
    let request = DocumentRequest::read(members)?;
    let issued = issued_to(transaction, &public, &bearer, &number).await?;
    // A document takes a CPU for milliseconds and under a MiB, which the
    // turns bound however many ask at once.
    let turn = turn(&state.report_documents).await.ok_or_else(|| {
        ApiError::no_room(
            "too many report documents are being written; the request may be repeated",
            TURN_WAIT,
        )
    })?;
    let fonts = state.report_fonts.clone();
    let rendered = tokio::task::spawn_blocking(move || {
        // The turn ends with the work, also when the client is gone.
        let _turn = turn;
        let report = document::Report {
            number: &issued.number,
            held: &issued.held,
            page: &issued.page,
            keys: &issued.keys,
            qr_code: &issued.qr_code,
            statement_in_qr_code: issued.statement_in_qr_code,
        };
        let printed = request.printed(issued.held.completed_at, issued.issued_at);
        document::render(&fonts, &report, &printed).map(|pdf| (issued.number, pdf))
    })
    .await
    .map_err(RequestError::Interrupted)?;
    let (number, pdf) = rendered.map_err(|error| {
        ApiError::internal(
            "a score report's document was not written",
            [("error", json!(format!("{error:?}")))],
        )
    })?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{number}.pdf\""),
            ),
        ],
        pdf,
    ))
}

/// A report issued for the entry of `bearer`, with what its document
/// prints besides the values it holds.
struct Downloaded {
    number: String,
    held: Held,
    issued_at: OffsetDateTime,
    page: String,
    qr_code: String,
    statement_in_qr_code: bool,
    keys: String,
}

/// The report numbered `typed`, issued for the entry of `bearer`, read in
/// `transaction`, which ends, with the addresses of its page and its
/// organisation's keys under `public`.
async fn issued_to(
    mut transaction: Transaction,
    public: &Url,
    bearer: &Bearer,
    typed: &str,
) -> Result<Downloaded, ApiError> {
    let number = access_codes::read_symbols(typed, NUMBER_SYMBOLS).ok_or_else(no_report)?;
    let row = report_row(&mut transaction, &number).await?;
    transaction.commit().await?;
    let (_, entry, held, statement, issued_at, _, _) = row.ok_or_else(no_report)?;
    let (Some(held), Some(statement)) = (held, statement) else {
        return Err(no_report());
    };
    if EntryId::from(entry) != bearer.token.entry {
        return Err(no_report());
    }
    let organization = bearer.organization;
    let page = public
        .join(&format!("reports/{number}"))
        .expect("a report's path joins a base URL")
        .to_string();
    let (qr_code, statement_in_qr_code) = qr_code(&page, &statement);
    let keys = public
        .join(&format!("v1/report-keys/{organization}"))
        .expect("a key set's path joins a base URL")
        .to_string();
    Ok(Downloaded {
        number,
        held: held.0,
        issued_at,
        page,
        qr_code,
        statement_in_qr_code,
        keys,
    })
}

/// What the QR code of the report at `page`, signed by `statement`, holds:
/// the page's address with the statement after its `#` where a QR code
/// holds that at the level M, otherwise the address alone; and whether it
/// holds the statement (`specs/platform/score-reports` "Report whose
/// statement a QR code cannot hold").
fn qr_code(page: &str, statement: &str) -> (String, bool) {
    let signed = format!("{page}#{statement}");
    if signed.len() <= MAX_QR_CODE_BYTES {
        (signed, true)
    } else {
        (page.to_owned(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // platform/score-reports#Statement too long for a QR code
    #[test]
    fn a_statement_a_qr_code_cannot_hold_leaves_the_page_address_alone() {
        let page = "https://platform.example/reports/7K3M9QX2T4HW8RNC";
        let short = "e30.e30.c2ln";
        assert_eq!(qr_code(page, short), (format!("{page}#{short}"), true));
        let long = "e".repeat(2_400 - page.len() - 1);
        assert_eq!(format!("{page}#{long}").len(), 2_400);
        assert_eq!(qr_code(page, &long), (page.to_owned(), false));
        let fits = "e".repeat(MAX_QR_CODE_BYTES - page.len() - 1);
        assert!(qr_code(page, &fits).1);
    }
}
