//! Candidates' photos, which an organisation holds only once an
//! administrator turns them on, for a retention of 1 to 1,095 days: each
//! stored as a JPEG of at most 400 pixels on its longer side, without the
//! metadata of the file it was made from, sealed for its candidate record;
//! returned to a request with `admission:write`, for an entry, from 24 hours
//! before its examination opens until it closes, and beside that only in the
//! copy of what is held about its candidate; and erased with its record, on
//! request, at the retention, by the queue's worker as work of the kind
//! [`Kind::Photos`], when photos are turned off, and when the keys are replaced
//! and none opens it.

use std::collections::HashSet;

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use provatia_api::{
    InvalidField, MAX_BODY_READ_TIME, RequestError, held_length, read_limited, require_media_type,
};
use provatia_service::sealing::SealingKeys;
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use time::OffsetDateTime;

use super::endpoints::{CandidateRecordView, found};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, Code, ENTRY_NOT_ASSIGNED, RECORD_NOT_ASSIGNED};
use crate::content::packages::room_for;
use crate::content::questions::files::Format;
use crate::database::{Database, organization_transaction, read_time};
use crate::examinations::ExaminationState;
use crate::examinations::endpoints::found as found_examination;
use crate::examinations::entries;
use crate::examinations::entries::endpoints::no_entry;
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::pictures::{MAX_PICTURE_BYTES, from_jpeg, from_png, jpeg_of, made};
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::staff::assignments;
use crate::state::ApiState;

/// The pixels of the longer side of the copy stored at most.
const STORED_SIDE_PIXELS: u32 = 400;
/// The days of a retention, at least and at most.
pub(crate) const RETENTION_DAYS: std::ops::RangeInclusive<i32> = 1..=1095;
/// How long before its examination opens an entry's photo is shown, so that
/// slips are printed the day before.
const SHOWN_BEFORE_OPENING: time::Duration = time::Duration::hours(24);
/// The quality of the JPEG stored, of 100, whose bytes are about a third of
/// those of 100.
const JPEG_QUALITY: u8 = 85;
/// The photos the worker erases in one transaction at most.
const ERASED_AT_ONCE: i64 = 1000;

/// The days the organisation `transaction` acts for holds a photo, `None`
/// when it holds none.
pub(crate) async fn load_retention(
    transaction: &mut PgConnection,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT photo_retention_days FROM organizations")
        .fetch_one(transaction)
        .await
}

/// The days as [`load_retention`] reads them, which stay until
/// `transaction` ends, so that a change of them finds each photo stored, and
/// each time due counted, by them.
async fn lock_retention_shared(transaction: &mut PgConnection) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT photo_retention_days FROM organizations FOR SHARE")
        .fetch_one(transaction)
        .await
}

/// Gives the organisation `transaction` acts for the retention `days`, or
/// with `None` turns its photos off and erases every one, and returns
/// whether that changed it. A retention changed counts again from each
/// photo's storage, which the worker then checks against its record's
/// examinations.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_retention(
    transaction: &mut PgConnection,
    days: Option<i32>,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE organizations SET photo_retention_days = $1
         WHERE photo_retention_days IS DISTINCT FROM $1",
    )
    .bind(days)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        > 0;
    if !changed {
        return Ok(false);
    }
    match days {
        None => {
            sqlx::query("DELETE FROM candidate_photos")
                .execute(&mut *transaction)
                .await?;
        }
        Some(days) => {
            // Counts each photo's retention again from its storage, the
            // earliest it can end.
            sqlx::query(
                "UPDATE candidate_photos SET due_at = stored_at + make_interval(days => $1)",
            )
            .bind(days)
            .execute(&mut *transaction)
            .await?;
            if let Some(due) = load_due(transaction).await? {
                queue::insert(transaction, Kind::Photos, due).await?;
            }
        }
    }
    Ok(true)
}

/// Stores `photo`, sealed under `key`, as the photo of the candidate record
/// `record`, of the organisation `organization` that `transaction` acts
/// for, in the place of an earlier one, with a retention of `days`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn upsert(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
    record: CandidateRecordId,
    photo: &[u8],
    days: i32,
) -> Result<(), sqlx::Error> {
    let now = read_time(&mut *transaction).await?;
    let due = now + time::Duration::days(days.into());
    sqlx::query(
        "INSERT INTO candidate_photos
           (organization_id, candidate_record_id, photo, stored_at, due_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4)
         ON CONFLICT (organization_id, candidate_record_id)
         DO UPDATE SET photo = EXCLUDED.photo, stored_at = EXCLUDED.stored_at,
                       due_at = EXCLUDED.due_at",
    )
    .bind(record)
    .bind(key.seal(photo, &sealing_context(organization, record)))
    .bind(now)
    .bind(due)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Photos, due).await
}

/// Erases the photo of the candidate record `record`, of the organisation
/// `transaction` acts for, and returns whether it held one.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM candidate_photos WHERE candidate_record_id = $1")
        .bind(record)
        .execute(transaction)
        .await?;
    Ok(deleted.rows_affected() > 0)
}

/// Erases the photos of the organisation `transaction` acts for that none of
/// `keys` opens, and returns how many.
pub(crate) async fn delete_unreadable(
    transaction: &mut PgConnection,
    keys: &SealingKeys,
) -> Result<u64, sqlx::Error> {
    let readable: Vec<_> = keys.each().map(|key| key.id().to_vec()).collect();
    let deleted =
        sqlx::query("DELETE FROM candidate_photos WHERE substring(photo FROM 1 FOR 8) <> ALL ($1)")
            .bind(readable)
            .execute(transaction)
            .await?;
    Ok(deleted.rows_affected())
}

/// The photo of the candidate record `record`, of the organisation
/// `organization` that `transaction` acts for, opened with `key`; `None`
/// when it holds none.
///
/// # Errors
///
/// Returns the database's error, or a decoding error when the photo does not
/// open.
pub async fn load(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
    record: CandidateRecordId,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let sealed: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT photo FROM candidate_photos WHERE candidate_record_id = $1")
            .bind(record)
            .fetch_optional(transaction)
            .await?;
    let context = sealing_context(organization, record);
    sealed
        .map(|sealed| key.open(&sealed, &context))
        .transpose()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

/// Those of `records`, of the organisation `transaction` acts for, that hold
/// a photo, which is not read.
pub(crate) async fn list_held(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<HashSet<CandidateRecordId>, sqlx::Error> {
    let held: Vec<_> = sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_photos WHERE candidate_record_id = ANY($1)",
    )
    .bind(records)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().collect())
}

/// The condition, after `AND`, that the candidate record `column` names
/// lacks a photo, or, without `lacking`, that it does not. It lacks one when
/// it holds none and has an entry, not withdrawn, in an examination that is
/// not closed, a draft counting as closed at its `closes_at`, as at the
/// retention ([`erase_due`]).
pub(super) fn push_lacking(
    statement: &mut QueryBuilder<Postgres>,
    column: &'static str,
    lacking: bool,
) {
    statement
        .push(if lacking { " AND (" } else { " AND NOT (" })
        .push("NOT EXISTS (SELECT FROM candidate_photos WHERE candidate_record_id = ")
        .push(column)
        .push(
            ") AND EXISTS (
                 SELECT FROM entries AS awaited
                 JOIN examinations AS awaiting USING (organization_id, examination_id)
                 WHERE awaited.state <> 'withdrawn'
                   AND (awaiting.state = 'published'
                        OR awaiting.state = 'draft' AND awaiting.closes_at > now())
                   AND awaited.candidate_record_id = ",
        )
        .push(column)
        .push("))");
}

/// Those of `records`, as [`list_held`] gives them, when the scopes `scopes`
/// of the request let it read photos, and `None` otherwise.
pub(crate) async fn list_readable(
    transaction: &mut PgConnection,
    scopes: &[Scope],
    records: &[CandidateRecordId],
) -> Result<Option<HashSet<CandidateRecordId>>, sqlx::Error> {
    if !scopes.contains(&Scope::AdmissionWrite) {
        return Ok(None);
    }
    list_held(transaction, records).await.map(Some)
}

/// When the first photo of the organisation `transaction` acts for may be
/// erased, or `None` when it holds none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM candidate_photos")
        .fetch_one(transaction)
        .await
}

/// Has the worker look again at the photo of each candidate record with an
/// entry in `examination`, of the organisation `transaction` acts for, or
/// with one of `entries` alone when given: they are about to be deleted, or
/// the draft's `closes_at` has moved, so that the photo's retention may end
/// earlier than it was to be looked at.
pub(crate) async fn update_due(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    entries: Option<&[EntryId]>,
) -> Result<(), sqlx::Error> {
    let Some(days) = lock_retention_shared(transaction).await? else {
        return Ok(());
    };
    let due: Option<OffsetDateTime> = sqlx::query_scalar(
        // Locked in one order, so that two transactions wait one way.
        "WITH held AS (
             SELECT candidate_record_id FROM candidate_photos
             WHERE candidate_record_id IN (
                 SELECT candidate_record_id FROM entries
                 WHERE examination_id = $1 AND ($2::uuid[] IS NULL OR entry_id = ANY($2)))
             ORDER BY candidate_record_id FOR UPDATE),
         looked_at AS (
             UPDATE candidate_photos AS photo
             SET due_at = photo.stored_at + make_interval(days => $3)
             FROM held
             WHERE photo.candidate_record_id = held.candidate_record_id
             RETURNING due_at)
         SELECT min(due_at) FROM looked_at",
    )
    .bind(examination)
    .bind(entries)
    .bind(days)
    .fetch_one(&mut *transaction)
    .await?;
    if let Some(due) = due {
        queue::insert(transaction, Kind::Photos, due).await?;
    }
    Ok(())
}

/// Erases, at `now`, the photos of `organization` whose retention has
/// passed since the later of their storage and the close of their record's
/// last examination, up to 1,000. A draft, which nothing closes, counts as
/// closed at its `closes_at`, after which it is not published. A photo whose
/// retention has not passed is looked at again when it may have, which is
/// after the retention from now while an examination of its record is
/// published.
///
/// # Errors
///
/// Returns the database's error.
pub async fn erase_due(
    pool: &PgPool,
    organization: OrganizationId,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let Some(days) = lock_retention_shared(&mut transaction).await? else {
        return transaction.commit().await;
    };
    let retention = time::Duration::days(days.into());
    // The photos due, each with the latest close of its record's
    // examinations and whether one of them is published. One that another
    // transaction holds stays due, and is read again.
    let due: Vec<(
        CandidateRecordId,
        OffsetDateTime,
        Option<OffsetDateTime>,
        bool,
    )> = sqlx::query_as(
        "SELECT due.candidate_record_id, due.stored_at,
                max(CASE examination.state WHEN 'draft' THEN examination.closes_at
                    ELSE examination.closed_at END),
                coalesce(bool_or(examination.state = 'published'), false)
         FROM (SELECT candidate_record_id, stored_at FROM candidate_photos
               WHERE due_at <= $1 ORDER BY due_at LIMIT $2 FOR UPDATE SKIP LOCKED) AS due
         LEFT JOIN entries AS entry USING (candidate_record_id)
         LEFT JOIN examinations AS examination USING (organization_id, examination_id)
         GROUP BY due.candidate_record_id, due.stored_at",
    )
    .bind(now)
    .bind(ERASED_AT_ONCE)
    .fetch_all(&mut *transaction)
    .await?;
    let mut erased = Vec::new();
    let mut later = Vec::new();
    for (record, stored_at, last_close, published) in due {
        let passes = if published {
            now + retention
        } else {
            last_close.map_or(stored_at, |closed| closed.max(stored_at)) + retention
        };
        if passes <= now {
            erased.push(record);
        } else {
            later.push((record, passes));
        }
    }
    sqlx::query("DELETE FROM candidate_photos WHERE candidate_record_id = ANY($1)")
        .bind(&erased)
        .execute(&mut *transaction)
        .await?;
    let (records, passes): (Vec<CandidateRecordId>, Vec<OffsetDateTime>) =
        later.into_iter().unzip();
    // Looks again at each other when its retention may have passed.
    sqlx::query(
        "UPDATE candidate_photos SET due_at = later.passes
         FROM unnest($1::uuid[], $2::timestamptz[]) AS later (record, passes)
         WHERE candidate_record_id = later.record",
    )
    .bind(&records)
    .bind(&passes)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The context a photo is sealed for, so that it opens for its record
/// alone.
pub(crate) fn sealing_context(organization: OrganizationId, record: CandidateRecordId) -> Vec<u8> {
    [
        b"candidate_photo".as_slice(),
        organization.uuid().as_bytes(),
        record.uuid().as_bytes(),
    ]
    .concat()
}

#[utoipa::path(
    put,
    path = "/candidate-records/{record}/photo",
    operation_id = "store_photo",
    tag = "candidates",
    summary = "Store a candidate's photo",
    description = "Stores, in the place of an earlier one, a copy of the photo of at most 400 pixels on its longer \
                   side, as a JPEG without the metadata of the file, such as where it was taken; a photo turned by \
                   its orientation is stored as shown. The photo is returned only for an entry of the record, \
                   from 24 hours before its examination opens until its close, and in the copy of what is held \
                   about the candidate.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    request_body(content((Vec<u8> = "image/jpeg"), (Vec<u8> = "image/png")), description = "A JPEG or a PNG image of at most 10 MiB and 10,000 pixels on a side"),
    responses(
        (status = 200, description = "The candidate record, which holds the photo", body = CandidateRecordView),
        (status = 403, description = RECORD_NOT_ASSIGNED),
        (status = 409, description = "The organisation holds no photos: `photos_off`"),
        (status = 413, description = "The body has not arrived within 10 minutes: `body_too_slow`"),
        (status = 415, description = "The body is not `image/jpeg` or `image/png`: `unsupported_media_type`"),
        (status = 422, description = "The body is not a JPEG or a PNG image of at most 10 MiB and 10,000 pixels on a side, which `errors` names as `photo`: `invalid_request`"),
        (status = 503, description = "The database did not answer in time, or other files leave no room for this one: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn store(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<CandidateRecordView>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(state.pool(), organization, actor, Scope::CandidatesWrite).await?;
    let expected = "a photo is sent as image/jpeg or image/png";
    require_media_type(&headers, "image/jpeg", expected)
        .or_else(|_| require_media_type(&headers, "image/png", expected))?;
    let _held = room_for(&state, held_length(&body, MAX_PICTURE_BYTES)).await?;
    let file = match read_limited(body, MAX_PICTURE_BYTES, MAX_BODY_READ_TIME).await {
        Ok(file) => file,
        Err(RequestError::TooLarge) => return Err(not_a_photo()),
        Err(error) => return Err(error.into()),
    };
    let decoded = match Format::of(&file) {
        Some(Format::Jpeg) => from_jpeg,
        Some(Format::Png) => from_png,
        _ => return Err(not_a_photo()),
    };
    let copy = move |file: &[u8]| jpeg_of(decoded(file, STORED_SIDE_PIXELS)?, JPEG_QUALITY);
    let photo = made(&state.making_pictures, copy, file, PHOTO).await?;
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            assignments::require_record(transaction, actor, record).await?;
            super::lock(transaction, record).await?;
            let view = found(transaction, record).await?;
            let Some(days) = lock_retention_shared(transaction).await? else {
                return Err(ApiError::new(
                    Code::PhotosOff,
                    "the organisation holds no photos of its candidates",
                ));
            };
            upsert(
                transaction,
                &state.secret_keys,
                organization,
                record,
                &photo,
                days,
            )
            .await?;
            Ok(Changed::recorded(
                Json(view.holding_photo(true)),
                AuditRecord::new("candidate.store_photo", &record),
            ))
        },
    )
    .await
}

#[utoipa::path(
    delete,
    path = "/candidate-records/{record}/photo",
    operation_id = "remove_photo",
    tag = "candidates",
    summary = "Remove a candidate's photo",
    description = "Erases the photo of a candidate record, which is otherwise left as it was.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    responses(
        (status = 200, description = "The candidate record, which holds no photo", body = CandidateRecordView),
        (status = 403, description = RECORD_NOT_ASSIGNED),
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn remove(
    State(database): State<Database>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
) -> Result<Json<CandidateRecordView>, ApiError> {
    let actor = authenticated.actor();
    change(
        &database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            assignments::require_record(transaction, actor, record).await?;
            let view = found(transaction, record).await?;
            let removed = delete(transaction, record).await?;
            Ok(Changed::recorded_if(
                removed,
                Json(view.holding_photo(false)),
                AuditRecord::new("candidate.remove_photo", &record),
            ))
        },
    )
    .await
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/entries/{entry}/photo",
    operation_id = "get_photo",
    tag = "examinations",
    summary = "Retrieve the photo of an entry's candidate",
    description = "The photo of the candidate record of an entry, as a JPEG, from 24 hours before the examination \
                   opens until its close, so that staff who admit the entry compare it with who comes. Each photo \
                   returned is recorded in the audit trail.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
    ),
    responses(
        (status = 200, description = "The photo", content_type = "image/jpeg", body = Vec<u8>),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 404, description = "No entry of an examination of the organisation has the identifiers, or its candidate record holds no photo: `not_found`"),
        (status = 409, description = "It is earlier than 24 hours before the examination opens, or the examination is closed: `photo_not_shown`"),
    ),
    security(("staff_session" = ["admission:write"]), ("platform_credential" = ["admission:write"])),
)]
pub(crate) async fn get_photo(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Response, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let photo = change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::AdmissionWrite),
        async |transaction| {
            let held = entries::load(transaction, entry)
                .await?
                .filter(|held| held.examination == examination)
                .ok_or_else(|| no_entry(examination, entry))?;
            assignments::require_entry(transaction, actor, &held).await?;
            let examination = found_examination(transaction, examination).await?;
            let shown_from = examination.settings.window.opens_at() - SHOWN_BEFORE_OPENING;
            if examination.state == ExaminationState::Closed || examination.read_at < shown_from {
                return Err(ApiError::new(
                    Code::PhotoNotShown,
                    "the photo of an entry's candidate is shown from 24 hours before its \
                     examination opens until its close",
                ));
            }
            let photo = load(
                transaction,
                &state.secret_keys,
                organization,
                held.candidate_record,
            )
            .await?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "the candidate record of the entry {entry} holds no photo"
                ))
            })?;
            Ok(Changed::recorded(
                photo,
                AuditRecord::new("entry.view_photo", &entry),
            ))
        },
    )
    .await?;
    Ok((StatusCode::OK, [(CONTENT_TYPE, "image/jpeg")], photo).into_response())
}

/// The member that a refusal of a photo names.
const PHOTO: &str = "photo";

/// The refusal of a file that is not taken as a photo.
fn not_a_photo() -> ApiError {
    RequestError::Invalid(vec![InvalidField::new(
        PHOTO,
        "must be a JPEG or a PNG image of at most 10 MiB",
    )])
    .into()
}
