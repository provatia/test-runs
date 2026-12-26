//! Following the kernel: each instance reads the event log of each
//! organisation's tenant after the position the organisation's events have
//! been applied up to. For a page of those it acts on, `effects` asks the
//! kernel what they need, and `applying` applies them in a transaction that
//! also advances that position, so that an event read twice, or by two
//! instances, has one effect. The module owns the table `kernel_positions`.
//!
//! When the kernel no longer holds the events after the position, as once
//! the platform was stopped for longer than it keeps them, `recovery` reads
//! what they said from the kernel's resources.

mod applying;
mod effects;
mod recovery;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use provatia_kernel_client::{EventPosition, EventQuery, EventType, EventWait};
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use tokio::task::JoinSet;

use self::applying::{apply, opened};
use self::effects::effects;
use crate::database::Database;
use crate::examinations;
use crate::id::OrganizationId;
use crate::kernel::descriptions::Descriptions;
use crate::kernel::numbering::Numberings;
use crate::kernel::{Kernel, Tenant, TenantError};
use crate::metrics::{Lag, Lags, log_unmeasured};
use crate::organizations;
use crate::results::releases;

/// How often an instance reads the organisations, to follow one created
/// since. A command creates an organisation, and its first examination is
/// published later, so the 10 seconds delay nothing an organisation's
/// events bring about.
const ORGANIZATIONS_READ_INTERVAL: Duration = Duration::from_secs(10);

/// The first wait after a read or an application that failed; each further
/// failure doubles it, up to [`MAX_RETRY_DELAY`].
const MIN_RETRY_DELAY: Duration = Duration::from_secs(1);

/// The longest wait after a failure, and the wait after each read of an
/// organisation that is suspended in the kernel.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

/// The event types the assessment platform acts on.
const FOLLOWED: [EventType; 7] = [
    EventType::AttemptCompleted,
    EventType::CandidateRemoved,
    EventType::DeliveryClosed,
    EventType::DeliveryDeleted,
    EventType::DeliveryRescored,
    EventType::ResultFinalized,
    EventType::ResultRevised,
];

/// What following needs.
#[derive(Debug, Clone)]
pub struct Following {
    /// The database, with its outbox.
    pub database: Database,
    /// The kernel.
    pub kernel: Kernel,
    /// The descriptions of content the instance keeps.
    pub descriptions: Arc<Descriptions>,
    /// The numbers of the items of tests the instance keeps.
    pub numberings: Arc<Numberings>,
    /// How far behind each organisation's event log the last read was.
    pub lags: Lags,
}

/// Follows the kernel for each organisation until aborted, reading them again
/// every [`ORGANIZATIONS_READ_INTERVAL`], and stops following one removed; the
/// followers stop with this task.
pub async fn follow_every_organization(following: Following) {
    // Each follower is alone in its set, which ends it when it is dropped.
    let mut followers: HashMap<OrganizationId, JoinSet<()>> = HashMap::new();
    loop {
        match unless_server_gone(organizations::list(following.database.pool())).await {
            Ok(listed) => {
                let listed: HashSet<OrganizationId> = listed
                    .into_iter()
                    .map(|organization| organization.id)
                    .collect();
                followers.retain(|organization, follower| {
                    // It ends by itself after a panic alone, and begins anew.
                    let ended = follower.try_join_next().and_then(Result::err);
                    if let Some(error) = &ended {
                        log::error(
                            "following the kernel ended in a panic",
                            [
                                ("organization", json!(organization.to_string())),
                                ("error", json!(log::chain(error))),
                            ],
                        );
                    }
                    ended.is_none() && listed.contains(organization)
                });
                for organization in listed {
                    followers.entry(organization).or_insert_with(|| {
                        JoinSet::from_iter([follow(following.clone(), organization)])
                    });
                }
            }
            Err(error) => log_unmeasured("the organisations cannot be read", &error),
        }
        tokio::time::sleep(ORGANIZATIONS_READ_INTERVAL).await;
    }
}

/// Follows the kernel for `organization` until aborted, waiting after each
/// failure, which is logged, longer the more follow one another. When a
/// reader kept from an earlier read fails, the read is repeated at once with
/// one made anew, whose failure is logged: the organisation's API credential
/// may have been replaced since. The suspension of the organisation in the
/// kernel is no failure: it is logged once, and the lag, which would grow
/// until the reinstatement, is forgotten.
async fn follow(following: Following, organization: OrganizationId) {
    let lag = following.lags.of(organization);
    let mut delay = MIN_RETRY_DELAY;
    let mut kept = None;
    let mut is_suspended = false;
    loop {
        let is_kept = kept.is_some();
        // A page's effects are a large future, kept on the heap.
        let reading = Box::pin(read_and_apply(&following, &lag, organization, kept.take()));
        match unless_server_gone(reading).await {
            Ok(reader) => {
                kept = reader;
                delay = MIN_RETRY_DELAY;
                is_suspended = false;
            }
            Err(error) if error.is_suspension() => {
                lag.forget();
                if !is_suspended {
                    log::info(
                        "the organisation is suspended in the kernel, and followed again once it is reinstated",
                        [("organization", json!(organization.to_string()))],
                    );
                }
                is_suspended = true;
                tokio::time::sleep(MAX_RETRY_DELAY).await;
            }
            Err(_) if is_kept => {}
            Err(error) => {
                log::warning(
                    "following the kernel failed",
                    [
                        ("organization", json!(organization.to_string())),
                        ("error", json!(log::chain(&error))),
                    ],
                );
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(MAX_RETRY_DELAY);
            }
        }
    }
}

/// What the event log of an organisation's tenant is read with, kept from
/// one read to the next, so that a log with no event costs the database
/// nothing.
struct Reader {
    /// The organisation, with a client that carries its API credential.
    tenant: Tenant,
    /// The position up to which the organisation's events are applied.
    position: Option<EventPosition>,
}

impl Reader {
    /// The reader of the log of `organization`, from where its events are
    /// applied.
    async fn load(
        following: &Following,
        organization: OrganizationId,
    ) -> Result<Self, TenantError> {
        let database = following.database.clone();
        let tenant = Tenant::new(database, following.kernel.clone(), organization);
        let position = tenant.read(load).await?;
        tenant.client().await?;
        Ok(Self { tenant, position })
    }
}

/// Reads a page of the events of `organization` with `reader`, or one made
/// anew, waiting for an event when none follows, applies them in one
/// transaction, and returns the reader of the next page; `None` when another
/// instance has moved the position since, so that the next read starts from
/// where that instance has got to. When the kernel fails for an event, those
/// before it are applied, and the rest are read again.
async fn read_and_apply(
    following: &Following,
    lag: &Lag,
    organization: OrganizationId,
    reader: Option<Reader>,
) -> Result<Option<Reader>, TenantError> {
    let Reader { tenant, position } = match reader {
        Some(reader) => reader,
        None => Reader::load(following, organization).await?,
    };
    let client = tenant.client().await?;
    let query = EventQuery {
        after: position.as_ref(),
        types: &FOLLOWED,
        wait: EventWait::MAX,
    };
    let page = match client.read_events(&query).await {
        Ok(page) => page,
        Err(error) => {
            let (Some(expired), Some(latest)) = (&position, error.position_to_go_on_after()) else {
                return Err(error.into());
            };
            recovery::read_again(following, &tenant, (expired, latest)).await?;
            return Ok(None);
        }
    };
    // Read up to the log's end when the page is empty, and otherwise up
    // to the first event it returned.
    let first = page.data.first();
    #[expect(
        clippy::disallowed_methods,
        reason = "the lag is counted from the time the kernel gives an event, which this database does not keep"
    )]
    lag.record(first.map_or_else(OffsetDateTime::now_utc, |event| event.occurred_at));
    let (effects, failure) = effects(following, &tenant, &page.data).await?;
    // A read that skips events of types not followed moves the position on
    // past the last event it returned.
    let read = if effects.len() == page.data.len() {
        Some(page.position)
    } else {
        effects
            .len()
            .checked_sub(1)
            .map(|last| page.data[last].position.clone())
    };
    let moved = read.filter(|read| Some(read) != position.as_ref());
    if let Some(read) = &moved
        && !apply(&tenant, (position.as_ref(), read), &effects).await?
    {
        // What the candidates of a first release read may have changed, and
        // the policy given for it may be the last the kernel took.
        for examination in opened(&effects).into_keys() {
            let found = tenant
                .read(async |transaction| examinations::load(transaction, examination).await)
                .await?;
            if let Some(delivery) = found.and_then(|found| found.delivery) {
                let of = (examination, &delivery, false);
                releases::open_review_policy(&tenant, of).await?;
            }
        }
        return Ok(None);
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(Some(Reader {
            tenant,
            position: moved.or(position),
        })),
    }
}

/// The position up to which the events of the organisation `transaction`
/// acts for have been applied, `None` before the first.
async fn load(transaction: &mut PgConnection) -> Result<Option<EventPosition>, sqlx::Error> {
    let position: Option<String> = sqlx::query_scalar("SELECT position FROM kernel_positions")
        .fetch_optional(transaction)
        .await?;
    Ok(position.map(EventPosition::from))
}

/// Moves the position of `organization` from `from` to `to`, and whether
/// it was at `from`: when another instance has moved it, this one has
/// nothing to apply, and the transaction is to be dropped.
async fn update(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    from: Option<&EventPosition>,
    to: &EventPosition,
) -> Result<bool, sqlx::Error> {
    let moved = match from {
        None => {
            sqlx::query(
                "INSERT INTO kernel_positions (organization_id, position) VALUES ($1, $2)
                 ON CONFLICT (organization_id) DO NOTHING",
            )
            .bind(organization)
            .bind(to.as_str())
            .execute(transaction)
            .await?
        }
        Some(from) => {
            sqlx::query(
                "UPDATE kernel_positions SET position = $2, advanced_at = now()
                 WHERE organization_id = $1 AND position = $3",
            )
            .bind(organization)
            .bind(to.as_str())
            .bind(from.as_str())
            .execute(transaction)
            .await?
        }
    };
    Ok(moved.rows_affected() == 1)
}
