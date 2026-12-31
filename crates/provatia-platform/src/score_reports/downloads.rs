//! The downloads of the PDF documents of score reports: of a report by its
//! candidate, with an entry token, and by staff, with `results:read`, and by
//! them of all those of an examination or of one of its rooms, in one document
//! to print, which is drawn and sent a page at a time.

use std::collections::{HashSet, VecDeque};
use std::mem::take;
use std::sync::Arc;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use futures_util::{StreamExt, stream};
use provatia_api::{Members, RequestError};
use provatia_service::transactions::Transaction;
use reqwest::Url;
use serde_json::json;
use sqlx::types::Json;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use time::OffsetDateTime;

use super::document::{
    self, DocumentRequest, Joined, MOST_ROWS, Missing, NotDrawn, Reason, ReportFonts,
    ReportsRequest,
};
use super::endpoints::{load_stored, no_report};
use super::{Held, NUMBER_SYMBOLS, Replaced, replaced};
use crate::access::Scope;
use crate::admission::bearer::{Bearer, Presented};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::parts::body_of;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code};
use crate::database::organization_transaction;
use crate::examinations::entries::is_final;
use crate::examinations::{access_codes, held_back};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;
use crate::records::AuditRecord;
use crate::results::endpoints::published_or_closed;
use crate::results::{self, files::BegunFile};
use crate::safe_exam_browser::Hashes;
use crate::staff::assignments::{self, Coverage, Room};
use crate::state::ApiState;
use crate::turns::{SharedTurn, TURN_WAIT, turn};

/// The most bytes a QR code holds in byte mode at the error correction
/// level M: 2,331, of version 40 (DENSO WAVE, "Information capacity and
/// versions of QR Code", read on 2026-12-19).
const MAX_QR_CODE_BYTES: usize = 2_331;

/// The most reports of one document, each of some 30 to 80 kB, which take a
/// minute or two to draw, and a turn to read results for as long. Its table
/// gives the place of an object in ten digits (ISO 32000-1, 7.5.4): nothing
/// opens one that has grown past 10 GB.
const MAX_REPORTS: i64 = 10_000;

/// The entries whose reports are read at once, right before they are drawn.
const ENTRIES_AT_ONCE: usize = 100;

#[utoipa::path(
    post,
    path = "/entry/reports/{report_number}/document",
    operation_id = "download_score_report_document",
    tag = "candidate",
    summary = "Download the PDF document of a score report",
    description = "The PDF document of a score report issued for the entry: one A4 page, tagged, in the platform's own \
                   words of the language the request names, holding the values the report holds, its reference \
                   included, its number, its dates in the time zone the request names, the address of its lookup page, \
                   that of the organisation's report keys, and its QR code, which holds the address of the page with \
                   the signed statement in its fragment, or the address alone where the two are longer than the 2,331 \
                   bytes a QR code holds at the error correction level M. Its text is drawn in subsets of Noto Sans, \
                   Noto Sans JP, Noto Sans KR, and Noto Sans Arabic. A number of a report of another entry, withdrawn, \
                   or of none, is the same 404.",
    params(("report_number" = String, Path, description = "The report's number")),
    request_body(content = DocumentRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "The document, as an attachment named by the report's number", body = Vec<u8>, content_type = "application/pdf", headers(
            ("Content-Disposition" = String, description = "`attachment`, with the file's name"),
        )),
        (status = 404, description = "No issued report of the entry has the number: `not_found`"),
        (status = 409, description = "The report holds letters that none of the fonts has, which the problem names: `report_not_printable`"),
        (status = 503, description = "The database did not answer in time, or others leave no turn to write the document: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn download_as_candidate(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
    number: Result<Path<String>, PathRejection>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<impl IntoResponse, ApiError> {
    let (bearer, transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let request = DocumentRequest::read(members?)?;
    let number = number?.0;
    let (entry, report) =
        Printable::load(&state, transaction, bearer.organization, &number).await?;
    if entry != bearer.token.entry {
        return Err(no_report());
    }
    report.download(&state, request).await
}

#[utoipa::path(
    post,
    path = "/reports/{report_number}/document",
    operation_id = "download_score_report",
    tag = "results",
    summary = "Download the PDF document of a score report as staff",
    description = "The PDF document of an issued score report of the organisation, as `POST \
                   /v1/entry/reports/{report_number}/document` gives it to its candidate. A number of a report of \
                   another organisation, withdrawn, or of none, is the same 404.",
    params(("report_number" = String, Path, description = "The report's number")),
    request_body(content = DocumentRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "The document, as an attachment named by the report's number", body = Vec<u8>, content_type = "application/pdf", headers(
            ("Content-Disposition" = String, description = "`attachment`, with the file's name"),
        )),
        (status = 404, description = "No issued report of the organisation has the number: `not_found`"),
        (status = 409, description = "The report holds letters that none of the fonts has, which the problem names: `report_not_printable`"),
        (status = 503, description = "The database did not answer in time, or others leave no turn to write the document: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn download(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    number: Result<Path<String>, PathRejection>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<impl IntoResponse, ApiError> {
    let request = DocumentRequest::read(members?)?;
    let number = number?.0;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (transaction, _) =
        authorized(state.pool(), organization, actor, Scope::ResultsRead).await?;
    let (_, report) = Printable::load(&state, transaction, organization, &number).await?;
    report.download(&state, request).await
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/results/reports",
    operation_id = "download_score_reports",
    tag = "results",
    summary = "Download the score reports of an examination",
    description = "One PDF document, to print, of the issued score reports of a published or closed examination, or of \
                   one of its rooms: a page for each report, as `POST /v1/reports/{report_number}/document` gives it, in \
                   the order of the entry numbers. Before them stand pages that list each entry that has none, by its \
                   number and its candidate's name and reference, with the reason: withdrawn, no attempt, still \
                   writing, ended for misconduct, cancelled by the candidate, not final yet, not released, not issued \
                   yet, without a score, or with letters that none of the fonts has. Those without an attempt \
                   in a room that no assignment of the staff member covers are left out. One document holds at most \
                   10,000 reports: those of a larger examination are downloaded a room at a time. The \
                   export is recorded in the audit trail. It is sent as it is drawn, a page at a time: a failure of \
                   the database after the first page, or a rescoring or a computation of the cohort scores that began \
                   or ended since, ends the answer before its last chunk.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    request_body(content = ReportsRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "The document", body = Vec<u8>, content_type = "application/pdf"),
        (status = 404, description = "No examination has the identifier, or it has no entry in the room, or none at all: `not_found`"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; it issues no score reports: `reports_off`; or no result of it counts while it is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        (status = 422, description = "A member is missing or invalid: `invalid_request`; or the examination, or its room, has more than 10,000 issued reports: `too_many_reports`"),
        (status = 503, description = "The database did not answer in time, or others leave no turn to read results or to draw a page: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn download_all(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<impl IntoResponse, ApiError> {
    let ReportsRequest { document, room } = ReportsRequest::read(members?)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let turn = results::turn(&state, organization).await?;
    let read = (examination, Scope::ResultsRead);
    let (mut transaction, found, _) =
        published_or_closed(&state, organization, actor, read).await?;
    if !found.settings.score_reports {
        let detail = format!("the examination {examination} issues no score reports");
        return Err(ApiError::new(Code::ReportsOff, detail));
    }
    let of = (organization, examination);
    let file = BegunFile::begin(&mut transaction, &state.database, of).await?;
    check_count(&mut transaction, examination, room.as_ref()).await?;
    let coverage = assignments::coverage(&mut transaction, actor, examination).await?;
    transaction.commit().await?;
    let database = state.database.clone();
    let printing = Printing {
        _turn: turn,
        state,
        organization,
        examination,
        coverage,
        asked: Arc::new(Asked {
            request: document,
            title: found.settings.title.into(),
            room,
        }),
        read_to: Some(0),
        reports: VecDeque::new(),
        missing: Vec::new(),
        whole: Some(Joined::default()),
    };
    let pages = stream::try_unfold(printing, async |mut printing| {
        let part = printing.next_part().await?;
        Ok::<_, ApiError>(part.map(|part| (part, printing)))
    });
    let written = body_of(file.of(pages).boxed()).await?;
    let access = Access::Scope(Scope::ResultsRead);
    change(&database, organization, actor, access, async |_| {
        let record = AuditRecord::new("examination.export_results", &examination);
        let answer = ([(header::CONTENT_TYPE, "application/pdf")], written);
        Ok(Changed::recorded(answer, record))
    })
    .await
}

/// Refuses the document of the issued reports of `examination`, or of those of
/// `room` where one is named, that would hold more than one may.
async fn check_count(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    room: Option<&Room>,
) -> Result<(), ApiError> {
    let mut statement = QueryBuilder::new(
        "SELECT count(*) FROM (
             SELECT FROM entries AS entry JOIN score_reports AS report USING (organization_id, entry_id)
             WHERE report.withdrawn_at IS NULL AND ",
    );
    push_entries_of(&mut statement, examination, room);
    statement
        .push(" LIMIT ")
        .push_bind(MAX_REPORTS + 1)
        .push(") AS issued");
    let issued: i64 = statement
        .build_query_scalar()
        .fetch_one(transaction)
        .await?;
    if issued <= MAX_REPORTS {
        return Ok(());
    }
    let detail = format!(
        "a document holds at most {MAX_REPORTS} score reports, and more were asked for of the \
         examination {examination}; `room` asks for those of one room"
    );
    Err(ApiError::new(Code::TooManyReports, detail))
}

/// Adds to `statement` the condition that `entry` is one of `examination`, and
/// of `room` where one is named. It holds the second only then, so that its
/// plan is one for a room.
fn push_entries_of(
    statement: &mut QueryBuilder<Postgres>,
    examination: ExaminationId,
    room: Option<&Room>,
) {
    statement
        .push("entry.examination_id = ")
        .push_bind(examination);
    if let Some(room) = room {
        statement
            .push(" AND entry.room = ")
            .push_bind(room.as_str());
    }
}

/// What a document of many reports is asked to be.
struct Asked {
    request: DocumentRequest,
    /// The examination's title.
    title: String,
    /// The room it is of, unless it is of every one.
    room: Option<Room>,
}

/// The document of the reports of an examination, or of one of its rooms, as
/// it is drawn.
struct Printing {
    _turn: SharedTurn,
    state: ApiState,
    organization: OrganizationId,
    examination: ExaminationId,
    /// The entries whose absence the actor may read.
    coverage: Coverage,
    asked: Arc<Asked>,
    /// The number of the last entry read, until every one is.
    read_to: Option<i32>,
    /// Of the entries read, the reports not drawn yet, and those that have
    /// none and are not listed yet.
    reports: VecDeque<Printable>,
    missing: Vec<Missing>,
    /// The document, until its end is written.
    whole: Option<Joined>,
}

impl Printing {
    /// What the document goes on with: a page, or its end, or `None` after
    /// that.
    ///
    /// # Errors
    ///
    /// Returns the failure of the database or of a page's drawing, or 404 when
    /// the examination has nobody to print a report of or to list.
    async fn next_part(&mut self) -> Result<Option<Vec<u8>>, ApiError> {
        loop {
            let Some(whole) = &mut self.whole else {
                return Ok(None);
            };
            let asked = Arc::clone(&self.asked);
            if let Some(report) = self.reports.pop_front() {
                let page = drawn(&self.state, move |fonts| {
                    let page = report.render(fonts, &asked.request, Some(&asked.title));
                    match page {
                        Err(NotDrawn::Letters(_)) => Ok((None, report.held)),
                        page => page.map(|page| (Some(page), report.held)),
                    }
                });
                let (page, held) = page.await?;
                if let Some(page) = page {
                    return Ok(Some(whole.add(&page, false)));
                }
                self.missing.push(Missing {
                    number: held.entry_number,
                    name: held.name,
                    reference: held.reference,
                    reason: Reason::NotPrintable,
                });
                continue;
            }
            if self.missing.len() > MOST_ROWS
                || (self.read_to.is_none() && !self.missing.is_empty())
            {
                let mut missing = take(&mut self.missing);
                missing.sort_by_key(|missing| missing.number);
                let list = drawn(&self.state, move |fonts| {
                    let of = (asked.title.as_str(), asked.room.as_ref().map(Room::as_str));
                    let (page, listed) =
                        document::render_missing(fonts, &asked.request, of, &missing)?;
                    missing.drain(..listed);
                    Ok((page, missing))
                });
                let (page, left) = list.await?;
                self.missing = left;
                return Ok(Some(whole.add(&page, true)));
            }
            if let Some(number) = self.read_to {
                self.read(number).await?;
                continue;
            }
            if whole.is_empty() {
                return Err(ApiError::not_found(format!(
                    "the examination {} has no entry in the room, or none at all",
                    self.examination
                )));
            }
            return Ok(self.whole.take().map(Joined::finish));
        }
    }

    /// Reads the entries that follow the one numbered `number`, each with its
    /// issued reports, or with the reason why it has none.
    async fn read(&mut self, number: i32) -> Result<(), ApiError> {
        let mut statement = QueryBuilder::new(concat!(
            "SELECT entry.number, entry.room, record.name, record.reference,
                    last.attempt_id IS NOT NULL AS has_attempt,
                    CASE WHEN entry.state = 'withdrawn' THEN 'withdrawn'
                         WHEN last.attempt_id IS NULL THEN 'no_attempt'
                         WHEN last.completed_at IS NULL THEN 'in_progress'
                         WHEN ",
            terminated!("last"),
            " THEN 'terminated'
                         WHEN last.chosen = 'cancelled' THEN 'cancelled'
                         WHEN NOT ",
            is_final!("last"),
            " OR ",
            held_back!("examination"),
            " IS NOT NULL THEN 'not_final'
                         WHEN entry.released_at IS NULL THEN 'not_released'
                         WHEN EXISTS (SELECT FROM due_reports AS due
                                      WHERE due.entry_id = entry.entry_id) THEN 'not_issued'
                         ELSE 'no_score' END AS reason,
                    report.report_number, report.held, report.statement, report.issued_at,
                    replaced.number AS replaced_number, replaced.withdrawn_at AS replaced_at
             FROM (SELECT * FROM entries AS entry WHERE "
        ));
        push_entries_of(&mut statement, self.examination, self.asked.room.as_ref());
        statement
            .push(" AND entry.number > ")
            .push_bind(number)
            .push(" ORDER BY entry.number LIMIT ")
            .push_bind(i64::try_from(ENTRIES_AT_ONCE).expect("a small number"))
            .push(concat!(
                ") AS entry
             JOIN examinations AS examination USING (organization_id, examination_id)
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
             LEFT JOIN LATERAL (
                 SELECT * FROM entry_attempts AS attempt WHERE attempt.entry_id = entry.entry_id
                 ORDER BY attempt.started_at DESC, attempt.attempt_id DESC LIMIT 1) AS last ON true
             LEFT JOIN score_reports AS report
                  ON report.entry_id = entry.entry_id AND report.withdrawn_at IS NULL",
                replaced!(),
                "ORDER BY entry.number, report.issued_at, report.report_number"
            ));
        let mut transaction =
            organization_transaction(self.state.pool(), self.organization).await?;
        let read: Vec<PrintedEntry> = statement
            .build_query_as()
            .fetch_all(&mut *transaction)
            .await?;
        transaction.commit().await?;
        let numbers: HashSet<i32> = read.iter().map(|entry| entry.number).collect();
        self.read_to = (numbers.len() == ENTRIES_AT_ONCE)
            .then(|| read.last().map(|entry| entry.number))
            .flatten();
        for entry in read {
            let issued = entry.held.map(|Json(held)| held).zip(entry.statement);
            let named = entry.report_number.zip(entry.issued_at);
            if let Some(((number, issued_at), issued)) = named.zip(issued) {
                let public = &self.state.public_url.0;
                let report = Printable::new(public, self.organization, number, issued, issued_at);
                self.reports.push_back(Printable {
                    replaces: Replaced::of(entry.replaced_number, entry.replaced_at),
                    ..report
                });
            } else if entry.has_attempt || self.coverage.covers(entry.room.as_deref()) {
                self.missing.push(Missing {
                    number: entry.number,
                    name: entry.name,
                    reference: entry.reference,
                    reason: entry.reason,
                });
            }
        }
        Ok(())
    }
}

/// An entry with one of its issued reports, or without one.
#[derive(sqlx::FromRow)]
struct PrintedEntry {
    number: i32,
    room: Option<String>,
    name: String,
    reference: String,
    /// Whether its candidate has begun one, also where it is withdrawn since.
    has_attempt: bool,
    /// Why it has none, where it has none.
    reason: Reason,
    report_number: Option<String>,
    held: Option<Json<Held>>,
    statement: Option<String>,
    issued_at: Option<OffsetDateTime>,
    replaced_number: Option<String>,
    replaced_at: Option<OffsetDateTime>,
}

/// An issued report, with what its document prints besides what it holds.
struct Printable {
    number: String,
    held: Held,
    issued_at: OffsetDateTime,
    /// The report it took the place of, if any.
    replaces: Option<Replaced>,
    page: String,
    qr_code: String,
    statement_in_qr_code: bool,
    keys: String,
}

impl Printable {
    /// The issued report numbered `typed`, read as an access code is, of
    /// `organization`, read in its `transaction`, which ends, and the entry it
    /// is of.
    async fn load(
        state: &ApiState,
        mut transaction: Transaction,
        organization: OrganizationId,
        typed: &str,
    ) -> Result<(EntryId, Self), ApiError> {
        let number = access_codes::read_symbols(typed, NUMBER_SYMBOLS).ok_or_else(no_report)?;
        let stored = load_stored(&mut transaction, &number).await?;
        transaction.commit().await?;
        let mut stored = stored.ok_or_else(no_report)?;
        let replaces = stored.replaces();
        let issued = (stored.held.zip(stored.statement)).ok_or_else(no_report)?;
        let report = Self::new(
            &state.public_url.0,
            organization,
            number,
            issued,
            stored.issued_at,
        );
        Ok((stored.entry, Self { replaces, ..report }))
    }

    /// The report `number` of `organization`, issued at `issued_at`, of what
    /// it holds and its statement, with the addresses of its page and of the
    /// organisation's keys under `public`.
    fn new(
        public: &Url,
        organization: OrganizationId,
        number: String,
        (held, statement): (Held, String),
        issued_at: OffsetDateTime,
    ) -> Self {
        let address = |path: String| {
            public
                .join(&path)
                .expect("a path joins a base URL")
                .to_string()
        };
        let page = address(format!("reports/{number}"));
        let (qr_code, statement_in_qr_code) = qr_code(&page, &statement);
        Self {
            number,
            held,
            issued_at,
            replaces: None,
            page,
            qr_code,
            statement_in_qr_code,
            keys: address(format!("v1/report-keys/{organization}")),
        }
    }

    /// Its document, printed as `request` asks: whole, or as a page of that of
    /// the reports of the examination titled `whole`.
    fn render(
        &self,
        fonts: &ReportFonts,
        request: &DocumentRequest,
        whole: Option<&str>,
    ) -> Result<Vec<u8>, NotDrawn> {
        let report = document::Report {
            number: &self.number,
            replaces: self
                .replaces
                .as_ref()
                .map(|replaced| replaced.number.as_str()),
            held: &self.held,
            page: &self.page,
            keys: &self.keys,
            qr_code: &self.qr_code,
            statement_in_qr_code: self.statement_in_qr_code,
        };
        let replaced_at = self.replaces.as_ref().map(|replaced| replaced.withdrawn_at);
        let printed = request.printed(self.held.completed_at, self.issued_at, replaced_at);
        document::render(fonts, &report, &printed, whole)
    }

    /// The answer that saves its document, printed as `request` asks.
    async fn download(
        self,
        state: &ApiState,
        request: DocumentRequest,
    ) -> Result<impl IntoResponse + use<>, ApiError> {
        let named = format!("attachment; filename=\"{}.pdf\"", self.number);
        let pdf = drawn(state, move |fonts| self.render(fonts, &request, None)).await?;
        Ok((
            [
                (header::CONTENT_TYPE, "application/pdf".to_owned()),
                (header::CONTENT_DISPOSITION, named),
            ],
            pdf,
        ))
    }
}

/// The page that `draw` makes with the fonts of the documents, in a turn of
/// drawing one, which takes a CPU for milliseconds and under a MiB: the turns
/// bound both however many ask at once, and are given in the order they are
/// asked for, so that one who prints hundreds of pages, each in a turn of its
/// own, keeps nobody waiting for more than one of them.
async fn drawn<T: Send + 'static>(
    state: &ApiState,
    draw: impl FnOnce(&ReportFonts) -> Result<T, NotDrawn> + Send + 'static,
) -> Result<T, ApiError> {
    let turn = turn(&state.report_documents).await.ok_or_else(|| {
        ApiError::no_room(
            "too many report documents are being written; the request may be repeated",
            TURN_WAIT,
        )
    })?;
    let fonts = state.report_fonts.clone();
    let drawn = tokio::task::spawn_blocking(move || {
        // The turn ends with the work, also when the client is gone.
        let _turn = turn;
        draw(&fonts)
    });
    let drawn = drawn.await.map_err(RequestError::Interrupted)?;
    drawn.map_err(|not_drawn| match not_drawn {
        NotDrawn::Letters(letters) => ApiError::new(
            Code::ReportNotPrintable,
            format!("none of the fonts of the reports' documents has {letters}"),
        ),
        NotDrawn::Failed(error) => ApiError::internal(
            "a page of a score report's document was not written",
            [("error", json!(format!("{error:?}")))],
        ),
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
