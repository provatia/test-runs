//! What the kernel is asked to change of an examination's delivery, its
//! deletion included: each request, stored with who asked for the change from
//! before the kernel is asked until what came of it is recorded, so that the
//! queue's worker settles one whose answer was lost. The module owns the
//! table `kernel_requests`.

use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::id::{ExaminationId, KernelRequestId, OrganizationId};
use crate::kernel::SETTLING_TIME;
use crate::queue::{self, Kind};
use crate::records::Actor;

/// What the kernel is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// A change of the delivery's end, of the schedule of its test parts,
    /// or of its Browser Exam Keys.
    End,
    /// The close of the delivery.
    Close,
    /// The deletion of the delivery, which a request asks for.
    Deletion,
    /// The deletion of the delivery of an examination whose retention has
    /// passed, which the queue's worker asks for in the name of the
    /// administrator who set the retention.
    Expiry,
}

impl Asked {
    /// The name the database writes it by.
    const fn name(self) -> &'static str {
        match self {
            Self::End => "end",
            Self::Close => "close",
            Self::Deletion => "deletion",
            Self::Expiry => "expiry",
        }
    }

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
#[derive(Debug, Clone)]
pub struct KernelRequest {
    /// Its identifier.
    pub id: KernelRequestId,
    /// The examination.
    pub examination: ExaminationId,
    /// In whose name the change was asked for: a staff member's, a platform
    /// credential's, or the assessment platform's own.
    pub actor: Actor,
    /// When it was asked for.
    pub asked_at: OffsetDateTime,
}

/// Records that `actor` asks the kernel for `asked` of `examination`, of
/// the organisation `organization`, which `transaction` acts for.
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
    let asked_at = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO kernel_requests
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(organization.uuid())
    .bind(id.uuid())
    .bind(examination.uuid())
    .bind(asked.name())
    .bind(actor.kind())
    .bind(actor.id())
    .bind(asked_at)
    .execute(&mut *transaction)
    .await?;
    // What the worker itself asks for, no request is at work on.
    let settled_from = if actor == Actor::AssessmentPlatform || asked == Asked::Expiry {
        asked_at
    } else {
        asked_at + SETTLING_TIME
    };
    queue::insert(transaction, asked.work(), settled_from).await?;
    Ok(id)
}

/// When the first of the requests for `asked` of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
    asked: Asked,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(CASE WHEN actor = 'assessment_platform' OR asked = 'expiry' THEN asked_at
                         ELSE asked_at + make_interval(secs => $2) END)
         FROM kernel_requests WHERE asked = $1",
    )
    .bind(asked.name())
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// The requests for `asked` of the organisation `transaction` acts for that
/// are not settled, in the order they were made.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    asked: Asked,
) -> Result<Vec<KernelRequest>, sqlx::Error> {
    let rows: Vec<(Uuid, Uuid, String, Option<Uuid>, OffsetDateTime)> = sqlx::query_as(
        "SELECT kernel_request_id, examination_id, actor, actor_id, asked_at
         FROM kernel_requests WHERE asked = $1 ORDER BY kernel_request_id",
    )
    .bind(asked.name())
    .fetch_all(transaction)
    .await?;
    rows.into_iter()
        .map(|(id, examination, actor, actor_id, asked_at)| {
            Ok(KernelRequest {
                id: KernelRequestId::from(id),
                examination: ExaminationId::from(examination),
                actor: Actor::read(&actor, actor_id)?,
                asked_at,
            })
        })
        .collect()
}

/// Whether a request for `asked` of `examination`, of the organisation
/// `transaction` acts for, is not settled.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_any(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    asked: Asked,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel_requests WHERE examination_id = $1 AND asked = $2)",
    )
    .bind(examination.uuid())
    .bind(asked.name())
    .fetch_one(transaction)
    .await
}

/// Settles the request `request`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(
    transaction: &mut PgConnection,
    request: KernelRequestId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM kernel_requests WHERE kernel_request_id = $1")
        .bind(request.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Settles every request of `examination`, as its close does.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_by_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM kernel_requests WHERE examination_id = $1")
        .bind(examination.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}
