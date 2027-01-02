//! The marks that the markers of an examination gave beside each other
//! (`specs/platform/marking` "Markers beside each other"), from which staff
//! see that one marks more strictly than the others.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use sqlx::{FromRow, PgConnection};
use utoipa::ToSchema;

use super::HeldNumber;
use super::settings::MarkingSettings;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::PathId;
use crate::api::problem::ApiError;
use crate::examinations::endpoints::found;
use crate::id::ExaminationId;
use crate::records::StaffActor;
use crate::state::ApiState;

/// Of fewer marks than these no mean is given: of two markers as strict as each
/// other, chance then sets the means apart. Chosen, not measured.
const LEAST_WITH_MEAN: i64 = 20;

/// The marks of an examination, by item and by marker.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct MarkersCompared {
    /// How many markers mark each response. Where one does, the marks of two
    /// markers are of different responses, so that chance is in the
    /// difference of their means.
    #[schema(minimum = 1, maximum = 2)]
    markers_of_each: u32,
    /// Each item that more than one marker has marked or returned a response
    /// to, in order of number, or of key.
    items: Vec<ItemCompared>,
}

/// The marks of an item.
#[derive(Debug, Serialize, ToSchema)]
struct ItemCompared {
    /// The item's key in the examination's test.
    item: String,
    /// The number of its first question, as `GET
    /// /v1/examinations/{examination}/marking-progress` gives it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The item's title.
    title: String,
    /// The mean of every mark but those that decided between two others, for
    /// each outcome, by identifier.
    means: BTreeMap<String, f64>,
    /// Each marker of the item, in order of identifier.
    markers: Vec<MarksOfMarker>,
}

/// The marks of an item that one marker gave.
#[derive(Debug, Serialize, ToSchema)]
struct MarksOfMarker {
    /// The staff member or the platform credential.
    #[schema(value_type = String)]
    marker: StaffActor,
    /// How many of their marks count, without those `decided` counts.
    #[schema(minimum = 0)]
    marks: i64,
    /// How many of their marks that count decided between two others, which
    /// only responses are given whose marks lie too far apart.
    #[schema(minimum = 0)]
    decided: i64,
    /// How many responses to the item they returned and have not marked
    /// since, one returned twice counted once.
    #[schema(minimum = 0)]
    returned: i64,
    /// The mean of the marks that `marks` counts, for each outcome, by
    /// identifier; empty where they are fewer than 20.
    means: BTreeMap<String, f64>,
}

/// The marks that a marker gave an outcome of an item, or, without an outcome,
/// a marker who gave none and returned some.
#[derive(FromRow)]
struct MarksOfOutcome {
    item_key: String,
    #[sqlx(try_from = "HeldNumber")]
    item_number: Option<u32>,
    item_title: String,
    #[sqlx(flatten)]
    marker: StaffActor,
    outcome: Option<String>,
    marks: i64,
    mean: Option<f64>,
    decided: i64,
    returned: i64,
}

/// The marks of `examination`, of the organisation `transaction` acts for, that
/// count, by item, marker, and outcome, and what the markers returned.
async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<MarksOfOutcome>, sqlx::Error> {
    sqlx::query_as(
        "WITH mark AS (
             SELECT response_id, marked_by, marked_by_id, outcome_values,
                    NOT adjudicated AND bool_or(adjudicated) OVER (PARTITION BY response_id)
                        AS decides
             FROM marks WHERE examination_id = $1 AND counts
         ), given AS (
             SELECT response.item_key, min(response.item_number) AS item_number,
                    min(response.item_title) AS item_title,
                    mark.marked_by AS actor, mark.marked_by_id AS actor_id,
                    outcome.key AS outcome, count(*) FILTER (WHERE NOT mark.decides) AS marks,
                    avg(score.value::float8) FILTER (WHERE NOT mark.decides) AS mean,
                    count(*) FILTER (WHERE mark.decides) AS decided
             FROM mark JOIN responses AS response USING (response_id)
             CROSS JOIN LATERAL jsonb_each(mark.outcome_values) AS outcome
             CROSS JOIN LATERAL jsonb_each_text(outcome.value -> 'base') AS score
             WHERE response.examination_id = $1
             GROUP BY response.item_key, mark.marked_by, mark.marked_by_id, outcome.key
         ), given_back AS (
             SELECT response.item_key, min(response.item_number) AS item_number,
                    min(response.item_title) AS item_title, marker.actor_id, count(*) AS returned
             FROM responses AS response
             CROSS JOIN LATERAL unnest(response.returned_by) AS marker (actor_id)
             WHERE response.examination_id = $1 AND NOT EXISTS (
                 SELECT FROM mark WHERE mark.response_id = response.response_id
                                    AND mark.marked_by_id = marker.actor_id)
             GROUP BY response.item_key, marker.actor_id
         )
         SELECT item_key, coalesce(given.item_number, given_back.item_number) AS item_number,
                coalesce(given.item_title, given_back.item_title) AS item_title, actor_id,
                coalesce(given.actor, CASE WHEN credential.name IS NULL THEN 'staff_member'
                                           ELSE 'platform_credential' END) AS actor,
                given.outcome, coalesce(given.marks, 0) AS marks, given.mean,
                coalesce(given.decided, 0) AS decided,
                coalesce(given_back.returned, 0) AS returned
         FROM given FULL JOIN given_back USING (item_key, actor_id)
         LEFT JOIN platform_credentials AS credential ON credential.platform_credential_id = actor_id
         ORDER BY actor_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Whether a mark counts in `examination`, of the organisation `transaction`
/// acts for, as one that the comparison may name. `None` where the scopes
/// `held` do not read marks.
pub(crate) async fn load_marked(
    transaction: &mut PgConnection,
    held: &[Scope],
    examination: ExaminationId,
) -> Result<Option<bool>, sqlx::Error> {
    if !held.contains(&Scope::MarksRead) {
        return Ok(None);
    }
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM marks WHERE examination_id = $1 AND counts)")
        .bind(examination)
        .fetch_one(transaction)
        .await
        .map(Some)
}

impl ItemCompared {
    /// The item that `given`, each marker's marks of it beside each other,
    /// tells of, but for one of a single marker.
    fn new((number, item): (Option<u32>, String), given: Vec<MarksOfOutcome>) -> Option<Self> {
        let title = given.first()?.item_title.clone();
        let mut markers: Vec<MarksOfMarker> = Vec::new();
        let mut sums: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        for of_outcome in given {
            let MarksOfOutcome { marker, marks, .. } = of_outcome;
            if markers.last().is_none_or(|last| last.marker != marker) {
                markers.push(MarksOfMarker {
                    marker,
                    marks,
                    decided: of_outcome.decided,
                    returned: of_outcome.returned,
                    means: BTreeMap::new(),
                });
            }
            let Some((outcome, mean)) = of_outcome.outcome.zip(of_outcome.mean) else {
                continue;
            };
            // No examination has as many marks as a float counts exactly.
            #[expect(clippy::cast_precision_loss, reason = "far fewer than 2^53")]
            let count = marks as f64;
            let (sum, all) = sums.entry(outcome.clone()).or_default();
            *sum += mean * count;
            *all += count;
            if marks >= LEAST_WITH_MEAN {
                markers.last_mut()?.means.insert(outcome, mean);
            }
        }
        (markers.len() > 1).then(|| Self {
            item,
            number,
            title,
            means: (sums.into_iter())
                .map(|(outcome, (sum, all))| (outcome, sum / all))
                .collect(),
            markers,
        })
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/markers/comparison",
    operation_id = "compare_markers",
    tag = "marking",
    summary = "Compare the markers of an examination",
    description = "Each item of the examination that more than one marker has marked or returned a response to, with how \
                   many marks each of them gave, their mean from 20 marks on, how many decided between two others, and \
                   how many responses they returned and have not marked since, and the mean of all marks but the \
                   deciding ones. A mark that its marker changed, and one given in another range than the version that \
                   scores its response gives the outcome, are left out.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses((status = 200, description = "The markers of each item", body = MarkersCompared)),
    security(("staff_session" = ["marks:read"]), ("platform_credential" = ["marks:read"])),
)]
pub(crate) async fn compare(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<MarkersCompared>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::MarksRead).await?;
    let settings = found(&mut transaction, examination).await?.settings;
    let given = list(&mut transaction, examination).await?;
    transaction.commit().await?;
    let mut items: BTreeMap<_, Vec<MarksOfOutcome>> = BTreeMap::new();
    for given in given {
        let item = (given.item_number, given.item_key.clone());
        items.entry(item).or_default().push(given);
    }
    let items = items.into_iter();
    Ok(Json(MarkersCompared {
        markers_of_each: match settings.marking {
            MarkingSettings::OneMarker => 1,
            MarkingSettings::TwoMarkers { .. } => 2,
        },
        items: items
            .filter_map(|(item, given)| ItemCompared::new(item, given))
            .collect(),
    }))
}
