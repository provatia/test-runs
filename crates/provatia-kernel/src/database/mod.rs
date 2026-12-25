//! Connections to the configured databases, their schema, advisory locks,
//! and the notifications of the changes committed on them.

pub(crate) mod locks;
pub(crate) mod notifications;
pub mod schema;

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, LazyLock};
use std::time::Instant;
use std::{fmt, iter};

use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{SpanKind, Status, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::{self, LONGEST_SILENCE, uninterrupted};
use provatia_service::{Background, open_pool, pool_options, within};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use tokio::sync::futures::Notified;
use tokio::sync::{Notify, Semaphore};

use provatia_service::notifications::{Outbox, Waiting, listen};

use self::notifications::Subject;
use self::schema::{MigrationError, SchemaError};
use crate::configuration::{ConfiguredDatabase, DatabaseConfiguration, DatabaseName};
use crate::id::TenantId;

/// The connections an instance keeps to `main` for transactions on the
/// tenant directory, apart from the pool of tenant data. An operator request
/// holds a directory transaction, for its idempotency key, while it opens a
/// transaction on the tenant's database: with one pool, as many concurrent
/// operator requests as the pool holds would each hold one connection and
/// wait for another until the pool's acquire timeout. The other directory
/// transactions, such as the lookup of a tenant not cached, hold their
/// connection for one statement. The number is chosen, not measured.
const DIRECTORY_POOL_SIZE: u32 = 4;

/// The duration of each transaction, by database, role, and outcome.
static TRANSACTION_DURATION: LazyLock<Histogram<f64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .f64_histogram("provatia.db.transaction.duration")
        .with_unit("s")
        .with_description("Duration of database transactions")
        .build()
});

/// A configured database: a pool of connections to it, and what the instance
/// keeps of it whichever pool reaches it. Copies share both.
#[derive(Clone, Debug)]
pub struct Database {
    pool: PgPool,
    shared: Arc<Shared>,
}

/// What an instance keeps of a database once.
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

impl Database {
    /// The pool of connections to the database.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The requests waiting for changes committed on the database, which
    /// [`Databases::listen`] wakes.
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

/// The configured databases: `main`, which holds the tenant directory, and
/// the further databases, in order of name.
pub struct Databases {
    main: (DatabaseName, Database),
    /// `main`, through the pool of the tenant directory's transactions.
    directory: Database,
    further: Vec<(DatabaseName, Database)>,
}

impl Databases {
    /// The database that holds the tenant directory.
    #[must_use]
    pub fn main(&self) -> &Database {
        &self.main.1
    }

    /// The database `main` as the transactions on the tenant directory
    /// reach it: through a pool of `DIRECTORY_POOL_SIZE` connections of
    /// its own.
    #[must_use]
    pub fn directory(&self) -> &Database {
        &self.directory
    }

    /// The configured names of the databases, `main` first.
    pub fn names(&self) -> impl Iterator<Item = &DatabaseName> {
        self.with_names().map(|(name, _)| name)
    }

    /// Every database, `main` first.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Database> {
        self.with_names().map(|(_, database)| database)
    }

    /// The database with this name.
    #[must_use]
    pub(crate) fn named(&self, name: &DatabaseName) -> Option<&Database> {
        self.with_names()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, database)| database)
    }

    /// Connects to every database `configuration` names, keeping at most
    /// `pool_size` connections to each in its pool and one more for its
    /// outbox, and `DIRECTORY_POOL_SIZE` more to `main` for the tenant
    /// directory, and failing on the first that cannot be reached.
    ///
    /// # Errors
    ///
    /// Returns which database cannot be reached, and why.
    pub async fn connect(
        configuration: &DatabaseConfiguration,
        pool_size: u32,
    ) -> Result<Self, DatabaseConnectError> {
        let main = (
            configuration.main_database.name.clone(),
            connect(&configuration.main_database, pool_size).await?,
        );
        let directory = Database {
            pool: pool_with(&configuration.main_database, DIRECTORY_POOL_SIZE).await?,
            shared: Arc::clone(&main.1.shared),
        };
        let mut further = Vec::with_capacity(configuration.further_databases.len());
        for database in &configuration.further_databases {
            further.push((database.name.clone(), connect(database, pool_size).await?));
        }
        Ok(Self {
            main,
            directory,
            further,
        })
    }

    /// Applies to every database the migrations it lacks.
    ///
    /// # Errors
    ///
    /// Returns which database a migration failed on, and why.
    pub async fn migrate(&self) -> Result<(), MigrationError> {
        for (name, database) in self.with_names() {
            schema::migrate(&database.pool)
                .await
                .map_err(|error| MigrationError {
                    database: name.clone(),
                    error,
                })?;
        }
        Ok(())
    }

    /// Checks that this kernel may serve every database: that each holds
    /// every migration of the kernel, and later ones only if they declare it
    /// compatible.
    ///
    /// # Errors
    ///
    /// Returns the first database it may not serve, and why.
    pub async fn check_schemas(&self) -> Result<(), SchemaError> {
        for (name, database) in self.with_names() {
            schema::check(&database.pool)
                .await
                .map_err(|failure| SchemaError {
                    database: name.clone(),
                    failure,
                })?;
        }
        Ok(())
    }

    /// Starts listening on every database, returning once each connection
    /// listens, and failing on the first that cannot.
    ///
    /// # Errors
    ///
    /// Returns which database cannot be listened on, and why.
    pub(crate) async fn listen(&self) -> Result<Vec<Background>, DatabaseListenError> {
        let mut listening = Vec::with_capacity(1 + self.further.len());
        for (name, database) in self.with_names() {
            let task = listen(
                &database.pool,
                Subject::CHANNELS,
                Arc::clone(&database.shared.waiting),
            )
            .await
            .map_err(|error| DatabaseListenError {
                database: name.clone(),
                error,
            })?;
            listening.push(task);
        }
        Ok(listening)
    }

    /// The databases with their names, `main` first.
    pub(crate) fn with_names(&self) -> impl Iterator<Item = &(DatabaseName, Database)> {
        iter::once(&self.main).chain(&self.further)
    }
}

impl fmt::Debug for Databases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

/// A transaction of the kernel, observed: it is a span of the current trace
/// and a measurement of transaction durations, ended when it commits or is
/// dropped. It dereferences to its connection, on which statements run.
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
        let acting = tenant.map_or_else(String::new, |tenant| {
            format!(
                "; SET LOCAL provatia.tenant = '{}'",
                tenant.uuid().hyphenated()
            )
        });
        let opening = format!("{beginning}; SET LOCAL ROLE {}{acting}", role.name());
        // The statement is built from a constant, the name of a role, and the
        // digits of a UUID.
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
        f.debug_struct("Transaction")
            .field("database", &self.observation.database)
            .finish_non_exhaustive()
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

/// Opens a transaction that acts for `tenant`: it takes the role
/// `provatia_tenant` and names the tenant in the setting `provatia.tenant`,
/// so that row-level security limits every statement to that tenant's rows.
/// It is the only way the kernel opens a transaction on tenant data.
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

/// The kernel's time, which is PostgreSQL's clock, so that all instances
/// share it, for work that reads no row to bring it along.
pub(crate) async fn read_time(
    transaction: &mut Transaction,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar("SELECT clock_timestamp()")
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

/// Opens a transaction on the tenant directory, as the role
/// `provatia_directory`, which can read no tenant data.
///
/// # Errors
///
/// Returns the database's error when the transaction cannot be opened.
pub async fn directory_transaction(database: &Database) -> Result<Transaction, sqlx::Error> {
    Transaction::begin(database, "BEGIN", Role::Directory, None).await
}

/// The name of the unique constraint `error` violates, if it is such a
/// violation.
#[must_use]
pub(crate) fn violated_unique_constraint(error: &sqlx::Error) -> Option<&str> {
    match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => database.constraint(),
        _ => None,
    }
}

/// A configured database that cannot be connected to, which stops the
/// binary from starting.
#[derive(Debug, Error)]
#[error("database {database}: cannot connect")]
pub struct DatabaseConnectError {
    /// The configured name of the database that cannot be reached.
    pub database: DatabaseName,
    /// The connection's error, such as a refused connection or a rejected
    /// password.
    #[source]
    pub error: sqlx::Error,
}

/// A configured database on which no connection listens for notifications,
/// which stops the kernel from serving.
#[derive(Debug, Error)]
#[error("database {database}: cannot listen for notifications")]
pub struct DatabaseListenError {
    /// The configured name of the database no connection listens on.
    pub database: DatabaseName,
    /// The listening connection's error, such as a refused connection or a
    /// timeout.
    #[source]
    pub error: sqlx::Error,
}

/// Connects to `database`, keeping at most `pool_size` connections in its
/// pool, and opens its outbox.
async fn connect(
    database: &ConfiguredDatabase,
    pool_size: u32,
) -> Result<Database, DatabaseConnectError> {
    let pool = pool_with(database, pool_size).await?;
    let outbox = Outbox::open(&pool)
        .await
        .map_err(|error| DatabaseConnectError {
            database: database.name.clone(),
            error,
        })?;
    let shared = Shared {
        outbox,
        waiting: Arc::default(),
        queued: Notify::new(),
        overdue_turns: Semaphore::new(1),
    };
    Ok(Database {
        pool,
        shared: Arc::new(shared),
    })
}

/// A pool of at most `pool_size` connections to `database`, one of them
/// opened.
async fn pool_with(
    database: &ConfiguredDatabase,
    pool_size: u32,
) -> Result<PgPool, DatabaseConnectError> {
    open_pool(&database.url, pool_size)
        .await
        .map_err(|error| DatabaseConnectError {
            database: database.name.clone(),
            error,
        })
}

/// The PostgreSQL role a transaction takes.
#[derive(Debug, Clone, Copy)]
enum Role {
    /// `provatia_tenant`, limited to one tenant's rows.
    Tenant,
    /// `provatia_directory`, limited to the tenant directory.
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

/// The span and timing of a transaction, recorded when it is dropped.
struct Observation {
    trace: Context,
    started: Instant,
    database: String,
    role: Role,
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
                    KeyValue::new("db.namespace", database.clone()),
                    KeyValue::new("provatia.db.role", role.name()),
                ]
                .into_iter()
                .chain(attribute),
            )
            .start_with_context(&tracer, &Context::current());
        Self {
            trace: Context::current_with_span(span),
            started: Instant::now(),
            database,
            role,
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
        TRANSACTION_DURATION.record(
            self.started.elapsed().as_secs_f64(),
            &[
                KeyValue::new("db.namespace", self.database.clone()),
                KeyValue::new("provatia.db.role", self.role.name()),
                KeyValue::new("provatia.db.outcome", self.outcome.name()),
            ],
        );
    }
}
