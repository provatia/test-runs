//! The functions every handler that changes an organisation's data calls:
//! each opens the organisation's transaction, refuses an actor who lacks
//! what the change needs, a scope their roles or their platform
//! credential's scopes give or the administrator role, makes the change,
//! once for an idempotency key when it is made once, and writes its audit
//! record and events in the same transaction, so that the records exist
//! exactly when the change took effect.

use provatia_service::transactions::Transaction;
use sqlx::{PgConnection, PgPool};

use super::idempotency::Once;
use super::problem::{ApiError, Code};
use crate::access::{Role, Scope, scopes_of};
use crate::database::{Database, organization_snapshot, organization_transaction};
use crate::id::OrganizationId;
use crate::notifications::Subject;
use crate::platform_credentials;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::staff;

/// What an operation needs of its actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    /// Nothing: the actor acts on what is their own, as a staff member on
    /// their sign-in or staff member, or a candidate on their entry.
    Own,
    /// The scope, which a staff member's roles or a platform credential's
    /// scopes give.
    Scope(Scope),
    /// The administrator role of a staff member, which administering staff
    /// members and platform credentials needs (`specs/platform/access`
    /// "Administration of staff and platform credentials").
    Administration,
}

/// What a change made: the value it answers with, its audit record, and
/// its events.
#[derive(Debug)]
pub(crate) struct Changed<T> {
    /// The value the request is answered with.
    value: T,
    /// The audit records of the change: one for each resource it
    /// concerned, or each action on one, and none when the request changed
    /// nothing.
    records: Vec<AuditRecord>,
    /// The events of the change, when it has an event type.
    events: Vec<Event>,
    /// What the change wakes the requests waiting for, once it commits.
    notifications: Vec<Subject>,
}

impl<T> Changed<T> {
    /// A change that answers with `value` and has `record` and `events`.
    pub(crate) fn new(value: T, record: AuditRecord, events: Vec<Event>) -> Self {
        Self::of_each(value, vec![record], events)
    }

    /// A change that answers with `value` and has `record` and no event.
    pub(crate) fn recorded(value: T, record: AuditRecord) -> Self {
        Self::new(value, record, Vec::new())
    }

    /// The answer `value`, with `record` when the request `changed` anything.
    pub(crate) fn recorded_if(changed: bool, value: T, record: AuditRecord) -> Self {
        if changed {
            Self::recorded(value, record)
        } else {
            Self::unchanged(value)
        }
    }

    /// A candidate's change, which answers with `value` and has `events` and
    /// no audit record.
    pub(crate) const fn unrecorded(value: T, events: Vec<Event>) -> Self {
        Self::of_each(value, Vec::new(), events)
    }

    /// A change of several resources, which answers with `value` and has
    /// `records`, one for each resource it concerned or each action on
    /// one, and `events`.
    pub(crate) const fn of_each(value: T, records: Vec<AuditRecord>, events: Vec<Event>) -> Self {
        Self {
            value,
            records,
            events,
            notifications: Vec::new(),
        }
    }

    /// The answer `value` to a request that changed nothing, such as the
    /// repeat of an action already taken, which leaves no record.
    pub(crate) const fn unchanged(value: T) -> Self {
        Self::of_each(value, Vec::new(), Vec::new())
    }

    /// The change, which wakes the requests waiting for a change to each
    /// of `subjects` once it commits.
    pub(crate) fn notifying(mut self, subjects: impl IntoIterator<Item = Subject>) -> Self {
        self.notifications.extend(subjects);
        self
    }
}

/// Makes the change `work` for `actor` in the organisation `organization`,
/// once the actor has what `access` needs, writes its records with it, and
/// once it commits, notifies what it changed.
///
/// # Errors
///
/// Returns 403 and `missing_scope`, naming the scope, when the actor lacks
/// it, or `administrator_required` when the change is an administrator's
/// and the actor holds no administrator role; `work`'s refusal; or the
/// database's error, the commit's included, which leaves nothing changed.
pub(crate) async fn change<T>(
    database: &Database,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<Changed<T>, ApiError>,
) -> Result<T, ApiError> {
    let transaction = begin(database.pool(), organization, actor, access).await?;
    change_in(database, transaction, organization, actor, work).await
}

/// What [`change`] would answer, with nothing changed or recorded: the change
/// `work` is made, and taken back.
///
/// # Errors
///
/// As [`change`].
pub(crate) async fn preview<T>(
    database: &Database,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<Changed<T>, ApiError>,
) -> Result<T, ApiError> {
    let mut transaction = begin(database.pool(), organization, actor, access).await?;
    let changed = work(&mut transaction).await?;
    transaction.rollback().await?;
    Ok(changed.value)
}

/// Makes the change `work` as [`change`] does or, where `is_preview`, as
/// [`preview`] does. `work` creates the candidate records and the groups of a
/// list that the organisation does not hold. Where another request creates
/// one of them after `work` looked for it, the change is refused, made again,
/// and finds it: at most once for each that the list names.
///
/// # Errors
///
/// As [`change`], but for a reference or the name of a group in use.
pub(crate) async fn change_from_list<T>(
    database: &Database,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
    is_preview: bool,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<Changed<T>, ApiError> + Clone,
) -> Result<T, ApiError> {
    loop {
        // The compiler does not find the future of a borrowed `work` to be `Send`.
        let work = work.clone();
        let answer = if is_preview {
            preview(database, organization, actor, access, work).await
        } else {
            change(database, organization, actor, access, work).await
        };
        match answer {
            Err(error) if matches!(error.code(), Code::ReferenceInUse | Code::GroupNameInUse) => {}
            answer => return answer,
        }
    }
}

/// Makes the change `work` as [`change`] does, in `transaction`, which acts
/// for `organization` and in which the actor's access is checked already.
///
/// # Errors
///
/// As [`change`], but for the access.
pub(crate) async fn change_in<T>(
    database: &Database,
    mut transaction: Transaction,
    organization: OrganizationId,
    actor: Actor,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<Changed<T>, ApiError>,
) -> Result<T, ApiError> {
    let changed = work(&mut transaction).await?;
    finish(database, transaction, organization, actor, changed).await
}

/// Makes the change `work` as [`change`] does, once for the request
/// `once`: a repeat of a request that completed is answered by `repeat`
/// with the resource that request created or acted on, and changes
/// nothing. `work` returns the identifier, as the API writes it, of the
/// resource it creates or acts on with its change.
///
/// # Errors
///
/// As [`change`], and refuses a key the request shares with another
/// request with `idempotency_key_reused`.
pub(crate) async fn change_once<T>(
    database: &Database,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
    once: &Once,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<(String, Changed<T>), ApiError>,
    repeat: impl AsyncFnOnce(&mut PgConnection, String) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let mut transaction = begin(database.pool(), organization, actor, access).await?;
    if let Some(resource) = once.claim(&mut transaction, organization).await? {
        let value = repeat(&mut transaction, resource).await?;
        transaction.commit().await?;
        return Ok(value);
    }
    let (resource, changed) = work(&mut transaction).await?;
    once.settle(&mut transaction, &resource).await?;
    finish(database, transaction, organization, actor, changed).await
}

/// Makes the change `work` on `resource` once for the request `once`, as
/// [`change_once`] does: a repeat of a request that completed is answered
/// by `repeat`, with the resource in its current state.
///
/// # Errors
///
/// As [`change_once`].
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of a change, with the request, its resource, and its repeat"
)]
pub(crate) async fn act_once<T>(
    database: &Database,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
    once: &Once,
    resource: String,
    work: impl AsyncFnOnce(&mut PgConnection) -> Result<Changed<T>, ApiError>,
    repeat: impl AsyncFnOnce(&mut PgConnection) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    change_once(
        database,
        organization,
        actor,
        access,
        once,
        async |transaction| Ok((resource, work(transaction).await?)),
        async |transaction, _| repeat(transaction).await,
    )
    .await
}

/// Refuses `actor`, of the organisation `organization`, unless their roles
/// give `scope`: the check of an operation that asks the kernel before
/// [`change`] records it, or that the kernel alone answers.
///
/// # Errors
///
/// As [`authorized`].
pub(crate) async fn authorize(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> Result<(), ApiError> {
    let (transaction, _) = authorized(pool, organization, actor, scope).await?;
    transaction.commit().await?;
    Ok(())
}

/// A snapshot ([`organization_snapshot`]) of the organisation `organization`
/// in which an operation that either of `scopes` allows reads, once the
/// roles of `actor` give one.
///
/// # Errors
///
/// Returns 403 and `missing_scope`, naming the first scope, or the
/// database's error.
pub(crate) async fn authorized_either(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scopes: [Scope; 2],
) -> Result<Transaction, ApiError> {
    let mut transaction = organization_snapshot(pool, organization).await?;
    let held = held_scopes(&mut transaction, actor).await?;
    if scopes.iter().any(|scope| held.contains(scope)) {
        return Ok(transaction);
    }
    drop(transaction);
    Err(missing_scope(pool, organization, actor, scopes[0]).await)
}

/// A snapshot ([`organization_snapshot`]) of the organisation `organization`
/// in which an operation that needs `scope` reads, once the roles of `actor`
/// give it, and every scope the actor holds, for an operation whose answer
/// depends on another.
///
/// # Errors
///
/// Returns 403 and `missing_scope`, naming the scope, or the database's
/// error.
pub(crate) async fn authorized(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> Result<(Transaction, Vec<Scope>), ApiError> {
    let transaction = organization_snapshot(pool, organization).await?;
    holding(pool, transaction, organization, actor, scope).await
}

/// As [`authorized`], in a transaction ([`organization_transaction`]) that
/// may write, and each statement of which sees what committed before it.
///
/// # Errors
///
/// As [`authorized`].
pub(crate) async fn authorized_transaction(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> Result<(Transaction, Vec<Scope>), ApiError> {
    let transaction = organization_transaction(pool, organization).await?;
    holding(pool, transaction, organization, actor, scope).await
}

/// `transaction`, which acts for `organization`, and every scope `actor`
/// holds, once their roles give `scope`.
async fn holding(
    pool: &PgPool,
    mut transaction: Transaction,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> Result<(Transaction, Vec<Scope>), ApiError> {
    let held = held_scopes(&mut transaction, actor).await?;
    if held.contains(&scope) {
        return Ok((transaction, held));
    }
    drop(transaction);
    Err(missing_scope(pool, organization, actor, scope).await)
}

/// A transaction of the organisation `organization` in which an
/// administrator's operation reads or changes, once `actor` holds the
/// administrator role.
///
/// # Errors
///
/// Returns 403 and `administrator_required` when the actor holds no
/// administrator role, or the database's error.
pub(crate) async fn authorized_administrator(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
) -> Result<Transaction, ApiError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    require_administrator(&mut transaction, actor).await?;
    Ok(transaction)
}

/// The scopes `actor`, of the organisation `transaction` acts for, holds:
/// those their roles give a staff member, those issued with a platform
/// credential, and every scope for the operator's commands.
pub(crate) async fn held_scopes(
    transaction: &mut PgConnection,
    actor: Actor,
) -> Result<Vec<Scope>, ApiError> {
    Ok(match actor {
        Actor::StaffMember(staff_member) => {
            scopes_of(&staff::roles(transaction, staff_member).await?)
        }
        Actor::PlatformCredential(credential) => {
            platform_credentials::load_scopes(transaction, credential).await?
        }
        Actor::Candidate | Actor::AssessmentPlatform => Vec::new(),
        Actor::Operator => Scope::ALL.to_vec(),
    })
}

/// The refusal of `actor`, of the organisation `organization`, for lacking
/// `scope`, once the trail holds its audit record, `access.refused` naming the
/// scope, written in a transaction of its own, since the request changes
/// nothing; the database's error when it cannot be.
async fn missing_scope(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
) -> ApiError {
    let record = AuditRecord::new("access.refused", &scope);
    let recorded = async {
        let mut transaction = organization_transaction(pool, organization).await?;
        if !records::is_recorded_already(&mut transaction, actor, &record).await? {
            records::write(&mut transaction, organization, actor, &[record], &[]).await?;
        }
        transaction.commit().await
    }
    .await;
    match recorded {
        Ok(()) => ApiError::new(
            Code::MissingScope,
            format!("the request needs the scope {scope}"),
        ),
        Err(error) => error.into(),
    }
}

/// Refuses `actor`, of the organisation `transaction` acts for, unless
/// they are a staff member who holds the administrator role, or the
/// operator.
async fn require_administrator(
    transaction: &mut PgConnection,
    actor: Actor,
) -> Result<(), ApiError> {
    let administrator = match actor {
        Actor::StaffMember(staff_member) => staff::roles(transaction, staff_member)
            .await?
            .contains(&Role::Administrator),
        Actor::PlatformCredential(_) | Actor::Candidate | Actor::AssessmentPlatform => false,
        Actor::Operator => true,
    };
    if administrator {
        Ok(())
    } else {
        Err(administrator_required())
    }
}

/// The refusal of whoever is no administrator.
pub(crate) fn administrator_required() -> ApiError {
    ApiError::new(
        Code::AdministratorRequired,
        "the operation is an administrator's",
    )
}

/// A transaction of the organisation `organization` for a change by
/// `actor`, once the actor has what `access` needs.
async fn begin(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    access: Access,
) -> Result<Transaction, ApiError> {
    match access {
        Access::Own => Ok(organization_transaction(pool, organization).await?),
        Access::Scope(scope) => {
            let (transaction, _) = authorized_transaction(pool, organization, actor, scope).await?;
            Ok(transaction)
        }
        Access::Administration => authorized_administrator(pool, organization, actor).await,
    }
}

/// Writes the records of `changed`, by `actor`, with it in `transaction`,
/// commits, and once committed, notifies what it changed.
async fn finish<T>(
    database: &Database,
    mut transaction: Transaction,
    organization: OrganizationId,
    actor: Actor,
    changed: Changed<T>,
) -> Result<T, ApiError> {
    records::write(
        &mut transaction,
        organization,
        actor,
        &changed.records,
        &changed.events,
    )
    .await?;
    transaction.commit().await?;
    database.notify_committed(changed.notifications);
    Ok(changed.value)
}
