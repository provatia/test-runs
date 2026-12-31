//! The silences of attempts in progress: the times in which nothing was heard
//! of a candidate, whose page is closed, whose computer is dead, or whose
//! network is gone (`specs/kernel/attempts` "Attempt that is not heard of").
//!
//! Each instance keeps in memory when it heard an attempt, and writes it for
//! all of them together, so that no candidate's request writes or waits for
//! it. The entry of the activity trail that ends a silence tells since when it
//! was: that of the candidate heard again, or of the suspension or the end
//! that came first.

use std::collections::{BTreeMap, HashMap};
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use provatia_service::log;
use provatia_service::transactions::{LEAST_LATER, unless_server_gone};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use tokio::time::Instant;
use uuid::Uuid;

use super::trail::TrailKind;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::events::EventActor;
use crate::id::{AttemptId, TenantId};

/// How often an instance writes what it has heard: with the 60 seconds that a
/// page lets pass at most from when it counts as heard (`docs/kernel.md`
/// "Candidates cut off"), less than the 90 that make a silence
/// (`migrations/0017_silences.sql`).
const WRITE_INTERVAL: Duration = Duration::from_secs(20);

/// The tokens that an instance keeps at most until it writes, since whoever
/// sends more than it can verify may send what is none: some 15 MB where each
/// names another tenant. Chosen: about as many as it has candidates.
const MAX_TOKENS: usize = 20_000;

/// The attempts that one transaction writes at most, so that it holds its
/// locks briefly. Chosen, not measured.
const MAX_WRITTEN_AT_ONCE: usize = 1_000;

/// The attempts whose return is recorded in one transaction, which locks them:
/// the request of a candidate waited a tenth of a second at most as 10,000
/// were recorded.
const MAX_RETURNED_AT_ONCE: usize = 100;

/// The silences that the event of an attempt's completion lists at most. An
/// attempt that is open for weeks may have thousands, all of which its trail
/// holds. Chosen, not measured.
const MAX_TOLD: i64 = 100;

/// What this instance has heard since it last wrote it. Copies share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Heard(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    by_tenant: HashMap<TenantId, BTreeMap<Sender, Moments>>,
    tokens: usize,
}

/// Whom a request came from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sender {
    /// The candidate of the attempt.
    Candidate(AttemptId),
    /// Whoever holds the candidate session token of this digest, whose request
    /// was refused, since the instance was too busy.
    Holder(Vec<u8>),
}

/// When a sender was heard first and last since that was last written.
#[derive(Debug, Clone, Copy)]
struct Moments {
    first: Instant,
    last: Instant,
}

impl Heard {
    /// Notes that `sender` sent a request to `tenant`. One refused counts as
    /// heard for as long as it is asked to wait at least.
    pub(super) fn note(&self, tenant: TenantId, sender: Sender) {
        let now = Instant::now();
        let last = match sender {
            Sender::Candidate(_) => now,
            Sender::Holder(_) => now + LEAST_LATER,
        };
        let moments = Moments { first: now, last };
        self.held().add(tenant, sender, moments);
    }

    /// Keeps what was heard of `senders` and not written, for the next time.
    fn keep(&self, tenant: TenantId, senders: Vec<(Sender, Moments)>) {
        let mut held = self.held();
        for (sender, moments) in senders {
            held.add(tenant, sender, moments);
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Held {
    fn add(&mut self, tenant: TenantId, sender: Sender, heard: Moments) {
        let noted = self.by_tenant.get_mut(&tenant);
        if let Some(moments) = noted.and_then(|noted| noted.get_mut(&sender)) {
            moments.first = moments.first.min(heard.first);
            moments.last = moments.last.max(heard.last);
            return;
        }
        if matches!(sender, Sender::Holder(_)) {
            if self.tokens == MAX_TOKENS {
                return;
            }
            self.tokens += 1;
        }
        let noted = self.by_tenant.entry(tenant).or_default();
        noted.insert(sender, heard);
    }
}

/// Writes to `database` what this instance has heard, every
/// [`WRITE_INTERVAL`] for as long as it is polled: first of whom it heard,
/// and then who was connected again, since that may be a whole examination
/// whose network is back. What could not be written, which is logged, is
/// written the next time.
pub(crate) async fn keep_writing(database: Database, heard: Heard) {
    loop {
        tokio::time::sleep(WRITE_INTERVAL).await;
        let taken = mem::take(&mut *heard.held());
        let mut by_tenant: Vec<_> = taken.by_tenant.into_iter().collect();
        // Last those with tokens alone, which may name no tenant that is.
        by_tenant.sort_by_key(|(_, senders)| senders.keys().next().cloned());
        let mut returned = Vec::new();
        for (tenant, senders) in by_tenant {
            let mut senders = senders.into_iter().peekable();
            while senders.peek().is_some() {
                let together: Vec<_> = senders.by_ref().take(MAX_WRITTEN_AT_ONCE).collect();
                match unless_server_gone(write(&database, tenant, &together)).await {
                    Ok(cut_off) if cut_off.is_empty() => {}
                    Ok(cut_off) => returned.push((tenant, together, cut_off)),
                    Err(error) => {
                        warn(tenant, &error);
                        heard.keep(tenant, together);
                    }
                }
            }
        }
        for (tenant, together, cut_off) in returned {
            for part in cut_off.chunks(MAX_RETURNED_AT_ONCE) {
                if let Err(error) = unless_server_gone(reconnect(&database, tenant, part)).await {
                    warn(tenant, &error);
                    heard.keep(tenant, together);
                    break;
                }
            }
        }
    }
}

/// Logs that what was heard of candidates of `tenant` was not written.
fn warn(tenant: TenantId, error: &sqlx::Error) {
    log::warning(
        "when candidates were last heard of was not written",
        [
            ("tenant", json!(tenant)),
            ("error", json!(log::chain(error))),
        ],
    );
}

/// An attempt that was cut off, with when it was heard again first and last.
type Returned = (Uuid, OffsetDateTime, OffsetDateTime);

/// Writes when the attempts of `senders`, of `tenant`, were heard, but for
/// those that were cut off before, which it returns.
async fn write(
    database: &Database,
    tenant: TenantId,
    senders: &[(Sender, Moments)],
) -> Result<Vec<Returned>, sqlx::Error> {
    let now = Instant::now();
    // Less than nothing where it lies ahead.
    let ago = |moment: Instant| (now - moment).as_secs_f64() - (moment - now).as_secs_f64();
    let (first, last): (Vec<f64>, Vec<f64>) = senders
        .iter()
        .map(|(_, heard)| (ago(heard.first), ago(heard.last)))
        .unzip();
    let (attempts, digests): (Vec<Option<Uuid>>, Vec<Option<&[u8]>>) = senders
        .iter()
        .map(|(sender, _)| match sender {
            Sender::Candidate(attempt) => (Some(attempt.uuid()), None),
            Sender::Holder(digest) => (None, Some(digest.as_slice())),
        })
        .unzip();
    let mut transaction = tenant_transaction(database, tenant).await?;
    // The rows are locked in order, so that no two instances wait for each
    // other. A row that a crash of the server took is written anew, and none
    // of an attempt that has ended; one that ends in this very moment may
    // keep a row, which nothing reads.
    let cut_off = sqlx::query_as(
        "WITH noted AS (
             SELECT coalesce(noted.attempt_id, token.attempt_id) AS attempt_id,
                    min(moment - make_interval(secs => first)) AS first,
                    max(moment - make_interval(secs => last)) AS last
             FROM provatia_time(),
                  unnest($1::uuid[], $2::bytea[], $3::float8[], $4::float8[])
                      AS noted (attempt_id, digest, first, last)
                  LEFT JOIN candidate_session_tokens token
                         ON token.token_digest = noted.digest AND token.expires_at > now()
             GROUP BY 1
         ), held AS (
             SELECT attempt_id, first, last,
                    provatia_silence(heard_at, first) IS NOT NULL AS was_cut_off
             FROM noted JOIN heard_attempts heard USING (attempt_id)
             ORDER BY attempt_id FOR UPDATE OF heard
         ), written AS (
             UPDATE heard_attempts heard SET heard_at = greatest(heard.heard_at, held.last)
             FROM held WHERE heard.attempt_id = held.attempt_id AND NOT was_cut_off
         ), missing AS (
             INSERT INTO heard_attempts (tenant_id, attempt_id, heard_at)
             SELECT tenant_id, attempt_id, last
             FROM noted JOIN attempts USING (attempt_id)
             WHERE state <> 'completed' AND attempt_id NOT IN (SELECT attempt_id FROM held)
             ORDER BY attempt_id
             ON CONFLICT DO NOTHING
         )
         SELECT attempt_id, first, last FROM held WHERE was_cut_off",
    )
    .bind(attempts)
    .bind(digests)
    .bind(first)
    .bind(last)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(cut_off)
}

/// Writes when each of `returned`, attempts of `tenant` of which nothing had
/// been heard, was heard again, and records it in the trail of one in
/// progress. What came first, a suspension or the end, has told of the
/// silence.
async fn reconnect(
    database: &Database,
    tenant: TenantId,
    returned: &[Returned],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = returned.iter().map(|(attempt, ..)| *attempt).collect();
    let (first, last): (Vec<_>, Vec<_>) = returned
        .iter()
        .map(|(_, first, last)| (*first, *last))
        .unzip();
    let mut transaction = tenant_transaction(database, tenant).await?;
    // Locked by a statement of its own, so that the next one sees what the
    // changes it waited for have written.
    sqlx::query("SELECT FROM attempts WHERE attempt_id = ANY($1) ORDER BY attempt_id FOR UPDATE")
        .bind(&attempts)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "WITH silent AS (
             SELECT tenant_id, attempt_id, first, last,
                    CASE WHEN state = 'in_progress' THEN provatia_silence(heard_at, first) END
                        AS last_heard_at
             FROM unnest($1::uuid[], $2::timestamptz[], $3::timestamptz[])
                      AS returned (attempt_id, first, last)
                  JOIN attempts USING (attempt_id)
                  JOIN heard_attempts heard USING (tenant_id, attempt_id)
         ), told AS (
             INSERT INTO attempt_trail
                 (tenant_id, attempt_id, sequence, kind, actor, occurred_at, last_heard_at)
             SELECT tenant_id, attempt_id,
                    (SELECT coalesce(max(sequence), 0) + 1 FROM attempt_trail trail
                     WHERE trail.attempt_id = silent.attempt_id),
                    $4, $5, first, last_heard_at
             FROM silent WHERE last_heard_at IS NOT NULL
         )
         UPDATE heard_attempts heard SET heard_at = greatest(heard.heard_at, silent.last)
         FROM silent WHERE heard.attempt_id = silent.attempt_id",
    )
    .bind(&attempts)
    .bind(first)
    .bind(last)
    .bind(TrailKind::Reconnected)
    .bind(EventActor::Candidate.stored().0)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// Counts the silence of `attempt` from `at` on, when its time begins to run,
/// as it is started or resumed.
pub(super) async fn begin(
    transaction: &mut Transaction,
    (tenant, attempt): (TenantId, AttemptId),
    at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO heard_attempts AS heard (tenant_id, attempt_id, heard_at) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id, attempt_id)
             DO UPDATE SET heard_at = greatest(heard.heard_at, excluded.heard_at)",
    )
    .bind(tenant)
    .bind(attempt)
    .bind(at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Since when nothing had been heard of `attempt` at `at`, where it was cut
/// off and is stored as in progress, which the change that ends the silence
/// has yet to write.
pub(super) async fn read(
    transaction: &mut Transaction,
    attempt: AttemptId,
    at: OffsetDateTime,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let read: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
        "SELECT provatia_silence(heard_at, $2)
         FROM heard_attempts heard JOIN attempts USING (tenant_id, attempt_id)
         WHERE attempt_id = $1 AND state = 'in_progress' FOR UPDATE OF heard",
    )
    .bind(attempt)
    .bind(at)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(read.flatten())
}

/// As [`read`], of `attempt`, which ends at `at`, and of which nothing is
/// written any more.
pub(super) async fn end(
    transaction: &mut Transaction,
    attempt: AttemptId,
    at: OffsetDateTime,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let read: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
        "DELETE FROM heard_attempts heard USING attempts
         WHERE heard.attempt_id = $1 AND attempts.tenant_id = heard.tenant_id
           AND attempts.attempt_id = heard.attempt_id
         RETURNING CASE WHEN state = 'in_progress' THEN provatia_silence(heard_at, $2) END",
    )
    .bind(attempt)
    .bind(at)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(read.flatten())
}

/// A time in which nothing was heard of a candidate, as the event of the
/// attempt's completion gives it.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct Silence {
    #[serde(with = "time::serde::rfc3339")]
    last_heard_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ended_at: OffsetDateTime,
    /// Whether the candidate's own request ended it.
    heard_again: bool,
}

/// The silences that the trail of `attempt` holds, in order, the
/// [`MAX_TOLD`] longest where there are more.
pub(super) async fn list(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<Vec<Silence>, sqlx::Error> {
    sqlx::query_as(
        "SELECT * FROM (
             SELECT last_heard_at, occurred_at AS ended_at, actor = 'candidate' AS heard_again
             FROM attempt_trail
             WHERE attempt_id = $1 AND last_heard_at IS NOT NULL
             ORDER BY occurred_at - last_heard_at DESC LIMIT $2
         ) AS longest ORDER BY last_heard_at",
    )
    .bind(attempt)
    .bind(MAX_TOLD)
    .fetch_all(&mut **transaction)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn what_was_not_written_is_kept_with_what_was_heard_meanwhile() {
        let (heard, tenant) = (Heard::default(), TenantId::generate());
        let [silent, asking] = [(); 2].map(|()| Sender::Candidate(AttemptId::generate()));
        let began = Instant::now();
        heard.note(tenant, silent.clone());
        heard.note(tenant, asking.clone());
        let mut taken = mem::take(&mut *heard.held());
        tokio::time::advance(WRITE_INTERVAL).await;
        heard.note(tenant, asking.clone());

        let taken = taken.by_tenant.remove(&tenant).expect("both");
        heard.keep(tenant, taken.into_iter().collect());

        let held = &heard.held().by_tenant[&tenant];
        let moments = |sender| (held[sender].first - began, held[sender].last - began);
        assert_eq!(moments(&silent), (Duration::ZERO, Duration::ZERO));
        assert_eq!(moments(&asking), (Duration::ZERO, WRITE_INTERVAL));
    }

    #[test]
    fn no_more_tokens_are_kept_than_an_instance_has_candidates() {
        let heard = Heard::default();
        for number in 0..=MAX_TOKENS {
            let digest = number.to_be_bytes().to_vec();
            heard.note(TenantId::generate(), Sender::Holder(digest));
        }
        let tenant = TenantId::generate();
        heard.note(tenant, Sender::Candidate(AttemptId::generate()));

        let held = heard.held();
        assert_eq!(
            held.by_tenant.values().map(BTreeMap::len).sum::<usize>(),
            MAX_TOKENS + 1
        );
        assert_eq!(held.by_tenant[&tenant].len(), 1);
    }
}
