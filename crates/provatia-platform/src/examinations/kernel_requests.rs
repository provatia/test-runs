//! What the kernel is asked to change of an examination's delivery, its
//! deletion included: each request, stored with who asked for the change from
//! before the kernel is asked until what came of it is recorded, so that the
//! queue's worker settles one whose answer was lost. The module owns the
//! table `kernel_requests`.

use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::id::{ExaminationId, KernelRequestId, OrganizationId};
use crate::kernel::SETTLING_TIME;
use crate::queue::{self, Kind};
use crate::records::Actor;

provatia_api::named_values! {
    /// What the kernel is asked for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Asked("a change asked of the kernel", "What the kernel is asked of a delivery.") {
        /// A change of the delivery's end, of the schedule of its test parts,
        /// or of its Browser Exam Keys.
        End = "end",
        /// The close of the delivery.
        Close = "close",
        /// The deletion of the delivery, which a request asks for.
        Deletion = "deletion",
        /// The deletion of the delivery of an examination whose retention has
        /// passed, which the queue's worker asks for in the name of the
        /// administrator who set the retention.
        Expiry = "expiry",
    }
}

impl Asked {
    /// The queue's work that settles a request for it.
    const fn work(self) -> Kind {
        match self {
            Self::End => Kind::Ends,
            Self::Close => Kind::Closes,
            Self::Deletion | Self::Expiry => Kind::Deletions,
        }
    }
}

/// A request that is not settled.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct KernelRequest {
    /// Its identifier.
    #[sqlx(rename = "kernel_request_id")]
    pub(crate) id: KernelRequestId,
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    /// What the kernel is asked for.
    pub(crate) asked: Asked,
    /// In whose name the change was asked for: a staff member's, a platform
    /// credential's, or the assessment platform's own.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
    /// When.
    pub(crate) asked_at: OffsetDateTime,
}

/// Records that `actor` asks the kernel for `asked` of `examination`, of
/// the organisation `organization`, which `transaction` acts for. The queue's
/// worker settles it once no request can be at work on it: after
/// [`SETTLING_TIME`], and at once what the worker itself asks for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    asked: Asked,
    actor: Actor,
) -> Result<KernelRequestId, sqlx::Error> {
    let id = KernelRequestId::generate();
    let settling = if actor == Actor::AssessmentPlatform || asked == Asked::Expiry {
        time::Duration::ZERO
    } else {
        SETTLING_TIME
    };
    let due_at = sqlx::query_scalar(
        "INSERT INTO kernel_requests
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, due_at)
         VALUES ($1, $2, $3, $4, $5, $6, clock_timestamp() + make_interval(secs => $7))
         RETURNING due_at",
    )
    .bind(organization)
    .bind(id)
    .bind(examination)
    .bind(asked)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(settling.as_seconds_f64())
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, asked.work(), due_at).await?;
    Ok(id)
}

/// When the first of the requests for one of `asked` of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
    asked: &[Asked],
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM kernel_requests WHERE asked = ANY($1)")
        .bind(asked)
        .fetch_one(transaction)
        .await
}

/// The requests for one of `asked` of the organisation `transaction` acts for
/// that are to be settled now, in the order they were made, those of the
/// assessment platform first: the delivery takes the end that it moved after
/// an outage before a change that may never have reached the kernel is settled
/// by the end that the delivery has.
pub(crate) async fn list_due(
    transaction: &mut PgConnection,
    asked: &[Asked],
) -> Result<Vec<KernelRequest>, sqlx::Error> {
    sqlx::query_as(
        "SELECT kernel_request_id, examination_id, asked, actor, actor_id, asked_at
         FROM kernel_requests
         WHERE asked = ANY($1) AND due_at <= clock_timestamp()
         ORDER BY actor <> 'assessment_platform', kernel_request_id",
    )
    .bind(asked)
    .fetch_all(transaction)
    .await
}

/// Whether a request for `asked` of `examination`, of the organisation
/// `transaction` acts for, is not settled.
pub(crate) async fn load_any(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    asked: Asked,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel_requests WHERE examination_id = $1 AND asked = $2)",
    )
    .bind(examination)
    .bind(asked)
    .fetch_one(transaction)
    .await
}

/// Settles the request `request`.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    request: KernelRequestId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM kernel_requests WHERE kernel_request_id = $1")
        .bind(request)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Settles the close asked for of `examination`, which is closed.
pub(crate) async fn delete_closes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM kernel_requests WHERE examination_id = $1 AND asked = $2")
        .bind(examination)
        .bind(Asked::Close)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Settles every request of `examination`, as its deletion does.
pub(crate) async fn delete_by_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM kernel_requests WHERE examination_id = $1")
        .bind(examination)
        .execute(transaction)
        .await?;
    Ok(())
}
