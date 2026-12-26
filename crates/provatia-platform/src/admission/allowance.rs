//! What an attempt allows the candidate of an entry beside what the entry
//! and its examination state (`specs/platform/admission` "What an attempt
//! allows"): the time, the questions, the titles of the parts of the test,
//! and whether it shows solutions, from the kernel's description of it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use provatia_kernel_client::{ContentDescription, TestId};
use provatia_qti::pnp::{AdditionalTime, PnpDocument};
use provatia_service::log;
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{EndedEntryToken, Followed, FollowedEntry};
use crate::api::kernel;
use crate::examinations::entries::Entry;
use crate::examinations::part_schedule::ScheduledPart;
use crate::examinations::{Examination, breaks};
use crate::id::OrganizationId;
use crate::kernel::numbering::Numbering;
use crate::state::ApiState;

/// How long the kernel is given to describe the test, without which the
/// candidate reads the rest. Chosen, not measured.
const DESCRIPTION_DEADLINE: Duration = Duration::from_secs(1);

/// The test an entry's attempts are made at, and what each adds to its time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestOfEntry {
    /// The test and the number of its version.
    test: (TestId, u32),
    /// The seconds the entry adds to each timed unit named.
    seconds: BTreeMap<String, u32>,
    /// What the candidate's PNP document adds to the others, if anything.
    additional: Option<AdditionalTime>,
}

impl TestOfEntry {
    /// That of `entry`, of `examination`, whose candidate has `document`.
    pub(super) fn of(
        entry: &Entry,
        examination: &Examination,
        document: Option<&PnpDocument>,
    ) -> Self {
        Self {
            test: examination.settings.tested(),
            seconds: entry.additional_seconds.clone(),
            // The kernel starts no attempt with a time it cannot read.
            additional: document
                .and_then(|document| AdditionalTime::declared(document).ok())
                .flatten(),
        }
    }
}

/// A test part that opens and closes by the clock, as the candidate reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct CandidatePart {
    /// The QTI identifier of the test part.
    test_part: String,
    /// The title of the test part, where it has one; absent too when the
    /// kernel does not describe the test within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
    /// When the part opens.
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    /// When the part closes, but for the additional time of the candidate.
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
}

impl From<&ScheduledPart> for CandidatePart {
    fn from(part: &ScheduledPart) -> Self {
        Self {
            test_part: part.test_part.as_str().to_owned(),
            title: None,
            opens_at: part.opens_at,
            closes_at: part.closes_at,
        }
    }
}

impl Followed {
    /// The entry with what the kernel tells of its test, for `organization`:
    /// as it is where the kernel does not within [`DESCRIPTION_DEADLINE`].
    pub(super) async fn with_test(
        mut self,
        state: &ApiState,
        organization: OrganizationId,
    ) -> Self {
        let Some((described, numbering)) =
            described(state, organization, &self.test_of_entry.test).await
        else {
            return self;
        };
        let TestOfEntry {
            seconds,
            additional,
            ..
        } = &self.test_of_entry;
        self.maximum_seconds =
            breaks::maximum_time(&described, seconds, *additional).map(|time| time.as_secs());
        self.questions = numbering.questions();
        self.candidates_read = self.candidates_read.of_test(&described);
        self.solutions_shown = self.solutions_shown.filter(|_| described.shows_solutions());
        let parts = described.structure.iter().flat_map(|test| &test.parts);
        for part in parts {
            for scheduled in &mut self.part_schedule {
                if scheduled.test_part == part.identifier.as_str() {
                    scheduled.title.clone_from(&part.title);
                }
            }
        }
        self
    }
}

impl EndedEntryToken {
    /// As [`Followed::with_test`].
    async fn with_test(mut self, state: &ApiState, organization: OrganizationId) -> Self {
        if let Some((described, _)) = described(state, organization, &self.test).await {
            self.candidates_read = self.candidates_read.of_test(&described);
        }
        self
    }
}

impl FollowedEntry {
    /// As [`Followed::with_test`].
    pub(super) async fn with_test(self, state: &ApiState, organization: OrganizationId) -> Self {
        match self {
            Self::Entry(entry) => Self::Entry(Box::new(entry.with_test(state, organization).await)),
            Self::Ended(ended) => Self::Ended(ended.with_test(state, organization).await),
        }
    }
}

/// The description and the numbering of a version of a test of
/// `organization`, or `None` where the kernel does not give them within
/// [`DESCRIPTION_DEADLINE`].
async fn described(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): &(TestId, u32),
) -> Option<(Arc<ContentDescription>, Arc<Numbering>)> {
    let version = (test, *version);
    if let Some(kept) = (state.descriptions.kept_of_test(organization, version))
        .zip(state.numberings.kept_of_test(organization, version))
    {
        return Some(kept);
    }
    let read = async {
        let client = kernel::client(state, organization).await.ok()?;
        let numbering =
            state
                .numberings
                .of_test(&client, &state.descriptions, organization, version);
        let described = state.descriptions.of_test(&client, organization, version);
        tokio::try_join!(described, numbering)
            .inspect_err(|error| {
                log::warning(
                    "the kernel did not describe the test of an entry",
                    [("error", json!(log::chain(error)))],
                );
            })
            .ok()
    };
    tokio::time::timeout(DESCRIPTION_DEADLINE, read)
        .await
        .ok()
        .flatten()
}
