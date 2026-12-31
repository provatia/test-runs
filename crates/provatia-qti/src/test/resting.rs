//! Which outcomes of a test rest on another, as its outcome processing says:
//! by the rules alone, whatever values a run meets.

use std::collections::BTreeSet;

use super::AssessmentTest;
use crate::expression::Expression;
use crate::processing::{OutcomeRule, Rule};
use crate::simple_types::Identifier;

impl AssessmentTest {
    /// The outcomes of the test that rest on its outcome `given`, without
    /// `given`: each whose value a rule of outcome processing may read from
    /// it, or may set only where it lets it, by itself or through another such
    /// outcome. One declared with `external-scored` rests on none, since no
    /// rule sets it.
    ///
    /// ```
    /// use provatia_qti::{AssessmentTest, Identifier};
    ///
    /// let test = AssessmentTest::read(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="float"
    ///           external-scored="externalMachine"/>
    ///       <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean"/>
    ///       <qti-outcome-declaration identifier="RIGHT" cardinality="single" base-type="integer"/>
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///       <qti-outcome-processing>
    ///         <qti-set-outcome-value identifier="PASSED">
    ///           <qti-gte>
    ///             <qti-variable identifier="SCALED"/>
    ///             <qti-base-value base-type="float">500</qti-base-value>
    ///           </qti-gte>
    ///         </qti-set-outcome-value>
    ///         <qti-set-outcome-value identifier="RIGHT"><qti-number-correct/></qti-set-outcome-value>
    ///       </qti-outcome-processing>
    ///     </qti-assessment-test>"#)?;
    /// let resting = test.outcomes_resting_on(&Identifier::from_static("SCALED"));
    /// assert_eq!(resting, [&Identifier::from_static("PASSED")].into());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn outcomes_resting_on(&self, given: &Identifier) -> BTreeSet<&Identifier> {
        let mut follower = Follower {
            test: self,
            given,
            resting: BTreeSet::new(),
            may_have_stopped: false,
        };
        if let Some(processing) = &self.outcome_processing {
            follower.follow(&processing.rules, false);
        }
        follower.resting
    }
}

/// Follows the outcome rules of `test` once, in the order they run, since each
/// run sets every outcome anew.
struct Follower<'t, 'g> {
    test: &'t AssessmentTest,
    given: &'g Identifier,
    /// The outcomes found to rest on `given`.
    resting: BTreeSet<&'t Identifier>,
    /// Whether `given` may have ended the run before the rule followed.
    may_have_stopped: bool,
}

impl<'t> Follower<'t, '_> {
    /// Follows `rules`, of which `given` decides whether they run where that
    /// `is_open`.
    fn follow(&mut self, rules: impl IntoIterator<Item = &'t OutcomeRule>, is_open: bool) {
        for rule in rules {
            let rests = is_open
                || self.may_have_stopped
                || (rule.expressions().into_iter()).any(|expression| self.reads(expression));
            if let Some((_, set)) = rule.set().filter(|_| rests) {
                let declared = self.test.outcome_declaration(&set.identifier);
                if declared.is_some_and(|outcome| outcome.external_scored.is_none()) {
                    self.resting.insert(&set.identifier);
                }
            }
            self.may_have_stopped |= rests && matches!(rule, OutcomeRule::ExitTest);
            self.follow(rule.held(), rests);
        }
    }

    /// Whether `expression` reads `given`, or an outcome that rests on it.
    fn reads(&self, expression: &Expression) -> bool {
        let mut reads = false;
        expression.visit(&mut |inner| {
            if let Expression::Variable(variable) = inner {
                let read = &variable.identifier;
                reads |= read == self.given || self.resting.contains(read);
            }
        });
        reads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The outcomes that rest on `GIVEN` in a test of the outcomes `A` to `D`
    /// and `INTERVIEW`, which a person scores, whose outcome processing holds
    /// `rules`.
    fn resting(rules: &str) -> Vec<String> {
        let declared = ["A", "B", "C", "D"].map(|identifier| {
            format!(
                r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float"/>"#
            )
        });
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
              <qti-outcome-declaration identifier="GIVEN" cardinality="single" base-type="float" external-scored="externalMachine"/>
              <qti-outcome-declaration identifier="INTERVIEW" cardinality="single" base-type="float" external-scored="human"/>
              {}
              <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
                <qti-assessment-section identifier="S" title="s" visible="true">
                  <qti-assessment-item-ref identifier="I" href="a.xml"/>
                </qti-assessment-section>
              </qti-test-part>
              <qti-outcome-processing>{rules}</qti-outcome-processing>
            </qti-assessment-test>"#,
            declared.concat()
        ))
        .unwrap_or_else(|error| panic!("{rules}: {error:?}"));
        let resting = test.outcomes_resting_on(&Identifier::from_static("GIVEN"));
        resting.into_iter().map(ToString::to_string).collect()
    }

    /// The rule that gives `outcome` the value of `expression`.
    fn set(outcome: &str, expression: &str) -> String {
        format!(
            r#"<qti-set-outcome-value identifier="{outcome}">{expression}</qti-set-outcome-value>"#
        )
    }

    /// The expression of the value of `outcome`.
    fn value(outcome: &str) -> String {
        format!(r#"<qti-variable identifier="{outcome}"/>"#)
    }

    /// The rule that runs `rules` where `outcome` is 3 or more.
    fn from_3(outcome: &str, rules: &str) -> String {
        let read = value(outcome);
        format!(
            r#"<qti-outcome-condition><qti-outcome-if>
                 <qti-gte>{read}<qti-base-value base-type="float">3</qti-base-value></qti-gte>{rules}
               </qti-outcome-if></qti-outcome-condition>"#
        )
    }

    #[test]
    fn an_outcome_rests_on_what_its_rule_reads_by_itself_or_through_another() {
        let sum = format!("<qti-sum>{}{}</qti-sum>", value("INTERVIEW"), value("B"));
        let rules = [
            set("A", &value("INTERVIEW")),
            set("B", &format!("<qti-sum>{}</qti-sum>", value("GIVEN"))),
            set("C", &sum),
            set("D", &value("I.SCORE")),
        ];
        assert_eq!(resting(&rules.concat()), ["B", "C"]);
        assert_eq!(resting(&rules[0]), Vec::<String>::new());
    }

    #[test]
    fn an_outcome_rests_on_what_decides_whether_its_rule_runs() {
        let one = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
        let nested = from_3("INTERVIEW", &set("A", one));
        assert_eq!(resting(&from_3("GIVEN", &nested)), ["A"]);
        assert_eq!(resting(&nested), Vec::<String>::new());
    }

    #[test]
    fn whatever_is_set_after_the_run_may_have_ended_rests_on_what_ended_it() {
        let one = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
        let ended_by = |outcome: &str| {
            let end = from_3(outcome, "<qti-exit-test/>");
            resting(&[set("A", one), end, set("B", one)].concat())
        };
        assert_eq!(ended_by("GIVEN"), ["B"]);
        assert_eq!(ended_by("INTERVIEW"), Vec::<String>::new());
    }

    #[test]
    fn no_rule_sets_an_outcome_that_is_scored_outside_the_test() {
        assert_eq!(
            resting(&set("INTERVIEW", &value("GIVEN"))),
            Vec::<String>::new()
        );
        assert_eq!(
            resting(&set("GIVEN", &value("GIVEN"))),
            Vec::<String>::new()
        );
    }
}
