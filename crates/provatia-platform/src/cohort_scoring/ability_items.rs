//! What an ability reads of the items of a test themselves
//! (`specs/platform/cohort-scoring`): whether each fits a model of right and
//! wrong answers, before an examination is scored by it ("Questions that fit an
//! ability"), and the greatest score that makes an answer right ("Items of an
//! ability").

use std::collections::{BTreeMap, HashSet};
use std::iter;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{
    AttemptResult, Client, ItemId, ItemVersion, RequestError, ScoredItem, TestId,
};
use provatia_qti::{AssessmentItem, Identifier, OutcomeDeclaration, Single};

use super::computation::{Items, SCORE};
use super::settings::{Structure, structure_of};
use crate::kernel::{REQUESTS_AT_ONCE, Tenant};

/// Why an item does not fit an ability, or why no item of the test is of one:
/// the place of the cohort score among those stated, and the sentence.
pub(crate) type Unfit = (usize, String);

/// Why the items of version `version` of `test` do not fit the abilities among
/// `scores`, read with `client`, where the versions `replaced` score in the
/// place of those that the test presents.
pub(crate) async fn list_unfit(
    client: &Client,
    scores: &[CohortScore],
    (test, version): (&TestId, u32),
    replaced: &[ItemVersion],
) -> Result<Vec<Unfit>, RequestError> {
    let abilities = scores.iter().enumerate();
    let abilities: Vec<(usize, &CohortScore)> = abilities
        .filter(|(_, score)| score.method == Method::Irt2pl)
        .collect();
    if abilities.is_empty() {
        return Ok(Vec::new());
    }
    let pinned = client.get_content_as_of(test, version).await?.items;
    let structure = if abilities.iter().any(|(_, score)| score.items_of.is_some()) {
        structure_of(client, (test, version))
            .await?
            .unwrap_or_default()
    } else {
        Structure::default()
    };
    let mut references: BTreeMap<(ItemId, u32), Vec<String>> = BTreeMap::new();
    for pinned in pinned.unwrap_or_default() {
        let reference = pinned.reference.as_str().to_owned();
        let replacement = replaced.iter().rfind(|of| of.item == pinned.item);
        let version = replacement.map_or(pinned.version, |of| of.version);
        let scored_by = (pinned.item, version);
        references.entry(scored_by).or_default().push(reference);
    }
    let abilities = &abilities;
    let structure = &structure;
    let judged: Vec<Vec<(usize, Result<(), String>)>> = stream::iter(references)
        .map(async |((item, version), references)| {
            let document = client.read_content_version(&item, version).await?;
            let read = document.and_then(|document| {
                AssessmentItem::read(&String::from_utf8_lossy(&document)).ok()
            });
            let of = abilities.iter().filter(|(_, score)| {
                let mut references = references.iter();
                references.any(|reference| is_of(score, structure, reference))
            });
            let judged = of.filter_map(|(place, score)| {
                let fits = match &read {
                    Some(item) => fits(item, score)?,
                    None => Err("is too long to be read alone".to_owned()),
                };
                let named = |why| {
                    let title = read.as_ref().map_or("", |item| &item.title);
                    format!(
                        "rests on the question {} {title:?}, which {why}",
                        references[0]
                    )
                };
                Some((*place, fits.map_err(named)))
            });
            Ok::<_, RequestError>(judged.collect())
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let judged: Vec<(usize, Result<(), String>)> = judged.into_iter().flatten().collect();
    let of_none = (abilities.iter()).filter(|(place, _)| judged.iter().all(|(of, _)| of != place));
    let of_none: Vec<Unfit> = of_none
        .map(|(place, score)| {
            let [a, b] = parameters(score);
            (
                *place,
                format!("rests on no question, since none declares {a} or {b}"),
            )
        })
        .collect();
    let unfit = judged
        .into_iter()
        .filter_map(|(place, fits)| Some((place, fits.err()?)));
    Ok(unfit.chain(of_none).collect())
}

/// Whether the item reference `reference` is of the test part or section that
/// `score` names, or it names none.
fn is_of(score: &CohortScore, structure: &Structure, reference: &str) -> bool {
    let Some(part) = &score.items_of else {
        return true;
    };
    let items = structure.parts.get(part.as_str()).and_then(Option::as_ref);
    items.is_some_and(|items| items.contains(reference))
}

/// The item outcomes that hold the discrimination and the difficulty of the
/// ability `score`.
fn parameters(score: &CohortScore) -> [&Identifier; 2] {
    let (Some(discrimination), Some(difficulty)) = (&score.discrimination, &score.difficulty)
    else {
        unreachable!("an ability has its two parameters");
    };
    [discrimination, difficulty]
}

/// Whether `item` fits the ability `score`, or why it does not; `None` where it
/// declares neither parameter, and is none of its items.
fn fits(item: &AssessmentItem, score: &CohortScore) -> Option<Result<(), String>> {
    let declared = |outcome: &str| {
        let mut declarations = item.outcome_declarations.iter();
        declarations.find(|declaration| declaration.identifier.as_str() == outcome)
    };
    let [a, b] = parameters(score);
    let of = [a, b].map(|parameter| declared(parameter.as_str()));
    if of.iter().all(Option::is_none) {
        return None;
    }
    let [discrimination, difficulty] = of.map(|declaration| declaration.and_then(default_number));
    let greatest = declared(SCORE).and_then(|score| score.normal_maximum.as_ref());
    let why = if difficulty.is_none() {
        format!("gives its difficulty {b} no number")
    } else if let Some(discrimination) = discrimination {
        if discrimination <= 0.0 {
            format!("has the discrimination {discrimination}, and needs one above 0")
        } else if greatest.is_none_or(|greatest| *greatest.value() <= 0.0) {
            format!("declares no normal-maximum of its {SCORE} above 0, so that no answer is right")
        } else if item.scores_in_part() {
            format!(
                "gives an answer a part of its greatest {SCORE}, where the ability knows right \
                 and wrong answers alone"
            )
        } else {
            return Some(Ok(()));
        }
    } else {
        format!("gives its discrimination {a} no number")
    };
    Some(Err(why))
}

/// The number that `declaration` gives its variable to start with, if it does.
fn default_number(declaration: &OutcomeDeclaration) -> Option<f64> {
    match declaration
        .default_value
        .as_ref()?
        .values
        .first()?
        .value
        .value()
    {
        Single::Float(number) => Some(*number),
        #[expect(clippy::cast_precision_loss, reason = "a parameter is far below 2^52")]
        Single::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

impl Items {
    /// Adds what the abilities read of the items of `results`, of the version of
    /// the test that `test` names, unless it is held: their greatest scores,
    /// and, where one that a candidate never opened may be annulled, the items
    /// of the test's references.
    pub(super) async fn add_of(
        &mut self,
        (tenant, client): (&Tenant, &Client),
        (test, version): (&TestId, u32),
        results: &[AttemptResult<Vec<ScoredItem>>],
    ) -> Result<(), RequestError> {
        let opened = results.iter().flat_map(|result| &result.items);
        let versions: HashSet<(ItemId, u32)> = opened
            .map(|item| (item.item.clone(), item.scored_version))
            .filter(|version| !self.greatest.contains_key(version))
            .collect();
        let descriptions = tenant.descriptions();
        let described = descriptions.of_items(client, tenant.organization, versions);
        for (version, described) in described.await? {
            let greatest = described.outcome(SCORE).and_then(|score| score.maximum);
            self.greatest.extend(iter::once(version).zip(greatest));
        }
        let may_leave_annulled = |result: &AttemptResult<Vec<ScoredItem>>| {
            let unopened = result.unopened_items.as_ref();
            !result.annulled_items.is_empty() && unopened.is_some_and(|items| !items.is_empty())
        };
        if self.of_references.is_empty() && results.iter().any(may_leave_annulled) {
            let pinned = client.get_content_as_of(test, version).await?.items;
            let pinned = pinned.into_iter().flatten();
            self.of_references
                .extend(pinned.map(|pinned| (pinned.reference.as_str().to_owned(), pinned.item)));
        }
        Ok(())
    }
}
