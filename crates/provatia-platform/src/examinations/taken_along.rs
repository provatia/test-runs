//! What an entry states of its own, taken along to another examination by a
//! move, or by an addition that names the examination to take it from
//! (`specs/platform/entries` "What is taken along").

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use provatia_api::json_pointer;
use provatia_kernel_client::{ContentDescription, TestId};
use provatia_service::transactions::Transaction;
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::entries::{self, Entry, EntryQuery};
use super::offered_test::read_description;
use super::{Examination, ExaminationState, held, needs};
use crate::api::problem::{ApiError, Code};
use crate::id::{ExaminationId, OrganizationId};
use crate::state::ApiState;

/// What entries of one examination state and the test of the other does not
/// take.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct LeftOut {
    /// Its place in an entry: `/context_values/SUBJECTS`,
    /// `/additional_seconds/P1`, or `/outcomes/SKD`.
    field: String,
    /// The entries that state it.
    entries: usize,
}

/// The test of the examination that entries go to, read before they go.
pub(crate) struct ReadTest {
    /// The test and its version, as the kernel names them.
    tested: (TestId, u32),
    described: Arc<ContentDescription>,
}

/// Whether `entry` states anything of its own.
fn states_anything(entry: &Entry) -> bool {
    !(entry.additional_seconds.is_empty()
        && entry.context_values.is_empty()
        && entry.outcomes.is_empty())
}

/// Whether `to` takes whatever an entry of `from` states: their test is one,
/// each score that it needs from elsewhere in one it needs in the other, and
/// the entries of `from` state nothing else. Those of a draft may, since they
/// are checked again only as it is published, and its test changes until then.
fn takes_everything(from: &Examination, to: &Examination) -> bool {
    from.state != ExaminationState::Draft
        && from.settings.tested() == to.settings.tested()
        && from.settings.cohort_scores == to.settings.cohort_scores
}

/// The test of `to`, where it may not take what one of the entries of `from`
/// that `named` lists states. It is read before the entries change, in
/// `transaction` until the kernel is asked.
///
/// # Errors
///
/// Answers as [`read_description`].
pub(crate) async fn read_test(
    state: &ApiState,
    organization: OrganizationId,
    mut transaction: Transaction,
    (from, to): (ExaminationId, ExaminationId),
    named: &EntryQuery<'_>,
) -> Result<Option<ReadTest>, ApiError> {
    let from = super::load(&mut transaction, from).await?;
    let to = super::load(&mut transaction, to).await?;
    // The change itself refuses an examination that is not there.
    let Some((_, to)) = from
        .zip(to)
        .filter(|(from, to)| !takes_everything(from, to))
    else {
        return Ok(None);
    };
    let listed = entries::list(&mut transaction, named).await?;
    transaction.commit().await?;
    if !listed.iter().any(states_anything) {
        return Ok(None);
    }
    Ok(Some(ReadTest {
        tested: to.settings.tested(),
        described: read_description(state, organization, &to.settings).await?,
    }))
}

/// Gives each of `added`, entries just added to `to`, what the entry of the
/// same candidate record in `former`, entries of `from`, states of its own,
/// but for what the test of `to`, read as `read`, does not take, and returns
/// that.
///
/// # Errors
///
/// Refuses with `examination_changed` where that test was not read, since the
/// entries stated nothing or `to` offered another one then; returns the
/// database's error.
pub(crate) async fn take_along(
    transaction: &mut PgConnection,
    (from, to): (&Examination, &Examination),
    read: Option<&ReadTest>,
    former: &[Entry],
    added: &mut [Entry],
) -> Result<Vec<LeftOut>, ApiError> {
    let former: HashMap<_, _> = former
        .iter()
        .filter(|entry| states_anything(entry))
        .map(|entry| (entry.candidate_record, entry))
        .collect();
    let mut left_out = BTreeMap::new();
    let mut taken = Vec::new();
    for entry in added {
        let Some(stated) = former.get(&entry.candidate_record) else {
            continue;
        };
        let untaken = match read {
            _ if takes_everything(from, to) => Vec::new(),
            Some(read) if read.tested == to.settings.tested() => {
                untaken(&read.described, to, stated)
            }
            _ => {
                return Err(ApiError::new(
                    Code::ExaminationChanged,
                    format!(
                        "the examination {} or an entry of the examination {} was changed \
                         meanwhile: send the request again",
                        to.id, from.id
                    ),
                ));
            }
        };
        let is_taken = |kind, name: &str| !untaken.contains(&json_pointer(&[kind, name]));
        entry.additional_seconds = stated.additional_seconds.clone();
        entry
            .additional_seconds
            .retain(|unit, _| is_taken("additional_seconds", unit));
        entry.context_values = stated.context_values.clone();
        entry
            .context_values
            .retain(|variable| is_taken("context_values", variable));
        entry.outcomes = stated.outcomes.clone();
        entry
            .outcomes
            .retain(|outcome, _| is_taken("outcomes", outcome));
        for field in untaken {
            *left_out.entry(field).or_insert(0) += 1;
        }
        taken.push((&*entry, stated.id));
    }
    entries::update_stated(transaction, &from.settings.title, &taken).await?;
    Ok(left_out
        .into_iter()
        .map(|(field, entries)| LeftOut { field, entries })
        .collect())
}

/// The place in `stated` of each value that the test of `to`, which
/// `described` describes, does not take.
fn untaken(described: &ContentDescription, to: &Examination, stated: &Entry) -> Vec<String> {
    let scores = &to.settings.cohort_scores;
    held::untimed(described, &stated.additional_seconds, &[])
        .into_iter()
        .chain(held::undeclared(described, &stated.context_values, &[]))
        .chain(needs::unneeded(described, &stated.outcomes, scores, &[]))
        .map(|fault| fault.field)
        .collect()
}
