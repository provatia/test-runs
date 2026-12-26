//! How many responses have a score that a corrected version of their item does
//! not allow, known before an examination is rescored with it.

use std::collections::HashMap;

use provatia_kernel_client::OutcomeDescription;
use sqlx::PgConnection;

use super::outcome_values::least;
use super::settings::MarkingSettings;
use crate::id::ExaminationId;

/// An outcome as a corrected version of an item declares it.
#[derive(Debug)]
pub(crate) struct CorrectedOutcome<'a> {
    /// The place of what was corrected among what is counted for.
    pub(crate) place: i32,
    /// The identifier of the item's reference in the test, which the keys of
    /// its responses start with.
    pub(crate) reference: &'a str,
    /// The outcome.
    pub(crate) declared: &'a OutcomeDescription,
}

/// Whether a response of `examination` has a score.
pub(crate) async fn is_marked(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM responses
                        WHERE examination_id = $1 AND state IN ('settling', 'settled'))",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// Of each place of `outcomes`, how many responses of `examination`, marked
/// under `settings`, have a score outside their ranges; nothing of one without.
/// Two marks give it by their resolution, and whatever else a response holds
/// by what was given last, as in [`super::settlements::Given::scores`]: a third
/// mark decides between two, and a correction replaces what marks gave.
pub(crate) async fn count_outside(
    transaction: &mut PgConnection,
    (examination, settings): (ExaminationId, MarkingSettings),
    outcomes: &[CorrectedOutcome<'_>],
) -> Result<HashMap<i32, i64>, sqlx::Error> {
    let resolution = match settings {
        MarkingSettings::OneMarker => None,
        MarkingSettings::TwoMarkers { resolution, .. } => Some(resolution.name()),
    };
    let places: Vec<i32> = outcomes.iter().map(|one| one.place).collect();
    let references: Vec<&str> = outcomes.iter().map(|one| one.reference).collect();
    let identifiers: Vec<&str> = (outcomes.iter())
        .map(|one| one.declared.identifier.as_str())
        .collect();
    let minima: Vec<Option<f64>> = outcomes.iter().map(|one| least(one.declared)).collect();
    let maxima: Vec<Option<f64>> = outcomes.iter().map(|one| one.declared.maximum).collect();
    let counts: Vec<(i32, i64)> = sqlx::query_as(
        "WITH scored AS (
             SELECT organization_id, response_id, split_part(item_key, '[', 1) AS reference
             FROM responses
             WHERE examination_id = $1 AND state IN ('settling', 'settled')),
         given AS (
             SELECT response_id, reference, single.key AS outcome, single.value,
                    marked_at AS given_at
             FROM scored JOIN marks USING (organization_id, response_id)
             CROSS JOIN LATERAL jsonb_each(outcome_values) AS single
             WHERE refusal IS NULL
             UNION ALL
             SELECT response_id, reference, outcome, value, corrected_at
             FROM scored JOIN corrections USING (organization_id, response_id)
             WHERE refusal IS NULL),
         scores AS (
             SELECT response_id, reference, outcome,
                    array_agg(coalesce(value #>> '{base,float}', value #>> '{base,integer}')::numeric
                              ORDER BY given_at DESC) AS points
             FROM given GROUP BY response_id, reference, outcome)
         SELECT place, count(DISTINCT response_id)
         FROM unnest($3::integer[], $4::text[], $5::text[], $6::float8[], $7::float8[])
              AS corrected (place, reference, outcome, minimum, maximum)
         JOIN scores USING (reference, outcome)
         WHERE CASE WHEN $2 IS NULL OR cardinality(points) <> 2 THEN points[1]
                    WHEN $2 = 'mean' THEN (points[1] + points[2]) / 2
                    ELSE greatest(points[1], points[2])
               END NOT BETWEEN minimum::numeric AND maximum::numeric
         GROUP BY place",
    )
    .bind(examination)
    .bind(resolution)
    .bind(places)
    .bind(references)
    .bind(identifiers)
    .bind(minima)
    .bind(maxima)
    .fetch_all(transaction)
    .await?;
    Ok(counts.into_iter().collect())
}
