//! Connections to the kernel's database, its schema, advisory locks, and the
//! notifications of the changes committed on it.

pub(crate) mod locks;
pub(crate) mod notifications;

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use opentelemetry::trace::{SpanKind, Status, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::{self, LONGEST_SILENCE, uninterrupted};
use provatia_service::{Background, ServiceDatabase, pool_options, within};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::sync::futures::Notified;
use tokio::sync::{Notify, Semaphore};

use provatia_service::notifications::{Outbox, Waiting, listen};

use self::notifications::Subject;
use crate::configuration::CAT_CREDENTIAL_KEYS;
use crate::id::TenantId;

/// The kernel's database, as this release holds it.
pub static DATABASE: ServiceDatabase = ServiceDatabase {
    migrator: sqlx::migrate!("./migrations"),
    migrate: "provatia-kernel migrate",
    keys: CAT_CREDENTIAL_KEYS,
};

/// The database: a pool of connections to it, and what the instance keeps of
/// it whichever pool reaches it. Copies share both.
#[derive(Clone, Debug)]
pub struct Database {
    pool: PgPool,
    shared: Arc<Shared>,
}

impl Database {
    /// The database of `pool`, with an outbox of its own.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the outbox's connection cannot be
    /// opened.
    pub async fn new(pool: PgPool) -> Result<Self, sqlx::Error> {
        let shared = Shared {
            outbox: Outbox::open(&pool).await?,
            waiting: Arc::default(),
            queued: Notify::new(),
            overdue_turns: Semaphore::new(1),
        };
        Ok(Self {
            pool,
            shared: Arc::new(shared),
        })
    }

    /// Starts listening for the changes committed on the database, returning
    /// once a connection listens.
    ///
    /// # Errors
    ///
    /// Returns why none listens.
    pub(crate) async fn listen(&self) -> Result<Background, sqlx::Error> {
        let waiting = Arc::clone(&self.shared.waiting);
        listen(&self.pool, Subject::CHANNELS, waiting).await
    }

    /// The pool of connections to the database.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The requests waiting for changes committed on the database, which
    /// [`Database::listen`] wakes.
    pub(crate) fn waiting(&self) -> &Waiting<Subject> {
        &self.shared.waiting
    }

    /// Completes once a transaction of this instance that queued a call to a
    /// CAT engine commits after this call.
    pub(crate) fn queued(&self) -> Notified<'_> {
        self.shared.queued.notified()
    }

    /// The turn of a waiting request to apply a time limit of its attempt
    /// that is overdue: one request at a time, so that where many limits
    /// elapse together their requests take no more of the pool than one
    /// worker does.
    pub(crate) fn overdue_turns(&self) -> &Semaphore {
        &self.shared.overdue_turns
    }

    /// The database through a pool of its own of at most `connections`,
    /// opened when first used, so that what uses it never waits behind the
    /// requests that hold this one's.
    pub(crate) fn with_own_pool(&self, connections: u32) -> Self {
        Self {
            pool: pool_options()
                .max_connections(connections)
                .connect_lazy_with(PgConnectOptions::clone(&self.pool.connect_options())),
            shared: Arc::clone(&self.shared),
        }
    }
}

/// A transaction of the kernel, observed: it is a span of the current trace,
/// ended when it commits or is dropped. It dereferences to its connection, on
/// which statements run.
pub struct Transaction {
    inner: transactions::Transaction,
    observation: Observation,
    /// What the instance keeps of the database it is on.
    shared: Arc<Shared>,
    /// The subjects to notify once the transaction commits.
    notifications: Vec<Subject>,
    /// Whether it queued a call to a CAT engine.
    queued: bool,
}

impl Transaction {
    /// Notifies a change to `subject` once the transaction commits, and not
    /// if it does not.
    pub(crate) fn notify_after_commit(&mut self, subject: Subject) {
        self.notifications.push(subject);
    }

    /// Has the instance's worker of the calls to CAT engines look for one to
    /// claim once the transaction, which queued one, commits. The workers of
    /// the others find it at their next look, should this one have enough to
    /// do.
    pub(crate) fn wake_worker_after_commit(&mut self) {
        self.queued = true;
    }

    /// Has the transaction act for `tenant` from here on, as one that
    /// [`tenant_transaction`] opens does, for work on several tenants that
    /// takes effect as one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn act_for(&mut self, tenant: TenantId) -> Result<(), sqlx::Error> {
        sqlx::raw_sql(AssertSqlSafe(acting(Role::Tenant, Some(tenant))))
            .execute(&mut **self)
            .await?;
        Ok(())
    }

    /// Commits the transaction and, once it has committed, sends the
    /// notifications it gathered. A commit that gathered some runs to its
    /// end though the request that made it is dropped, as when its client
    /// leaves: a change committed unannounced would wake no waiting request.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the commit fails.
    pub async fn commit(self) -> Result<(), sqlx::Error> {
        if self.notifications.is_empty() {
            return self.commit_and_notify().await;
        }
        uninterrupted(self.commit_and_notify()).await
    }

    /// Opens a transaction on `database` by `beginning`, which takes `role`
    /// and names `tenant`, if given, in the setting `provatia.tenant`, in one
    /// round trip.
    async fn begin(
        database: &Database,
        beginning: &'static str,
        role: Role,
        tenant: Option<TenantId>,
    ) -> Result<Self, sqlx::Error> {
        let name = database
            .pool
            .connect_options()
            .get_database()
            .unwrap_or_default()
            .to_owned();
        let attribute = tenant.map(|tenant| KeyValue::new("provatia.tenant", tenant.to_string()));
        let observation = Observation::start(name, role, attribute);
        let opening = format!("{beginning}; {}", acting(role, tenant));
        let inner =
            transactions::Transaction::begin(&database.pool, AssertSqlSafe(opening)).await?;
        Ok(Self {
            inner,
            observation,
            shared: Arc::clone(&database.shared),
            notifications: Vec::new(),
            queued: false,
        })
    }

    async fn commit_and_notify(self) -> Result<(), sqlx::Error> {
        let Self {
            inner,
            mut observation,
            shared,
            notifications,
            queued,
        } = self;
        // It may run in a task of its own, where the silence of the request is
        // not heard.
        let committed = within(LONGEST_SILENCE, inner.commit()).await;
        observation.outcome = if committed.is_ok() {
            Outcome::Commit
        } else {
            Outcome::Error
        };
        if committed.is_ok() {
            shared.outbox.send(notifications);
            if queued {
                shared.queued.notify_waiters();
            }
        }
        committed
    }
}

impl fmt::Debug for Transaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transaction").finish_non_exhaustive()
    }
}

impl Deref for Transaction {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        &self.inner
    }
}

impl DerefMut for Transaction {
    fn deref_mut(&mut self) -> &mut PgConnection {
        &mut self.inner
    }
}

/// The statement with which a transaction takes `role` and names `tenant`, if
/// given, in the setting `provatia.tenant`: built from the name of a role and
/// the digits of a UUID.
fn acting(role: Role, tenant: Option<TenantId>) -> String {
    let named = tenant.map_or_else(String::new, |tenant| {
        format!(
            "; SET LOCAL provatia.tenant = '{}'",
            tenant.uuid().hyphenated()
        )
    });
    format!("SET LOCAL ROLE {}{named}", role.name())
}

/// Opens a transaction that acts for `tenant`: it takes the role
/// `provatia_tenant` and names the tenant in the setting `provatia.tenant`,
/// so that row-level security limits every statement to that tenant's rows.
/// Whatever else reads or writes a tenant's data takes the same role and
/// setting: `tenant_snapshot`, and `Transaction::act_for`.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn tenant_transaction(
    database: &Database,
    tenant: TenantId,
) -> Result<Transaction, sqlx::Error> {
    Transaction::begin(database, "BEGIN", Role::Tenant, Some(tenant)).await
}

/// Opens a transaction that reads the data of `tenant`, each statement of
/// which sees the database as the first one did, whatever commits meanwhile.
/// That holds for the notes that instances serve too: 10 seconds after the
/// first statement the kernel's time may fail, so it is read at once.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub(crate) async fn tenant_snapshot(
    database: &Database,
    tenant: TenantId,
) -> Result<Transaction, sqlx::Error> {
    let beginning = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";
    Transaction::begin(database, beginning, Role::Tenant, Some(tenant)).await
}

/// The kernel's time (`migrations/0016_outages.sql`), for work that reads no
/// row to bring it along.
pub(crate) async fn read_time(
    transaction: &mut Transaction,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar("SELECT moment FROM provatia_time()")
        .fetch_one(&mut **transaction)
        .await
}

/// Where the work of a request on a tenant's data begins: a transaction
/// opened on the database, or one the request has opened already, as a
/// candidate's request does to verify its token in the transaction of its
/// work.
pub(crate) enum Opening<'a> {
    Database(&'a Database),
    Opened(Transaction, &'a Database),
}

impl<'a> Opening<'a> {
    /// The database the work is on.
    pub(crate) fn database(&self) -> &'a Database {
        match self {
            Self::Database(database) | Self::Opened(_, database) => database,
        }
    }

    /// The transaction, acting for `tenant`, and the database it is on.
    ///
    /// # Errors
    ///
    /// Returns the database's error when a transaction cannot be opened.
    pub(crate) async fn begin(
        self,
        tenant: TenantId,
    ) -> Result<(Transaction, &'a Database), sqlx::Error> {
        match self {
            Self::Database(database) => Ok((tenant_transaction(database, tenant).await?, database)),
            Self::Opened(transaction, database) => Ok((transaction, database)),
        }
    }

    /// As [`Opening::begin`], for a reading in one snapshot: the transaction
    /// is one [`tenant_snapshot`] opens, as one opened already must be.
    ///
    /// # Errors
    ///
    /// Returns the database's error when a transaction cannot be opened.
    pub(crate) async fn begin_snapshot(
        self,
        tenant: TenantId,
    ) -> Result<(Transaction, &'a Database), sqlx::Error> {
        match self {
            Self::Database(database) => Ok((tenant_snapshot(database, tenant).await?, database)),
            Self::Opened(transaction, database) => Ok((transaction, database)),
        }
    }
}

impl<'a> From<&'a Database> for Opening<'a> {
    fn from(database: &'a Database) -> Self {
        Self::Database(database)
    }
}

/// Opens a transaction for the work of the installation, as the role
/// `provatia_directory`, which reads the names and the states of its tenants
/// and none of their data.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn directory_transaction(database: &Database) -> Result<Transaction, sqlx::Error> {
    Transaction::begin(database, "BEGIN", Role::Directory, None).await
}

/// What an instance keeps of the database once.
#[derive(Debug)]
struct Shared {
    /// Sends the notifications of the changes committed on it.
    outbox: Outbox<Subject>,
    /// The requests waiting for those changes.
    waiting: Arc<Waiting<Subject>>,
    /// Notified as a transaction that queued a call to a CAT engine
    /// commits.
    queued: Notify,
    /// Held by the waiting request that applies a time limit overdue, one
    /// at a time.
    overdue_turns: Semaphore,
}

/// The PostgreSQL role a transaction takes.
#[derive(Debug, Clone, Copy)]
enum Role {
    /// `provatia_tenant`, limited to one tenant's rows.
    Tenant,
    /// `provatia_directory`, limited to what no tenant owns.
    Directory,
}

impl Role {
    /// The role's name in PostgreSQL and in telemetry.
    fn name(self) -> &'static str {
        match self {
            Self::Tenant => "provatia_tenant",
            Self::Directory => "provatia_directory",
        }
    }
}

/// How a transaction ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Commit,
    /// It ended without a commit.
    Rollback,
    /// Its commit failed.
    Error,
}

impl Outcome {
    /// The outcome's name in telemetry.
    fn name(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::Rollback => "rollback",
            Self::Error => "error",
        }
    }
}

/// The span of a transaction, which ends when this is dropped.
struct Observation {
    trace: Context,
    outcome: Outcome,
}

impl Observation {
    fn start(database: String, role: Role, attribute: Option<KeyValue>) -> Self {
        let tracer = global::tracer(SCOPE);
        let span = tracer
            .span_builder("transaction")
            .with_kind(SpanKind::Client)
            .with_attributes(
                [
                    KeyValue::new("db.system.name", "postgresql"),
                    KeyValue::new("db.namespace", database),
                    KeyValue::new("provatia.db.role", role.name()),
                ]
                .into_iter()
                .chain(attribute),
            )
            .start_with_context(&tracer, &Context::current());
        Self {
            trace: Context::current_with_span(span),
            outcome: Outcome::Rollback,
        }
    }
}

impl Drop for Observation {
    fn drop(&mut self) {
        let span = self.trace.span();
        span.set_attribute(KeyValue::new("provatia.db.outcome", self.outcome.name()));
        if self.outcome == Outcome::Error {
            span.set_status(Status::error("the commit failed"));
        }
        span.end();
    }
}
