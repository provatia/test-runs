//! What an attempt allows the candidate of an entry beside what the entry
//! and its examination state (`specs/platform/admission` "What an attempt
//! allows"): the test parts it is presented, with their titles, its time, its
//! questions, the scores it asks for, what a wrong answer costs, and whether it
//! shows solutions, from the kernel's description of the test.

use std::sync::Arc;
use std::time::Duration;

use provatia_kernel_client::{ContentDescription, TestId};
use provatia_qti::pnp::PnpDocument;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::penalty::CandidatePenalty;
use super::{EndedEntryToken, Followed, FollowedEntry};
use crate::api::kernel;
use crate::content::outlines::title_seen;
use crate::examinations::entries::Entry;
use crate::examinations::offered_test::{scored_by, soon};
use crate::examinations::part_schedule::ScheduledPart;
use crate::examinations::test_times::{TestTimes, TimeTerms, shown_seconds};
use crate::examinations::{CandidatesRead, Examination};
use crate::id::OrganizationId;
use crate::kernel::numbering::Numbering;
use crate::results::candidate::outcomes_to_pass;
use crate::state::ApiState;

/// How long a request that waits for the kernel to describe a test lets it be
/// after it did not. Chosen, not measured.
const ASKED_AGAIN: Duration = Duration::from_secs(5);

/// The test an entry's attempts are made at, and how long each may run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestOfEntry {
    /// The test and the number of its version.
    test: (TestId, u32),
    /// The version of it whose scoring gives the results.
    scored_by: (TestId, u32),
    /// What decides which of its parts an attempt takes, and how long.
    terms: TimeTerms,
}

impl TestOfEntry {
    /// That of `entry`, of `examination`, whose candidate has `document`.
    pub(super) fn of(
        entry: &Entry,
        examination: &Examination,
        document: Option<&PnpDocument>,
    ) -> Self {
        // `specs/platform/entries` "Context of an entry".
        let values = (examination.settings.context_values).with(&entry.context_values);
        Self {
            test: examination.settings.tested(),
            scored_by: scored_by(examination),
            terms: TimeTerms::new(values, entry.additional_seconds.clone(), document),
        }
    }
}

/// A test part that opens and closes by the clock, as the candidate reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct CandidatePart {
    /// The QTI identifier of the test part.
    test_part: String,
    /// The title of the test part, or those of its outermost sections that
    /// candidates see where it declares none; absent where it has neither, or
    /// the kernel does not describe the test within 1 second.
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
    /// as it is where the kernel does not [`soon`].
    pub(super) async fn with_test(
        mut self,
        state: &ApiState,
        organization: OrganizationId,
    ) -> Self {
        let Some((offered, numbering)) =
            described(state, organization, &self.test_of_entry.test).await
        else {
            return self;
        };
        let times = TestTimes::of(&offered);
        let terms = &self.test_of_entry.terms;
        self.maximum_seconds = shown_seconds(times.maximum(terms));
        if self.maximum_seconds.is_none() && self.part_schedule.is_empty() {
            self.limited_parts_seconds = shown_seconds(times.known_maximum(terms));
        }
        self.part_schedule
            .retain(|scheduled| times.presents(&scheduled.test_part, terms));
        self.questions = numbering.questions();
        self.candidates_read = self.candidates_read.of_test(&offered);
        self.solutions_shown = self.solutions_shown.filter(|_| offered.shows_solutions());
        for part in offered.structure.iter().flat_map(|test| &test.parts) {
            for scheduled in &mut self.part_schedule {
                if scheduled.test_part == part.identifier.as_str() {
                    scheduled.title = title_seen(part);
                }
            }
        }
        // A rescoring may have put another version's scoring in place.
        if let Some((scoring, _)) =
            described(state, organization, &self.test_of_entry.scored_by).await
        {
            self.test_described = true;
            if self.candidates_read != CandidatesRead::Nothing {
                self.to_pass = outcomes_to_pass(&scoring);
            }
            self.penalty = CandidatePenalty::of(&scoring, |part| {
                times.presents(part.identifier.as_str(), terms)
            });
        }
        self
    }
}

impl TestOfEntry {
    /// Waits until the kernel has described the test, for `organization`, and
    /// asks it again [`ASKED_AGAIN`] after it did not.
    async fn until_described(&self, state: &ApiState, organization: OrganizationId) {
        for test in [&self.test, &self.scored_by] {
            while described(state, organization, test).await.is_none() {
                tokio::time::sleep(ASKED_AGAIN).await;
            }
        }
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

    /// As [`TestOfEntry::until_described`]; without an end for a token that
    /// has ended.
    pub(super) async fn until_described(&self, state: &ApiState, organization: OrganizationId) {
        match self {
            Self::Entry(entry) => {
                entry
                    .test_of_entry
                    .until_described(state, organization)
                    .await;
            }
            Self::Ended(_) => std::future::pending().await,
        }
    }
}

/// The description and the numbering of a version of a test of
/// `organization`, or `None` where the kernel does not give them [`soon`].
async fn described(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): &(TestId, u32),
) -> Option<(Arc<ContentDescription>, Arc<Numbering>)> {
    let kept = (state
        .descriptions
        .kept_of_test(organization, (test, *version)))
    .zip(
        state
            .numberings
            .kept_of_test(organization, (test, *version)),
    );
    if kept.is_some() {
        return kept;
    }
    let (reading, test, version) = (state.clone(), test.clone(), *version);
    let read = async move {
        let client = kernel::client(&reading, organization).await?;
        let (descriptions, version) = (&reading.descriptions, (&test, version));
        let numbering = (reading.numberings).of_test(&client, descriptions, organization, version);
        let described = descriptions.of_test(&client, organization, version);
        tokio::try_join!(described, numbering).map_err(|error| kernel::failure(&error))
    };
    soon(state, read).await
}
