//! The endpoints of score reports that need no token, the public lookup of
//! a report by its number and the key set of an organisation, and what the
//! results of an examination list of its reports.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::from_path;
use provatia_kernel_client::AttemptId;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::keys::{self, KeySet};
use super::{Held, NUMBER_SYMBOLS, Replaced, replaced};
use crate::api::problem::ApiError;
use crate::database::{directory_transaction, organization_transaction};
use crate::examinations::access_codes;
use crate::id::{EntryId, OrganizationId};
use crate::results::candidate::CandidateOutcome;
use crate::state::ApiState;

provatia_api::named_values! {
    /// Whether a report is issued.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ReportState("a state of a score report", "Whether a score report is issued, or withdrawn since.") {
        /// It holds the values of a final released result.
        Issued = "issued",
        /// It is withdrawn: its entry was withdrawn, its result is final no
        /// more, or a value it held changed, for which another is issued under
        /// a number of its own while the examination issues reports.
        Withdrawn = "withdrawn",
    }
}

provatia_api::named_values! {
    /// Why the result of an attempt has no report.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ReportAbsence("a reason a result has no score report", "Why a released result has no score report.") {
        /// A report is issued within a minute of the result being final.
        Pending = "pending",
        /// The attempt was terminated, and has no report.
        Terminated = "terminated",
        /// The result has none of the scores its candidate reads.
        NoScore = "no_score",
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
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, Vec<ListedReport>>, sqlx::Error> {
    let rows: Vec<(EntryId, String, OffsetDateTime, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT entry_id, report_number, issued_at, withdrawn_at FROM score_reports
         WHERE entry_id = ANY($1) ORDER BY issued_at, report_number",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    let mut listed: HashMap<EntryId, Vec<ListedReport>> = HashMap::new();
    for (entry, number, issued_at, withdrawn_at) in rows {
        listed.entry(entry).or_default().push(ListedReport {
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

/// The issued report of an attempt.
#[derive(Debug, Clone)]
pub(crate) struct IssuedReport {
    /// Its number.
    pub(crate) number: String,
    /// The report it took the place of, if any.
    pub(crate) replaces: Option<Replaced>,
}

/// The issued report of each attempt of `entry` that has one.
pub(crate) async fn load_of_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<BTreeMap<AttemptId, IssuedReport>, sqlx::Error> {
    type Row = (String, String, Option<String>, Option<OffsetDateTime>);
    let issued: Vec<Row> = sqlx::query_as(concat!(
        "SELECT report.attempt_id, report.report_number, replaced.number, replaced.withdrawn_at
         FROM score_reports AS report",
        replaced!(),
        "WHERE report.entry_id = $1 AND report.withdrawn_at IS NULL"
    ))
    .bind(entry)
    .fetch_all(&mut *transaction)
    .await?;
    let issued = issued
        .into_iter()
        .map(|(attempt, number, replaced, withdrawn_at)| {
            let replaces = Replaced::of(replaced, withdrawn_at);
            (AttemptId::from(attempt), IssuedReport { number, replaces })
        });
    Ok(issued.collect())
}

/// A report as anyone with its number reads it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
#[schema(as = LookedUpReport)]
pub(crate) enum LookedUp {
    /// It is issued, and shows the values it holds but the candidate's
    /// reference.
    Issued {
        /// Its number.
        number: String,
        /// The organisation's name.
        organization_name: String,
        /// The examination's title, in the language staff write it in.
        examination_title: String,
        /// The candidate's name.
        name: String,
        /// The entry's number in its examination.
        #[schema(minimum = 1, maximum = 999_999)]
        entry_number: i32,
        /// When the attempt completed.
        #[serde(with = "time::serde::rfc3339")]
        completed_at: OffsetDateTime,
        /// The outcomes the candidate reads of the result.
        outcomes: Vec<CandidateOutcome>,
        /// When it was issued.
        #[serde(with = "time::serde::rfc3339")]
        issued_at: OffsetDateTime,
        /// When it was signed again, after the revocation of the key that
        /// first signed it, from which a QR code printed before verifies
        /// only on its lookup page.
        #[serde(
            with = "time::serde::rfc3339::option",
            skip_serializing_if = "Option::is_none"
        )]
        #[schema(required = false, nullable = false)]
        signed_again_at: Option<OffsetDateTime>,
        /// The report of the same result it took the place of, if any.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(required = false, nullable = false)]
        replaces: Option<Replaced>,
    },
    /// It is withdrawn, and shows nothing of what it held.
    Withdrawn {
        /// Its number.
        number: String,
        /// When it was withdrawn.
        #[serde(with = "time::serde::rfc3339")]
        withdrawn_at: OffsetDateTime,
        /// Whether a newer report of the same result is issued, whose number
        /// is not given here.
        replaced: bool,
    },
}

/// The refusal of a number that names no report the request may read.
pub(super) fn no_report() -> ApiError {
    ApiError::not_found("no report has this number")
}

/// A report, issued or withdrawn, as the database holds it.
#[derive(sqlx::FromRow)]
pub(super) struct StoredReport {
    #[sqlx(rename = "entry_id")]
    pub(super) entry: EntryId,
    /// What it holds, while it is issued.
    #[sqlx(json(nullable))]
    pub(super) held: Option<Held>,
    /// Its signed statement, while it is issued.
    pub(super) statement: Option<String>,
    pub(super) issued_at: OffsetDateTime,
    signed_again_at: Option<OffsetDateTime>,
    withdrawn_at: Option<OffsetDateTime>,
    replaced_number: Option<String>,
    replaced_at: Option<OffsetDateTime>,
    /// Whether a report of the same attempt is issued.
    has_issued: bool,
}

impl StoredReport {
    /// The report it took the place of, if any.
    pub(super) fn replaces(&mut self) -> Option<Replaced> {
        Replaced::of(self.replaced_number.take(), self.replaced_at)
    }
}

/// The report numbered `typed`, read as an access code is, of whichever
/// organisation.
async fn load(state: &ApiState, typed: &str) -> Result<(String, StoredReport), ApiError> {
    let number = access_codes::read_symbols(typed, NUMBER_SYMBOLS).ok_or_else(no_report)?;
    let mut directory = directory_transaction(state.pool()).await?;
    let organization: Option<OrganizationId> =
        sqlx::query_scalar("SELECT organization_id FROM score_reports WHERE report_number = $1")
            .bind(&number)
            .fetch_optional(&mut *directory)
            .await?;
    directory.commit().await?;
    let organization = organization.ok_or_else(no_report)?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let report = load_stored(&mut transaction, &number).await?;
    transaction.commit().await?;
    Ok((number, report.ok_or_else(no_report)?))
}

/// The report numbered `number`, of the organisation `transaction` acts for,
/// if it has one, of an examination that is not deleted.
pub(super) async fn load_stored(
    transaction: &mut PgConnection,
    number: &str,
) -> Result<Option<StoredReport>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT report.entry_id, report.held, report.statement, report.issued_at,
                report.signed_again_at, report.withdrawn_at,
                replaced.number AS replaced_number, replaced.withdrawn_at AS replaced_at,
                EXISTS (SELECT FROM score_reports AS issued
                        WHERE issued.attempt_id = report.attempt_id
                          AND issued.withdrawn_at IS NULL) AS has_issued
         FROM score_reports AS report
         JOIN entries USING (organization_id, entry_id)
         JOIN examinations USING (organization_id, examination_id)",
        replaced!(),
        "WHERE report.report_number = $1"
    ))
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
                   outcomes with their labels, values, and ranges, when it was issued, when it was signed again \
                   after a revocation, and the number of the report it took the place of; once it is withdrawn, \
                   when, and whether a newer one of the same result is issued. It holds no reference. A number \
                   of no report, or of one erased, is the same 404.",
    params(("report_number" = String, Path, description = "The report's number, of 16 symbols")),
    responses(
        (status = 200, description = "The report", body = LookedUp),
        (status = 404, description = "No report has the number: `not_found`"),
    ),
)]
pub(crate) async fn look_up(
    State(state): State<ApiState>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<LookedUp>, ApiError> {
    let (number, mut report) = load(&state, &number?.0).await?;
    let replaces = report.replaces();
    Ok(Json(match report.held {
        Some(held) => LookedUp::Issued {
            number,
            organization_name: held.organization_name,
            examination_title: held.examination_title,
            name: held.name,
            entry_number: held.entry_number,
            completed_at: held.completed_at,
            outcomes: held.outcomes,
            issued_at: report.issued_at,
            signed_again_at: report.signed_again_at,
            replaces,
        },
        None => LookedUp::Withdrawn {
            number,
            withdrawn_at: report
                .withdrawn_at
                .expect("a report that holds nothing is withdrawn"),
            replaced: report.has_issued,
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
                   JSON Web Key Set (RFC 7517) of Ed25519 keys (RFC 8037) with the organisation's name: its \
                   current key, a key a rotation stored that signs from a minute after it, and each earlier key \
                   that is not revoked, by which a report verifies once its examination is deleted. An \
                   organisation that has issued no report has none. The QR code of a report holds the address of \
                   its lookup page and, after a `#`, unless the two are too long for one, a JSON Web Signature in \
                   its compact serialisation (RFC 7515, section 7.1), whose `kid` names its key, whose `alg` is \
                   `Ed25519` (RFC 9864, section 2.2), and whose payload holds the identifier of the \
                   `organization`, whose keys this operation gives, and the report's `number`, `examination`, \
                   `examination_title`, `name`, `entry_number`, `completed_at`, `issued_at`, and `outcomes`.",
    params(("organization" = OrganizationId, Path, description = "The organisation")),
    responses(
        (status = 200, description = "The key set", body = KeySet),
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
    let keys = keys::list(&mut transaction).await?;
    transaction.commit().await?;
    Ok(Json(keys))
}
