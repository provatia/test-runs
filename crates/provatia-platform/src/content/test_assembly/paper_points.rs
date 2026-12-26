//! What the papers of an assembled test are worth: where a section presents
//! some of its items, and these are worth different points, one candidate can
//! reach more points than another (`specs/platform/examinations` "Papers of
//! unequal worth").

use provatia_qti::decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use utoipa::ToSchema;

use super::qti_document::{PlacedSet, extents};
use super::{Assembly, PartSection};
use crate::id::TestId;

/// What the papers of a test are worth, each the most points to reach with
/// it.
#[derive(Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct PaperPoints {
    /// The points of the paper worth least.
    pub(super) least: f64,
    /// The points of the paper worth most.
    most: f64,
    /// The sections that make the difference, in order.
    #[schema(min_items = 1)]
    pub(super) sections: Vec<UnequalSection>,
}

/// A section that presents some of its items, which are worth different
/// points.
#[derive(Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct UnequalSection {
    /// Its title.
    title: String,
    /// How many of its items each candidate is given.
    #[schema(minimum = 1)]
    select: usize,
    /// How many items it has.
    #[schema(minimum = 2)]
    items: usize,
}

/// The points of the paper worth least and of the one worth most, of a section
/// that presents `select` of its items, or all of them without one, whose
/// `SCORE`s declare `maxima`; `None` where one declares no maximum.
fn worth(maxima: impl Iterator<Item = Option<f64>>, select: Option<usize>) -> Option<(f64, f64)> {
    let mut points: Vec<f64> = maxima.collect::<Option<_>>()?;
    points.sort_by(f64::total_cmp);
    let select = select.unwrap_or(points.len());
    let greatest = &points[points.len() - select..];
    Some((decimal::sum(&points[..select]), decimal::sum(greatest)))
}

/// The most points to reach in such a section, where they are the same for
/// every candidate.
pub(in crate::content) fn maximum(
    maxima: impl Iterator<Item = Option<f64>>,
    select: Option<usize>,
) -> Option<f64> {
    let (least, most) = worth(maxima, select)?;
    least.total_cmp(&most).is_eq().then_some(most)
}

impl PaperPoints {
    /// What the papers of `assembly` are worth, which holds the question sets
    /// `sets`, and whose items' `SCORE`s declare `maxima`, in its order.
    /// `None` where an item declares no maximum.
    pub(super) fn of(
        assembly: &Assembly,
        sets: &[PlacedSet],
        maxima: &[Option<f64>],
    ) -> Option<Self> {
        let mut maxima = maxima.iter().copied();
        let mut placed = sets.iter().map(|set| &set.stored.question_set.title);
        let (mut least, mut most, mut unequal) = (Vec::new(), Vec::new(), Vec::new());
        for (section, (items, select)) in assembly.sections().zip(extents(assembly, sets)) {
            let title = match section {
                PartSection::Stated(section) => &section.title,
                PartSection::QuestionSet(_) => placed.next()?,
            };
            let (fewest, greatest) = worth(maxima.by_ref().take(items), select)?;
            if fewest.total_cmp(&greatest).is_ne() {
                unequal.push(UnequalSection {
                    title: title.clone(),
                    select: select.unwrap_or(items),
                    items,
                });
            }
            least.push(fewest);
            most.push(greatest);
        }
        Some(Self {
            least: decimal::sum(&least),
            most: decimal::sum(&most),
            sections: unequal,
        })
    }
}

/// What the papers of version `version` of `test` are worth, where they are
/// not worth the same and its score is their points, of the organisation
/// `transaction` acts for.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    test: TestId,
    version: i32,
) -> Result<Option<PaperPoints>, sqlx::Error> {
    let held: Option<Option<Json<PaperPoints>>> = sqlx::query_scalar(
        "SELECT paper_points FROM assemblies WHERE test_id = $1 AND version = $2",
    )
    .bind(test.to_string())
    .bind(version)
    .fetch_optional(transaction)
    .await?;
    Ok(held.flatten().map(|Json(points)| points))
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::{Value, json};

    use crate::id::ItemId;

    /// What the papers of a test are worth that has a section which presents
    /// five of six items of 3 points, and one, "Essays", that presents
    /// `select` of the items whose `SCORE`s declare `essays`.
    fn worth(select: &Value, essays: &[Option<f64>]) -> Option<Value> {
        let items = |count| vec![json!({ "item": ItemId::generate() }); count];
        let assembly = serde_json::from_value(json!({
            "title": "Biology",
            "navigation_mode": "nonlinear",
            "parts": [{ "title": "Biology", "sections": [
                { "title": "Choices", "select": 5, "items": items(6) },
                { "title": "Essays", "select": select, "items": items(essays.len()) },
            ] }],
        }))
        .expect("an assembly");
        let maxima = [&[Some(3.0); 6], essays].concat();
        let points = PaperPoints::of(&assembly, &[], &maxima)?;
        Some(serde_json::to_value(points).expect("the points are written"))
    }

    /// The form that is stored, which a later release reads, too.
    #[test]
    fn a_draw_of_2_of_4_questions_of_1_2_3_and_5_points_gives_papers_of_18_to_23() {
        let essays = [5.0, 1.0, 3.0, 2.0].map(Some);
        assert_eq!(
            worth(&json!(2), &essays),
            Some(json!({
                "least": 18.0,
                "most": 23.0,
                "sections": [{ "title": "Essays", "select": 2, "items": 4 }],
            }))
        );
    }

    #[test]
    fn papers_are_worth_the_same_without_a_draw_or_where_it_is_of_equal_points() {
        for (select, essays, points) in [
            (Value::Null, [1.0, 2.0, 3.0, 5.0], 26.0),
            (json!(4), [1.0, 2.0, 3.0, 5.0], 26.0),
            (json!(2), [2.5; 4], 20.0),
        ] {
            assert_eq!(
                worth(&select, &essays.map(Some)),
                Some(json!({ "least": points, "most": points, "sections": [] })),
                "{select}"
            );
        }
    }

    #[test]
    fn a_question_without_a_maximum_leaves_the_papers_unknown() {
        assert_eq!(worth(&json!(1), &[Some(1.0), None]), None);
    }
}
