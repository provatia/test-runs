//! The scales on which the results of an examination have counted since its
//! first release, by which a score that a new one moved is explained
//! (`specs/platform/cohort-scoring` "Scales since the first release"). The
//! module owns the table `cohort_scales`.

use provatia_authoring::CohortScore;
use serde::Serialize;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Compared;
use super::computation::Spreads;
use crate::id::ExaminationId;
use crate::records::{Actor, StaffActor};

/// A scale of an examination's cohort scores.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub(crate) struct CohortScale {
    /// When it was computed.
    #[serde(with = "time::serde::rfc3339")]
    computed_at: OffsetDateTime,
    /// Who asked for the cohort scores to be computed again on it: the
    /// identifier of a staff member or of a platform credential; absent where
    /// nobody did, as of one after a rescoring.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    asked_by: Option<String>,
    /// Why, as they wrote it; absent where they gave no reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
    /// What each standardised score compared with, in the order of
    /// `cohort_scores`.
    compared: Vec<Compared>,
}

/// Has the computation of `examination`, which `transaction` has locked, be of
/// `actor`, who asked for it for `reason`, until it ends.
pub(super) async fn update_asker(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    (actor, reason): (Actor, Option<&str>),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE cohort_computations SET actor = $2, actor_id = $3, reason = $4
         WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(reason)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Keeps the scale of the computation of `examination` that `transaction` has
/// ended, unless it was refused, or gave the same as the last. Before the first
/// release nobody has read a score, and it takes the place of the last. Whoever
/// asked for the computation asked for none after it.
pub(super) async fn insert(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    is_released: bool,
) -> Result<(), sqlx::Error> {
    if !is_released {
        sqlx::query("DELETE FROM cohort_scales WHERE examination_id = $1")
            .bind(examination)
            .execute(&mut *transaction)
            .await?;
    }
    sqlx::query(
        "INSERT INTO cohort_scales
           (organization_id, examination_id, computed_at, actor, actor_id, reason, scale)
         SELECT organization_id, examination_id, ended_at, actor, actor_id, reason, scale
         FROM cohort_computations AS computation
         WHERE examination_id = $1 AND scale IS NOT NULL
           AND scale IS DISTINCT FROM (
               SELECT last.scale FROM cohort_scales AS last
               WHERE last.examination_id = $1
               ORDER BY last.computed_at DESC LIMIT 1)",
    )
    .bind(examination)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "UPDATE cohort_computations SET actor = NULL, actor_id = NULL, reason = NULL
         WHERE examination_id = $1 AND actor IS NOT NULL",
    )
    .bind(examination)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The scales of `examination`, whose cohort scores are `scores`, in order.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    scores: &[CohortScore],
) -> Result<Vec<CohortScale>, sqlx::Error> {
    type Row = (
        OffsetDateTime,
        Option<String>,
        Option<Uuid>,
        Option<String>,
        Json<Spreads>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT computed_at, actor, actor_id, reason, scale FROM cohort_scales
         WHERE examination_id = $1 ORDER BY computed_at",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    rows.into_iter()
        .map(|(computed_at, actor, actor_id, reason, scale)| {
            let asker = actor
                .zip(actor_id)
                .map(|(kind, id)| StaffActor::read(&kind, id));
            Ok(CohortScale {
                computed_at,
                asked_by: asker.transpose()?.map(|asker| asker.to_string()),
                reason,
                compared: Compared::list(scores, scale.0),
            })
        })
        .collect()
}
