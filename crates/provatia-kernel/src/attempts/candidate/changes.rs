//! A candidate's change to an item, a save, a play, an upload, or a comment:
//! recorded once under the attempt's lock, against the item's revision and the
//! bytes the attempt's responses may take.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use provatia_api::QtiValue;
use provatia_qti::Identifier;
use provatia_qti_runtime::{HeldKeys, ItemKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::authentication::Candidate;
use crate::api::problem::{ApiError, Code};
use crate::attempts::AttemptState;
use crate::attempts::files::{self, NewFile};
use crate::attempts::recorded;
use crate::attempts::rejections::item_not_open;
use crate::attempts::session::{AttemptSession, Following};
use crate::attempts::status::AttemptStatus;
use crate::attempts::trail::{self, Action, TrailKind};
use crate::content::cache::ContentCache;
use crate::database::{Opening, Transaction};
use crate::id::AttemptId;

/// The path of an item of an attempt.
#[derive(Debug, Deserialize)]
pub(crate) struct ItemPath {
    attempt: String,
    item_key: String,
}

impl ItemPath {
    /// Verifies the token of `candidate`, in the transaction it gives back,
    /// for the attempt that `path` names, and reads the item it names.
    ///
    /// # Errors
    ///
    /// Refuses a request as [`Candidate::verify`] does, and as not found
    /// the path of another attempt or of text that cannot name an item.
    pub(super) async fn verify<'a>(
        path: Result<Path<Self>, PathRejection>,
        candidate: &'a Candidate,
        cache: &Arc<ContentCache>,
    ) -> Result<(Opening<'a>, AttemptId, ItemKey), ApiError> {
        let Path(Self { attempt, item_key }) = path?;
        let verified = candidate.verify(cache).await?;
        let id = verified.attempt(&attempt)?;
        let item = item_key
            .parse()
            .map_err(|_| ApiError::not_found("the path names no item"))?;
        Ok((verified.opening, id, item))
    }
}

/// The plan index of the item of `item`.
pub(super) fn item_index<P: Following>(
    attempt: &AttemptSession<P>,
    item: &ItemKey,
) -> Result<usize, ApiError> {
    attempt
        .index_of(item)
        .ok_or_else(|| ApiError::not_found(format!("the attempt presents no item {item}")))
}

/// The most bytes by which a candidate's changes make the responses of an
/// attempt longer, in the JSON binding: 4 MiB, over half a million words, or
/// four of the longest answers the player takes from a portable custom
/// interaction. Ending the attempt, its review, and its result each hold all
/// of them. Chosen; `docs/kernel.md` "Capacity" states the memory it takes.
pub(super) const MAX_RESPONSE_BYTES: i64 = 4 * 1024 * 1024;

/// The bytes counted for each value of a list beside those of its text, so
/// that a list takes no more memory than a text counted the same: ending an
/// attempt was measured to take 850 bytes for a value of one letter, and 6
/// for each byte of a text.
const VALUE_BYTES: usize = 150;

/// How long after a client has suspended an attempt it still takes what the
/// candidate did at an item before (`specs/kernel/attempts` "Changes given
/// before a suspension"): 90 s. A player learns of the suspension within 65 s,
/// the 55 that its waiting request asks for and the 10 after which it gives up
/// one whose answer was lost. It then ends a recording and sends it, for which
/// one of 7 minutes takes 21 s at the 750 kbit/s of `specs/player/performance`
/// "Reference device".
const GIVEN_BEFORE_SUSPENSION: Duration = Duration::from_secs(90);

/// The acknowledgement of a change to an item: the item session's revision,
/// the responses it now records, and the candidate's comment.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SavedResponses {
    #[serde(flatten)]
    status: AttemptStatus,
    /// The item's key, as the item view gives it.
    item: String,
    /// The item session's revision after the save.
    revision: i32,
    /// The responses recorded, by response identifier, each in the JSON
    /// binding of QTI values: none where the item view comes without its
    /// `markup`.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// The candidate's comment on the item, once one is saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    comment: Option<String>,
    /// The labels of the choices the candidate chose, as the item view's
    /// `moves` give them, where the item is answered and its only
    /// interaction is a choice interaction whose choices have labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    chosen_labels: Option<Vec<String>>,
}

/// A candidate's change to an item, a save, a play, an upload, or a
/// comment: the sender's identifier, the revision it is based on, and the
/// candidate file an upload records.
pub(super) struct Change<'a> {
    pub(super) save: &'a str,
    pub(super) revision: i32,
    pub(super) file: Option<NewFile<'a>>,
}

/// Records the change `change` to the item of the key `item` of the
/// attempt `id`, in the transaction `opening` begins, which `input` applies
/// to the restored attempt at the time it is given, with the candidate file
/// it records, and acknowledges it, saying whether it was applied. A change
/// sent again is acknowledged without being applied again; another is
/// refused when the attempt, the item, or its revision does not allow it, or
/// when `input` refuses it. A suspended attempt stays suspended as it takes
/// one.
pub(super) async fn record(
    candidate: &Candidate,
    cache: &Arc<ContentCache>,
    (opening, id): (Opening<'_>, AttemptId),
    item: ItemKey,
    change: Change<'_>,
    input: impl FnOnce(&mut AttemptSession<HeldKeys>, &ItemKey, OffsetDateTime) -> Result<(), ApiError>,
) -> Result<(SavedResponses, bool), ApiError> {
    let (mut transaction, mut attempt) =
        AttemptSession::begin_item(opening, cache, (candidate.tenant, id), &item).await?;
    let now = attempt.record.now;
    let (index, applied) = applies(
        &mut transaction,
        &attempt,
        (TrailKind::ResponseSaved, &item),
        (change.save, change.revision),
    )
    .await?;
    if applied {
        let named = files::named(&attempt, &item);
        let before = response_bytes(&attempt, &item)?;
        input(&mut attempt, &item, now)?;
        count_response_bytes(&mut attempt, &item, before)?;
        let replaced = named
            .difference(&files::named(&attempt, &item))
            .copied()
            .collect();
        files::delete_replaced(&mut transaction, id, &replaced).await?;
        if let Some(file) = &change.file {
            files::insert(&mut transaction, candidate.tenant, id, file).await?;
        }
        let revision = change.revision + 1;
        attempt.update_record(&mut transaction).await?;
        attempt
            .update_item(&mut transaction, index, revision)
            .await?;
        attempt
            .append_to_trail(
                &mut transaction,
                Action::saved(change.save, &item, revision, now),
            )
            .await?;
    }
    // A change applied, now or before, gave the item session its row.
    let revision = attempt.revision(index).ok_or_else(|| {
        ApiError::internal(
            "a changed item session has no row",
            [("item", json!(item.to_string()))],
        )
    })?;
    let (content_item, session) = attempt.item(&item)?;
    let acknowledgment = SavedResponses {
        status: attempt.status(),
        responses: attempt.shown_responses(&item)?,
        comment: session.comment().map(str::to_owned),
        chosen_labels: session.chosen_labels(content_item).filter(|labels| {
            !labels.is_empty() && session.answered(content_item) && attempt.is_shown(&item)
        }),
        item: item.to_string(),
        revision,
    };
    transaction.commit().await?;
    Ok((acknowledgment, applied))
}

/// The plan index of the item of `item` in `attempt`, and whether the change
/// identified by `save`, based on `revision` and recorded in the trail as
/// `kind`, applies to it: a change applied before does not; another is refused
/// unless the attempt is in progress, or, but for a submission, was suspended
/// by a client without a reason within [`GIVEN_BEFORE_SUSPENSION`], and the
/// change is based on the item's current revision. The trail tells a change applied before,
/// whatever revision it states: a page opened again states the one it finds.
/// It is not read for an item no change was made to.
pub(super) async fn applies<P: Following>(
    transaction: &mut Transaction,
    attempt: &AttemptSession<P>,
    (kind, item): (TrailKind, &ItemKey),
    (save, revision): (&str, i32),
) -> Result<(usize, bool), ApiError> {
    let index = item_index(attempt, item)?;
    if attempt.revision(index).is_some_and(|revision| revision > 0)
        && trail::holds(transaction, attempt.record.id, (kind, Some(item)), save).await?
    {
        return Ok((index, false));
    }
    let is_late = attempt.record.state == AttemptState::Suspended
        && matches!(kind, TrailKind::ResponseSaved)
        && trail::suspended_by_client(transaction, attempt.record.id)
            .await?
            .is_some_and(|at| attempt.record.now - at <= GIVEN_BEFORE_SUSPENSION);
    if !is_late {
        attempt.require_in_progress()?;
    }
    require_revision(attempt, item, index, revision)?;
    Ok((index, true))
}

/// The bytes counted for `responses`, each in the JSON binding: those of its
/// JSON, and [`VALUE_BYTES`] for each value that a list or a record holds.
pub(super) fn counted_bytes<'a>(responses: impl Iterator<Item = &'a Value>) -> i64 {
    fn listed(value: &Value) -> usize {
        match value {
            Value::Array(values) => values.len() + values.iter().map(listed).sum::<usize>(),
            Value::Object(members) => members.values().map(listed).sum(),
            _ => 0,
        }
    }
    let bytes: usize = responses
        .map(|response| response.to_string().len() + listed(response) * VALUE_BYTES)
        .sum();
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

/// The refusal of responses longer than an attempt may hold.
pub(super) fn responses_too_long() -> ApiError {
    ApiError::new(
        Code::InvalidResponse,
        format!(
            "the responses of the attempt would take more than {MAX_RESPONSE_BYTES} bytes together, \
             each value of a list or a record counted as {VALUE_BYTES} more"
        ),
    )
}

/// Refuses `revision` unless it is the current one of the item at `index`.
fn require_revision<P: Following>(
    attempt: &AttemptSession<P>,
    key: &ItemKey,
    index: usize,
    revision: i32,
) -> Result<(), ApiError> {
    let current = attempt.revision(index).ok_or_else(|| item_not_open(key))?;
    if revision == current {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::StaleRevision,
            format!("the change is based on revision {revision} of {key}, whose current revision is {current}"),
        )
        .with_current_revision(current))
    }
}

/// The bytes counted for the responses of the item of `item`.
fn response_bytes<P: Following>(
    attempt: &AttemptSession<P>,
    item: &ItemKey,
) -> Result<i64, ApiError> {
    let (content, session) = attempt.item(item)?;
    let responses = recorded::responses(content.item(), &session);
    Ok(counted_bytes(responses.values()))
}

/// Counts a change of the responses of `item`, which took `before` bytes,
/// among those of the attempt.
///
/// # Errors
///
/// Refuses a change that makes the responses longer than
/// [`MAX_RESPONSE_BYTES`] allows (`invalid_response`); one that makes them
/// shorter is never refused.
fn count_response_bytes<P: Following>(
    attempt: &mut AttemptSession<P>,
    item: &ItemKey,
    before: i64,
) -> Result<(), ApiError> {
    let grown = response_bytes(attempt, item)? - before;
    let held = &mut attempt.record.response_bytes;
    *held += grown;
    if grown > 0 && *held > MAX_RESPONSE_BYTES {
        return Err(responses_too_long());
    }
    Ok(())
}
