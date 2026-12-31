//! Which outcomes of a test rest on one that a program outside it scores, as
//! the rules of the test say, which the instance reads in the test's document.
//! The kernel names the outcomes that rest on a score still awaited, and does
//! not know when a cohort score that it holds counts no more.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use futures_util::FutureExt;
use provatia_kernel_client::{Client, RequestError, TestId};
use provatia_qti::{AssessmentTest, ExternalScored};

use super::version_cache::{Kept, VersionCache};
use crate::id::OrganizationId;

/// The bytes of what an instance keeps of tests. Chosen, not measured.
const MAX_BYTES: u64 = 1024 * 1024;

/// The outcomes of a version of a test that rest on each of those that a
/// program outside it scores; `None` where its document holds no test.
#[derive(Debug)]
pub(crate) struct Dependence(Option<HashMap<String, BTreeSet<String>>>);

impl Dependence {
    /// That of the test that `document` holds.
    fn of(document: &str) -> Self {
        let test = AssessmentTest::read(document).ok();
        Self(test.map(|test| {
            let declared = test.outcome_declarations.iter();
            let scored = declared
                .filter(|outcome| outcome.external_scored == Some(ExternalScored::ExternalMachine));
            let resting = scored.map(|outcome| {
                let resting = test.outcomes_resting_on(&outcome.identifier);
                let resting = resting.into_iter().map(ToString::to_string).collect();
                (outcome.identifier.to_string(), resting)
            });
            resting.collect()
        }))
    }

    /// Whether the test's outcome `outcome` may rest on `scored`, one that a
    /// program outside the test scores.
    pub(crate) fn may_rest(&self, outcome: &str, scored: &str) -> bool {
        let Self(Some(of_each)) = self else {
            return true;
        };
        (of_each.get(scored)).is_none_or(|resting| resting.contains(outcome))
    }
}

impl Kept for Dependence {
    fn bytes(&self) -> usize {
        let of_one = |outcome: &String| size_of::<String>() + outcome.len();
        let of_each = self.0.iter().flatten();
        of_each
            .map(|(scored, resting)| {
                size_of::<BTreeSet<String>>()
                    + of_one(scored)
                    + resting.iter().map(of_one).sum::<usize>()
            })
            .sum()
    }
}

/// The dependences an instance keeps, [`MAX_BYTES`] of them.
#[derive(Debug)]
pub(crate) struct Dependences(VersionCache<Dependence>);

impl Dependences {
    /// That of the version `version` of `test`, whose document is read with
    /// `client`, whose tenant is that of `organization`, unless it is kept.
    pub(crate) async fn of_test(
        &self,
        client: &Client,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Result<Arc<Dependence>, RequestError> {
        let read = async {
            let document = client.read_content_version(test, version).await?;
            Ok(Dependence::of(&document))
        };
        self.0
            .get_or_read(organization, (test, version), read.boxed())
            .await
    }
}

impl Default for Dependences {
    fn default() -> Self {
        Self(VersionCache::of(MAX_BYTES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_not_known_of_a_test_may_rest_on_a_score() {
        let test = Dependence::of(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                identifier="planets" title="Planets">
              <qti-outcome-declaration identifier="SCALED" cardinality="single"
                  base-type="float" external-scored="externalMachine"/>
              <qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="float"/>
              <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
              <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
                <qti-assessment-section identifier="S" title="One" visible="true">
                  <qti-assessment-item-ref identifier="MOONS" href="moons.xml"/>
                </qti-assessment-section>
              </qti-test-part>
              <qti-outcome-processing>
                <qti-set-outcome-value identifier="GRADE">
                  <qti-variable identifier="SCALED"/>
                </qti-set-outcome-value>
              </qti-outcome-processing>
            </qti-assessment-test>"#,
        );

        assert!(test.may_rest("GRADE", "SCALED"));
        assert!(!test.may_rest("TOTAL", "SCALED"));
        assert!(test.may_rest("TOTAL", "ANOTHER"));
        assert!(Dependence::of("<no-test/>").may_rest("TOTAL", "SCALED"));
    }
}
