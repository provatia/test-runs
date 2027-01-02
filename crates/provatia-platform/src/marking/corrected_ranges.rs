//! The marks that a corrected version of their item would have given again,
//! since it gives an outcome another range than they were given in, known
//! before an examination is rescored with it.

use std::collections::HashMap;

use sqlx::PgConnection;
use sqlx::types::Json;

use super::outcome_values::ValueRange;
use crate::id::ExaminationId;

/// An outcome as a corrected version of an item declares it.
#[derive(Debug)]
pub(crate) struct CorrectedOutcome<'a> {
    /// The place of what was corrected among what is counted for.
    pub(crate) place: i32,
    /// The identifier of the item's reference in the test, which the keys of
    /// its responses start with.
    pub(crate) reference: &'a str,
    /// The outcome's identifier.
    pub(crate) identifier: &'a str,
    /// The range that the version gives it.
    pub(crate) range: ValueRange,
}

/// Responses whose marks were given in another range than a corrected version
/// gives an outcome.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct OtherRange {
    place: i32,
    /// The title of the item, as the candidates were given it.
    pub(crate) title: String,
    /// The outcome's identifier.
    pub(crate) outcome: String,
    /// The range that the marks were given in.
    #[sqlx(json)]
    pub(crate) given: ValueRange,
    /// The range that the version gives.
    #[sqlx(json)]
    pub(crate) gives: ValueRange,
    /// How many responses.
    pub(crate) responses: i64,
}

/// Whether a mark of a response of `examination` counts.
pub(crate) async fn is_marked(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM marks WHERE examination_id = $1 AND counts)")
        .bind(examination)
        .fetch_one(transaction)
        .await
}

/// Of each place of `outcomes`, the responses of `examination` that have a mark
/// that counts and was given in another range, by item, outcome, and that
/// range; nothing of one without.
pub(crate) async fn list_other(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    outcomes: &[CorrectedOutcome<'_>],
) -> Result<HashMap<i32, Vec<OtherRange>>, sqlx::Error> {
    let places: Vec<i32> = outcomes.iter().map(|one| one.place).collect();
    let references: Vec<&str> = outcomes.iter().map(|one| one.reference).collect();
    let identifiers: Vec<&str> = outcomes.iter().map(|one| one.identifier).collect();
    let ranges: Vec<Json<ValueRange>> = outcomes.iter().map(|one| Json(one.range)).collect();
    let others: Vec<OtherRange> = sqlx::query_as(
        "WITH given AS (
             SELECT DISTINCT response_id, split_part(item_key, '[', 1) AS reference,
                    item_title AS title, range.key AS outcome, range.value AS given
             FROM marks JOIN responses USING (organization_id, response_id)
             CROSS JOIN LATERAL jsonb_each(outcome_ranges) AS range
             WHERE marks.examination_id = $1 AND counts)
         SELECT place, title, outcome, given, gives, count(DISTINCT response_id) AS responses
         FROM unnest($2::integer[], $3::text[], $4::text[], $5::jsonb[])
              AS corrected (place, reference, outcome, gives)
         JOIN given USING (reference, outcome)
         WHERE given <> gives
         GROUP BY place, title, outcome, given, gives
         ORDER BY place, title, outcome, responses DESC, given",
    )
    .bind(examination)
    .bind(places)
    .bind(references)
    .bind(identifiers)
    .bind(ranges)
    .fetch_all(transaction)
    .await?;
    let mut by_place: HashMap<i32, Vec<OtherRange>> = HashMap::new();
    for other in others {
        by_place.entry(other.place).or_default().push(other);
    }
    Ok(by_place)
}
