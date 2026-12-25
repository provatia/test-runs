//! Candidates' photos, which an organisation holds only once an
//! administrator turns them on, for a retention of 1 to 1,095 days: each
//! stored as a JPEG of at most 400 pixels on its longer side, without the
//! metadata of the file it was made from, sealed for its candidate record;
//! returned only to a request with `admission:write`, for an entry, from 24
//! hours before its examination opens until it closes; and erased with its
//! record, at the retention, by the queue's worker as work of the kind
//! [`Kind::Photos`], and when photos are turned off.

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
use provatia_service::sealing::OpenError;
use provatia_service::sealing::SealingKeys;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::endpoints::{CandidateRecordView, found};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    AdmissionWriteAssignedProblems, ApiError, CandidatesWriteAssignedChangeProblems, Code, Problem,
    ServiceProblems,
};
use crate::content::packages::room_for;
use crate::content::questions::files::Format;
use crate::database::{Database, organization_transaction};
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
pub const RETENTION_DAYS: std::ops::RangeInclusive<i32> = 1..=1095;
/// How long before its examination opens an entry's photo is shown, so that
/// slips are printed the day before.
pub const SHOWN_BEFORE_OPENING: time::Duration = time::Duration::hours(24);
/// The quality of the JPEG stored, of 100, whose bytes are about a third of
/// those of 100.
const JPEG_QUALITY: u8 = 85;
/// The photos the worker erases in one transaction at most.
const ERASED_AT_ONCE: i64 = 1000;

/// The days the organisation `transaction` acts for holds a photo, `None`
/// when it holds none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_retention(transaction: &mut PgConnection) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT photo_retention_days FROM organizations")
        .fetch_one(transaction)
        .await
}

/// The days as [`load_retention`] reads them, which stay until
/// `transaction` ends, so that a photo stored under them is one a change of
/// them finds.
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
    let now = OffsetDateTime::now_utc();
    let due = now + time::Duration::days(days.into());
    sqlx::query(
        "INSERT INTO candidate_photos
           (organization_id, candidate_record_id, photo, stored_at, due_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4)
         ON CONFLICT (organization_id, candidate_record_id)
         DO UPDATE SET photo = EXCLUDED.photo, stored_at = EXCLUDED.stored_at,
                       due_at = EXCLUDED.due_at",
    )
    .bind(record.uuid())
    .bind(key.seal(photo, &sealing_context(organization, record)))
    .bind(now)
    .bind(due)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Photos, due).await
}

/// Erases the photo of the candidate record `record`, of the organisation
/// `transaction` acts for, and returns whether it held one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM candidate_photos WHERE candidate_record_id = $1")
        .bind(record.uuid())
        .execute(transaction)
        .await?;
    Ok(deleted.rows_affected() > 0)
}

/// The photo of the candidate record `record`, of the organisation
/// `organization` that `transaction` acts for, opened with `key`; `None`
/// when it holds none, or one sealed under a key that was lost, which is
/// shown again once it is stored again.
///
/// # Errors
///
/// Returns the database's error, a decoding error when a photo sealed under
/// `key` does not open.
pub async fn load(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
    record: CandidateRecordId,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let sealed: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT photo FROM candidate_photos WHERE candidate_record_id = $1")
            .bind(record.uuid())
            .fetch_optional(transaction)
            .await?;
    let Some(sealed) = sealed else {
        return Ok(None);
    };
    match key.open(&sealed, &sealing_context(organization, record)) {
        Ok(photo) => Ok(Some(photo)),
        Err(OpenError::OtherKey) => Ok(None),
        Err(error) => Err(sqlx::Error::Decode(Box::new(error))),
    }
}

/// Those of `records`, of the organisation `transaction` acts for, that hold
/// a photo, which is not read.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_held(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<HashSet<CandidateRecordId>, sqlx::Error> {
    let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
    let held: Vec<Uuid> = sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_photos WHERE candidate_record_id = ANY($1)",
    )
    .bind(&records)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().map(CandidateRecordId::from).collect())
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
/// with the entry `entry` alone when given: the examination or the entry is
/// about to be deleted, or the draft's `closes_at` has moved, so that the
/// photo's retention may end earlier than it was to be looked at.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_due(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    entry: Option<EntryId>,
) -> Result<(), sqlx::Error> {
    let due: Option<OffsetDateTime> = sqlx::query_scalar(
        // Locked in one order, so that two transactions wait one way.
        "WITH held AS (
             SELECT candidate_record_id FROM candidate_photos
             WHERE candidate_record_id IN (
                 SELECT candidate_record_id FROM entries
                 WHERE examination_id = $1 AND ($2::uuid IS NULL OR entry_id = $2))
             ORDER BY candidate_record_id FOR UPDATE),
         looked_at AS (
             UPDATE candidate_photos AS photo
             SET due_at = photo.stored_at + make_interval(days => photo_retention_days)
             FROM held, organizations
             WHERE photo.candidate_record_id = held.candidate_record_id
               AND organizations.organization_id = photo.organization_id
               AND photo_retention_days IS NOT NULL
             RETURNING due_at)
         SELECT min(due_at) FROM looked_at",
    )
    .bind(examination.uuid())
    .bind(entry.map(EntryId::uuid))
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
    let Some(days) = load_retention(&mut transaction).await? else {
        return transaction.commit().await;
    };
    let retention = time::Duration::days(days.into());
    // The photos due, each with the latest close of its record's
    // examinations and whether one of them is published. One that another
    // transaction holds stays due, and is read again.
    let due: Vec<(Uuid, OffsetDateTime, Option<OffsetDateTime>, bool)> = sqlx::query_as(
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
    let (records, passes): (Vec<Uuid>, Vec<OffsetDateTime>) = later.into_iter().unzip();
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
                   its orientation is stored as shown. The photo is shown again only for an entry of the record, \
                   from 24 hours before its examination opens until its close.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    request_body(content((Vec<u8> = "image/jpeg"), (Vec<u8> = "image/png")), description = "A JPEG or a PNG image of at most 10 MiB and 10,000 pixels on a side"),
    responses(
        (status = 200, description = "The candidate record, which holds the photo", body = CandidateRecordView),
        (status = 400, description = "The path cannot be decoded, or the body cannot be read: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No candidate record of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The organisation holds no photos: `photos_off`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `image/jpeg` or `image/png`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is not a JPEG or a PNG image of at most 10 MiB and 10,000 pixels on a side, which `errors` names as `photo`: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
        (status = 503, description = "The database did not answer in time, or other files leave no room for this one: `temporarily_unavailable`; the request may be repeated", body = Problem, content_type = "application/problem+json", headers(
            ("Retry-After" = u64, description = "The seconds after which to repeat the request"),
        )),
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
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No candidate record of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdmissionWriteAssignedProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers, or its candidate record holds no photo: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "It is earlier than 24 hours before the examination opens, or the examination is closed: `photo_not_shown`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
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
            let shown_from = examination.window.opens_at() - SHOWN_BEFORE_OPENING;
            if examination.state == ExaminationState::Closed
                || OffsetDateTime::now_utc() < shown_from
            {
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
