//! What an attempt allows the candidate of an entry beside what the entry
//! and its examination state (`specs/platform/admission` "What an attempt
//! allows"): the test parts it is presented, with their titles, its time, its
//! questions, the scores it asks for, what a wrong answer costs, and whether it
//! shows solutions, from the kernel's description of the test.

use std::sync::Arc;

use provatia_kernel_client::{ContentDescription, PartStructureDescription, TestId};
use provatia_qti::pnp::PnpDocument;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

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

/// Where a wrong answer to a question of an attempt can take points away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct CandidatePenalty {
    /// The titles of the test parts, and of the sections of others, that hold
    /// such a question; none where each one with a question does, where the
    /// rules of a question do not show what a wrong answer costs, and where
    /// candidates see no title of a place that holds one.
    sections: Vec<String>,
    /// Whether a question left without an answer takes none away.
    spares_blanks: bool,
}

impl CandidatePenalty {
    /// That of an attempt which is presented `parts`, in their order.
    fn of<'a>(parts: impl Iterator<Item = &'a PartStructureDescription>) -> Option<Self> {
        let mut places = Vec::new();
        let (mut is_named, mut is_everywhere, mut spares_blanks) = (true, true, true);
        for part in parts {
            // The outermost section around each depth that candidates see.
            let mut seen: Vec<Option<&String>> = Vec::new();
            let mut costing = Vec::new();
            let mut is_whole = true;
            for section in &part.sections {
                seen.truncate(section.depth as usize);
                let around = seen.last().copied().flatten();
                let place = around.or_else(|| section.visible.then_some(&section.title));
                seen.push(place);
                if let Some(penalty) = &section.penalty {
                    is_named &= penalty.shown;
                    spares_blanks &= penalty.spares_blanks;
                    costing.push(place.or(part.title.as_ref()).cloned());
                } else {
                    is_whole &= section.item_references.is_empty();
                }
            }
            is_everywhere &= is_whole;
            if is_whole && !costing.is_empty() {
                costing = vec![title_seen(part)];
            }
            costing.dedup();
            places.extend(costing);
        }
        (!places.is_empty()).then(|| {
            let named = (is_named && !is_everywhere).then_some(places);
            let named = named.and_then(|places| places.into_iter().collect::<Option<_>>());
            Self {
                sections: named.unwrap_or_default(),
                spares_blanks,
            }
        })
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
            if self.candidates_read != CandidatesRead::Nothing {
                self.to_pass = outcomes_to_pass(&scoring);
            }
            let parts = scoring.structure.iter().flat_map(|test| &test.parts);
            self.penalty = CandidatePenalty::of(
                parts.filter(|part| times.presents(part.identifier.as_str(), terms)),
            );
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

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    /// A section of `questions` at `depth`, which candidates see, and where a
    /// wrong answer costs what `penalty` says.
    fn section(title: &str, (depth, questions): (u32, usize), penalty: &Value) -> Value {
        json!({
            "identifier": title, "title": title, "depth": depth, "visible": true,
            "item_references": vec!["I"; questions], "penalty": penalty,
        })
    }

    /// `section`, which candidates do not see.
    fn unseen(mut section: Value) -> Value {
        section["visible"] = json!(false);
        section
    }

    /// What an entry reads of a test of `parts`, each its title, if any, and
    /// its sections.
    fn told(parts: &[(Option<&str>, &[Value])]) -> Value {
        let parts = parts.iter().map(
            |(title, sections)| json!({ "identifier": "P", "title": title, "sections": sections }),
        );
        let structure = json!({ "parts": parts.collect::<Vec<_>>() });
        let described = answer("ContentDescription", json!({ "structure": structure }));
        let described: ContentDescription =
            serde_json::from_value(described).expect("a description");
        let parts = described.structure.iter().flat_map(|test| &test.parts);
        serde_json::to_value(CandidatePenalty::of(parts)).expect("a value")
    }

    /// platform/admission#Points taken in two of three parts
    /// platform/admission#Points taken in one section of a part
    /// platform/admission#Points taken everywhere
    /// platform/admission#Points that may be taken in another section
    /// platform/admission#Points taken in a question set
    /// platform/admission#Points taken in a section that candidates are not to see
    #[test]
    fn a_candidate_reads_where_a_wrong_answer_costs_points() {
        let costs = &json!({ "shown": true, "spares_blanks": true });
        let costs_blanks = &json!({ "shown": true, "spares_blanks": false });
        let may_cost = &json!({ "shown": false, "spares_blanks": false });
        let free = &Value::Null;
        let verbal = [section("V", (0, 0), free), section("V1", (1, 2), costs)];
        let logic = [section("Logic", (0, 1), costs)];
        let words = section("Words", (0, 1), costs_blanks);
        let passages = section("Passages", (0, 1), free);
        let set = section("Set of 2024", (1, 1), costs);
        let drawn = section("Drawn", (0, 0), free);
        let within = section("Within", (1, 1), costs);
        let on_trial = unseen(section("On trial", (0, 1), costs));
        let read = |sections: &[&str], spares_blanks: bool| json!({ "sections": sections, "spares_blanks": spares_blanks });
        let english = [words.clone(), passages.clone()];
        for (parts, expected) in [
            (
                &[
                    (Some("Verbal"), &verbal[..]),
                    (None, &logic),
                    (Some("English"), &english[1..]),
                ][..],
                read(&["Verbal", "Logic"], true),
            ),
            (&[(Some("English"), &english)], read(&["Words"], false)),
            (
                &[(Some("Verbal"), &verbal), (None, &logic)],
                read(&[], true),
            ),
            (&[(Some("English"), &english[1..])], Value::Null),
            // The rules of a question are not read.
            (
                &[
                    (None, &logic),
                    (
                        None,
                        &[passages.clone(), section("Rules", (0, 1), may_cost)],
                    ),
                ],
                read(&[], false),
            ),
            (
                &[(
                    None,
                    &[passages.clone(), section("Rules", (0, 1), may_cost)],
                )],
                read(&[], false),
            ),
            // The section that candidates see around a question set.
            (
                &[(
                    None,
                    &[drawn.clone(), set.clone(), set.clone(), passages.clone()],
                )],
                read(&["Drawn"], true),
            ),
            (
                &[(None, &[unseen(drawn), within, passages.clone()])],
                read(&["Within"], true),
            ),
            // The part in place of a section that they do not see.
            (
                &[(Some("English"), &[passages.clone(), on_trial.clone()])],
                read(&["English"], true),
            ),
            (
                &[(None, &[passages.clone(), on_trial.clone()])],
                read(&[], true),
            ),
            (
                &[
                    (None, &[section("Seen", (0, 1), costs), on_trial.clone()]),
                    (None, &english[1..]),
                ],
                read(&["Seen"], true),
            ),
            (
                &[(None, &[on_trial]), (None, &english[1..])],
                read(&[], true),
            ),
        ] {
            assert_eq!(told(parts), expected, "{parts:?}");
        }
    }
}
