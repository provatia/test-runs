//! The scoring of a test apart from the rest of it: its outcome
//! declarations, its outcome processing, and the weights, variable mappings,
//! and categories of its item references. A test whose scoring was wrong is
//! corrected in a later version, by which what candidates took can be scored
//! again as long as nothing else of it differs.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentTest, Controls,
    SectionMember, TestPart, TestPartSection,
};
use crate::extension::Include;
use crate::processing::{OutcomeRule, Rule, SetValue};
use crate::simple_types::Identifier;
use crate::variables::{BaseType, OutcomeDeclaration};

/// A version of a test with what its references name, as reading it with its
/// section documents accepts it.
#[derive(Debug)]
pub struct ResolvedTest<'t, I> {
    /// The test.
    pub test: &'t AssessmentTest,
    /// The section document each of its section references names, by the
    /// identifier of the reference, those in section documents included.
    pub sections: &'t BTreeMap<Identifier, AssessmentSection>,
    /// The item each of its item references names, whatever the item's
    /// version, by the identifier of the reference.
    pub items: &'t BTreeMap<Identifier, I>,
}

/// How a corrected version of a test differs from the one delivered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoringComparison {
    /// Whether the scoring differs.
    pub scoring_differs: bool,
    /// What differs of the scoring, where it has a name. A scoring may
    /// differ in a rule that has none.
    pub changed: BTreeSet<ScoringPart>,
    /// What differs besides the scoring, or in it beyond what candidates
    /// can be scored again by, each once, in the order of the test.
    pub differences: Vec<TestDifference>,
}

/// A part of a test's scoring that people have a name for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoringPart {
    /// The lookup table of an outcome, which converts points to a score.
    ConversionTable,
    /// The mastery value of an outcome, or a rule that sets an outcome that
    /// is true or false, such as whether the test is passed.
    PassMark,
    /// The weight of an item.
    Weight,
}

/// Something of a test that differs and keeps candidates from being scored
/// again by the corrected version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestDifference {
    /// What differs.
    pub kind: TestDifferenceKind,
    /// Where: the title of the test part or section, or its identifier where
    /// it has none; or the interpretation of the outcome, or its identifier.
    /// `None` stands for the whole test.
    pub place: Option<String>,
}

/// What a [`TestDifference`] is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestDifferenceKind {
    /// The items, or the values the test gives their templates.
    Questions,
    /// The parts and sections, their order, or how a candidate goes through
    /// them.
    Arrangement,
    /// A time limit.
    TimeLimit,
    /// A title, a rubric block, a test feedback, or how one is presented.
    Text,
    /// The corrected version does not declare an outcome.
    OutcomeMissing,
    /// An outcome has another type or is given from outside otherwise.
    OutcomeKind,
}

impl<I: Eq> ResolvedTest<'_, I> {
    /// How `corrected`, a later version of the test, differs from it.
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use provatia_qti::{AssessmentTest, ResolvedTest, ScoringPart};
    ///
    /// let test = |mastery: u32| AssessmentTest::read(&format!(r#"
    ///     <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets">
    ///       <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"
    ///           mastery-value="{mastery}"/>
    ///       <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    ///         <qti-assessment-section identifier="S" title="Planets" visible="true">
    ///           <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    ///         </qti-assessment-section>
    ///       </qti-test-part>
    ///     </qti-assessment-test>"#));
    /// let (delivered, corrected) = (test(60)?, test(55)?);
    /// let (sections, items) = (BTreeMap::new(), BTreeMap::from([("I1".parse()?, "mars")]));
    /// let resolved = |test| ResolvedTest { test, sections: &sections, items: &items };
    /// let comparison = resolved(&delivered).compare_scoring(&resolved(&corrected));
    /// assert_eq!(Vec::from_iter(comparison.changed), [ScoringPart::PassMark]);
    /// assert!(comparison.differences.is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn compare_scoring(&self, corrected: &Self) -> ScoringComparison {
        let mut comparing = Comparing {
            delivered: self,
            corrected,
            found: ScoringComparison::default(),
        };
        comparing.test();
        comparing.found
    }
}

/// The comparison of two versions of a test under way. Each function takes
/// the delivered one apart by every member of the model, so that a member the
/// model gains is given a place here before the crate compiles.
struct Comparing<'c, 't, I> {
    delivered: &'c ResolvedTest<'t, I>,
    corrected: &'c ResolvedTest<'t, I>,
    found: ScoringComparison,
}

impl<I: Eq> Comparing<'_, '_, I> {
    fn test(&mut self) {
        let corrected = self.corrected.test;
        let AssessmentTest {
            identifier: _,
            title: _,
            class,
            tool_name: _,
            tool_version: _,
            extensions,
            context_declarations,
            outcome_declarations,
            time_limits,
            stylesheets,
            rubric_blocks,
            test_parts,
            outcome_processing,
            test_feedbacks,
        } = self.delivered.test;
        for declaration in outcome_declarations {
            match corrected.outcome_declaration(&declaration.identifier) {
                Some(other) => self.outcome(declaration, other),
                None => self.differ(
                    true,
                    TestDifferenceKind::OutcomeMissing,
                    Some(name(declaration)),
                ),
            }
        }
        for added in &corrected.outcome_declarations {
            if self
                .delivered
                .test
                .outcome_declaration(&added.identifier)
                .is_none()
            {
                self.found.scoring_differs = true;
                self.change(added.lookup_table.is_some(), ScoringPart::ConversionTable);
                self.change(added.mastery_value.is_some(), ScoringPart::PassMark);
                let given = added.external_scored.is_some();
                self.differ(given, TestDifferenceKind::OutcomeKind, Some(name(added)));
            }
        }
        self.found.scoring_differs |= outcome_processing != &corrected.outcome_processing;
        self.change(
            deciding(self.delivered.test) != deciding(corrected),
            ScoringPart::PassMark,
        );
        self.differ(
            context_declarations != &corrected.context_declarations,
            TestDifferenceKind::Arrangement,
            None,
        );
        self.differ(
            time_limits != &corrected.time_limits,
            TestDifferenceKind::TimeLimit,
            None,
        );
        self.differ(
            (
                class,
                extensions,
                stylesheets,
                rubric_blocks,
                test_feedbacks,
            ) != (
                &corrected.class,
                &corrected.extensions,
                &corrected.stylesheets,
                &corrected.rubric_blocks,
                &corrected.test_feedbacks,
            ),
            TestDifferenceKind::Text,
            None,
        );
        let identifiers = |parts: &[TestPart]| -> Vec<Identifier> {
            parts.iter().map(|part| part.identifier.clone()).collect()
        };
        self.differ(
            identifiers(test_parts) != identifiers(&corrected.test_parts),
            TestDifferenceKind::Arrangement,
            None,
        );
        for part in test_parts {
            let other = corrected
                .test_parts
                .iter()
                .find(|other| other.identifier == part.identifier);
            if let Some(other) = other {
                self.part(part, other);
            }
        }
    }

    fn outcome(&mut self, delivered: &OutcomeDeclaration, corrected: &OutcomeDeclaration) {
        let OutcomeDeclaration {
            identifier: _,
            cardinality,
            base_type,
            view,
            interpretation,
            long_interpretation,
            normal_maximum,
            normal_minimum,
            mastery_value,
            external_scored,
            variable_identifier_ref,
            default_value,
            lookup_table,
            location: _,
        } = delivered;
        let range_differs = (normal_minimum, normal_maximum)
            != (&corrected.normal_minimum, &corrected.normal_maximum);
        self.differ(
            (cardinality, base_type, external_scored)
                != (
                    &corrected.cardinality,
                    &corrected.base_type,
                    &corrected.external_scored,
                )
                || (external_scored.is_some() && range_differs),
            TestDifferenceKind::OutcomeKind,
            Some(name(delivered)),
        );
        self.change(
            lookup_table != &corrected.lookup_table,
            ScoringPart::ConversionTable,
        );
        self.change(
            mastery_value != &corrected.mastery_value,
            ScoringPart::PassMark,
        );
        self.found.scoring_differs |= range_differs
            || (
                view,
                interpretation,
                long_interpretation,
                variable_identifier_ref,
                default_value,
            ) != (
                &corrected.view,
                &corrected.interpretation,
                &corrected.long_interpretation,
                &corrected.variable_identifier_ref,
                &corrected.default_value,
            );
    }

    fn part(&mut self, delivered: &TestPart, corrected: &TestPart) {
        let TestPart {
            identifier,
            title,
            class,
            navigation_mode,
            submission_mode,
            extensions,
            controls,
            rubric_blocks,
            sections,
            test_feedbacks,
            location: _,
        } = delivered;
        let place = Some(titled(title.as_deref(), identifier));
        self.differ(
            (title, class, extensions, rubric_blocks, test_feedbacks)
                != (
                    &corrected.title,
                    &corrected.class,
                    &corrected.extensions,
                    &corrected.rubric_blocks,
                    &corrected.test_feedbacks,
                ),
            TestDifferenceKind::Text,
            place,
        );
        self.differ(
            (navigation_mode, submission_mode)
                != (&corrected.navigation_mode, &corrected.submission_mode),
            TestDifferenceKind::Arrangement,
            place,
        );
        self.controls(controls, &corrected.controls, place);
        self.members(
            sections.iter().map(Held::of_part).collect(),
            corrected.sections.iter().map(Held::of_part).collect(),
            place,
        );
    }

    fn section(&mut self, delivered: &AssessmentSection, corrected: &AssessmentSection) {
        let AssessmentSection {
            identifier,
            title,
            required,
            fixed,
            class,
            visible,
            keep_together,
            extensions,
            controls,
            assembly,
            rubric_blocks,
            members,
            location: _,
        } = delivered;
        let place = Some(titled(Some(title), identifier));
        self.differ(
            (title, class, extensions, rubric_blocks)
                != (
                    &corrected.title,
                    &corrected.class,
                    &corrected.extensions,
                    &corrected.rubric_blocks,
                ),
            TestDifferenceKind::Text,
            place,
        );
        self.differ(
            (
                identifier,
                required,
                fixed,
                visible,
                keep_together,
                assembly,
            ) != (
                &corrected.identifier,
                &corrected.required,
                &corrected.fixed,
                &corrected.visible,
                &corrected.keep_together,
                &corrected.assembly,
            ),
            TestDifferenceKind::Arrangement,
            place,
        );
        self.controls(controls, &corrected.controls, place);
        self.members(
            members.iter().map(Held::of_section).collect(),
            corrected.members.iter().map(Held::of_section).collect(),
            place,
        );
    }

    /// Compares the members of the test part or section at `place`.
    fn members(&mut self, delivered: Vec<Held<'_>>, corrected: Vec<Held<'_>>, place: Option<&str>) {
        let in_step = delivered.len() == corrected.len()
            && delivered
                .iter()
                .zip(&corrected)
                .all(|(member, other)| member.is_as(other));
        if !in_step {
            let questions = |members: &[Held<'_>]| -> BTreeSet<Option<Identifier>> {
                let held = members.iter().filter(|member| member.is_question());
                held.map(|member| member.identifier().cloned()).collect()
            };
            let kind = if questions(&delivered) == questions(&corrected) {
                TestDifferenceKind::Arrangement
            } else {
                TestDifferenceKind::Questions
            };
            self.differ(true, kind, place);
        }
        let corrected: BTreeMap<&Identifier, Held<'_>> = corrected
            .into_iter()
            .filter_map(|member| Some((member.identifier()?, member)))
            .collect();
        for member in delivered {
            let other = member
                .identifier()
                .and_then(|identifier| corrected.get(identifier));
            match (member, other) {
                (Held::Item(delivered), Some(Held::Item(corrected))) => {
                    self.item_ref(delivered, corrected, place);
                }
                (Held::Section(delivered), Some(Held::Section(corrected))) => {
                    self.section(delivered, corrected);
                }
                (Held::SectionRef(delivered), Some(Held::SectionRef(corrected))) => {
                    self.section_ref(delivered, corrected, place);
                }
                _ => {}
            }
        }
    }

    fn section_ref(
        &mut self,
        delivered: &AssessmentSectionRef,
        corrected: &AssessmentSectionRef,
        place: Option<&str>,
    ) {
        let AssessmentSectionRef {
            identifier,
            class,
            href: _,
            extensions,
            location: _,
        } = delivered;
        self.differ(
            (class, extensions) != (&corrected.class, &corrected.extensions),
            TestDifferenceKind::Text,
            place,
        );
        let (delivered, corrected) = (self.delivered, self.corrected);
        if let (Some(delivered), Some(corrected)) = (
            delivered.sections.get(identifier),
            corrected.sections.get(identifier),
        ) {
            self.section(delivered, corrected);
        }
    }

    fn item_ref(
        &mut self,
        delivered: &AssessmentItemRef,
        corrected: &AssessmentItemRef,
        place: Option<&str>,
    ) {
        let AssessmentItemRef {
            identifier,
            required,
            fixed,
            class,
            href: _,
            category,
            extensions,
            controls,
            variable_mappings,
            weights,
            template_defaults,
            location: _,
        } = delivered;
        self.differ(
            self.delivered.items.get(identifier) != self.corrected.items.get(identifier)
                || template_defaults != &corrected.template_defaults,
            TestDifferenceKind::Questions,
            place,
        );
        self.differ(
            (required, fixed) != (&corrected.required, &corrected.fixed),
            TestDifferenceKind::Arrangement,
            place,
        );
        self.differ(
            (class, extensions) != (&corrected.class, &corrected.extensions),
            TestDifferenceKind::Text,
            place,
        );
        self.controls(controls, &corrected.controls, place);
        self.change(weights != &corrected.weights, ScoringPart::Weight);
        self.found.scoring_differs |=
            (category, variable_mappings) != (&corrected.category, &corrected.variable_mappings);
    }

    fn controls(&mut self, delivered: &Controls, corrected: &Controls, place: Option<&str>) {
        let Controls {
            pre_conditions,
            branch_rules,
            item_session_control,
            time_limits,
        } = delivered;
        self.differ(
            (pre_conditions, branch_rules, item_session_control)
                != (
                    &corrected.pre_conditions,
                    &corrected.branch_rules,
                    &corrected.item_session_control,
                ),
            TestDifferenceKind::Arrangement,
            place,
        );
        self.differ(
            time_limits != &corrected.time_limits,
            TestDifferenceKind::TimeLimit,
            place,
        );
    }

    /// Records, when `changed`, that `part` of the scoring changed.
    fn change(&mut self, changed: bool, part: ScoringPart) {
        if changed {
            self.found.scoring_differs = true;
            self.found.changed.insert(part);
        }
    }

    /// Records, when `differs`, a difference of `kind` at `place`, once.
    fn differ(&mut self, differs: bool, kind: TestDifferenceKind, place: Option<&str>) {
        if !differs {
            return;
        }
        let difference = TestDifference {
            kind,
            place: place.map(str::to_owned),
        };
        if !self.found.differences.contains(&difference) {
            self.found.differences.push(difference);
        }
    }
}

/// A member of a test part or a section.
#[derive(Debug, Clone, Copy)]
enum Held<'a> {
    Item(&'a AssessmentItemRef),
    Section(&'a AssessmentSection),
    SectionRef(&'a AssessmentSectionRef),
    Include(&'a Include<SectionMember>),
}

impl<'a> Held<'a> {
    fn of_part(section: &'a TestPartSection) -> Self {
        match section {
            TestPartSection::Section(section) => Self::Section(section),
            TestPartSection::SectionRef(section_ref) => Self::SectionRef(section_ref),
        }
    }

    fn of_section(member: &'a SectionMember) -> Self {
        match member {
            SectionMember::ItemRef(item_ref) => Self::Item(item_ref),
            SectionMember::Section(section) => Self::Section(section),
            SectionMember::SectionRef(section_ref) => Self::SectionRef(section_ref),
            SectionMember::Include(include) => Self::Include(include),
        }
    }

    /// The identifier that no other member of the test has, if it has one.
    fn identifier(&self) -> Option<&'a Identifier> {
        match self {
            Self::Item(item_ref) => Some(&item_ref.identifier),
            Self::Section(section) => Some(&section.identifier),
            Self::SectionRef(section_ref) => Some(&section_ref.identifier),
            Self::Include(_) => None,
        }
    }

    /// Whether it stands for an item: an inclusion, which the model does not
    /// resolve, may.
    fn is_question(&self) -> bool {
        matches!(self, Self::Item(_) | Self::Include(_))
    }

    /// Whether `other` stands in its place: a member of its kind and
    /// identifier, or the same inclusion, nothing of which can be corrected.
    fn is_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Include(include), Self::Include(other)) => include == other,
            _ => {
                std::mem::discriminant(self) == std::mem::discriminant(other)
                    && self.identifier() == other.identifier()
            }
        }
    }
}

/// The title of a test part or section, or its identifier where it has none.
fn titled<'a>(title: Option<&'a str>, identifier: &'a Identifier) -> &'a str {
    let title = title.filter(|title| !title.trim().is_empty());
    title.unwrap_or(identifier.as_str())
}

/// The interpretation of an outcome, or its identifier where it has none.
fn name(declaration: &OutcomeDeclaration) -> &str {
    titled(
        declaration.interpretation.as_deref(),
        &declaration.identifier,
    )
}

/// The rules of the outcome processing of `test` that set an outcome that is
/// true or false, such as whether the test is passed, in order.
fn deciding(test: &AssessmentTest) -> Vec<&OutcomeRule> {
    let decides = |set: &SetValue| {
        test.outcome_declaration(&set.identifier)
            .is_some_and(|declaration| declaration.base_type == Some(BaseType::Boolean))
    };
    test.outcome_processing
        .iter()
        .flat_map(|processing| &processing.rules)
        .filter(|rule| holds(rule, &decides))
        .collect()
}

/// Whether `rule`, or a rule it holds, sets a value `sought`.
fn holds(rule: &OutcomeRule, sought: &impl Fn(&SetValue) -> bool) -> bool {
    rule.set().is_some_and(|(_, set)| sought(set))
        || rule.held().into_iter().any(|rule| holds(rule, sought))
}

#[cfg(test)]
mod tests {
    use super::*;

    use TestDifferenceKind::{
        Arrangement, OutcomeKind, OutcomeMissing, Questions, Text, TimeLimit,
    };

    /// A test with something of every member that a version may change, and
    /// the section document its reference `M` names.
    const TEST: &str = r#"
        <qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="english"
            title="English" class="calm" tool-name="Writer" tool-version="1" data-series="a">
          <qti-context-declaration identifier="ROOM" cardinality="single" base-type="string"/>
          <qti-outcome-declaration identifier="RAW" cardinality="single" base-type="float"
              normal-minimum="0" normal-maximum="2"/>
          <qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="integer"
              interpretation="Score" long-interpretation="scale.html" view="candidate"
              normal-maximum="60" mastery-value="50">
            <qti-default-value><qti-value>0</qti-value></qti-default-value>
            <qti-interpolation-table>
              <qti-interpolation-table-entry source-value="2" target-value="50"/>
            </qti-interpolation-table>
          </qti-outcome-declaration>
          <qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="float"
              external-scored="human" normal-maximum="9"/>
          <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean"/>
          <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
          <qti-time-limits max-time="3600"/>
          <qti-stylesheet href="calm.css" type="text/css"/>
          <qti-rubric-block view="candidate"><qti-content-body><p>Good luck</p></qti-content-body></qti-rubric-block>
          <qti-test-part identifier="P" title="Paper" class="part" navigation-mode="linear"
              submission-mode="individual" data-part="1">
            <qti-pre-condition><qti-base-value base-type="boolean">true</qti-base-value></qti-pre-condition>
            <qti-time-limits max-time="1800"/>
            <qti-rubric-block view="candidate"><qti-content-body><p>First paper</p></qti-content-body></qti-rubric-block>
            <qti-assessment-section identifier="L" title="Listening" class="ears" visible="true"
                required="true" fixed="true" keep-together="true" data-section="1">
              <qti-branch-rule target="EXIT_TEST"><qti-base-value base-type="boolean">false</qti-base-value></qti-branch-rule>
              <qti-item-session-control max-attempts="1"/>
              <qti-time-limits max-time="600"/>
              <qti-selection select="2"/>
              <qti-ordering shuffle="false"/>
              <qti-rubric-block view="candidate"><qti-content-body><p>Listen once</p></qti-content-body></qti-rubric-block>
              <qti-assessment-item-ref identifier="q1" href="q1.xml" class="short" category="ears"
                  required="true" fixed="false" data-item="1">
                <qti-item-session-control show-feedback="false"/>
                <qti-time-limits max-time="60"/>
                <qti-variable-mapping source-identifier="SCORE" target-identifier="POINTS"/>
                <qti-weight identifier="W" value="1"/>
                <qti-template-default template-identifier="N"><qti-base-value base-type="integer">4</qti-base-value></qti-template-default>
              </qti-assessment-item-ref>
              <qti-assessment-item-ref identifier="q2" href="q2.xml"/>
              <qti-assessment-section identifier="L2" title="" visible="false">
                <qti-assessment-item-ref identifier="q3" href="q3.xml"/>
              </qti-assessment-section>
            </qti-assessment-section>
            <qti-assessment-section-ref identifier="M" href="reading.xml" class="ref" data-ref="1"/>
            <qti-test-feedback identifier="OK" outcome-identifier="FEEDBACK" show-hide="show" access="atEnd"><qti-content-body><p>Part done</p></qti-content-body></qti-test-feedback>
          </qti-test-part>
          <qti-outcome-processing>
            <qti-set-outcome-value identifier="RAW">
              <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
            </qti-set-outcome-value>
            <qti-lookup-outcome-value identifier="SCALED"><qti-variable identifier="RAW"/></qti-lookup-outcome-value>
            <qti-outcome-condition><qti-outcome-if>
              <qti-gte><qti-variable identifier="SCALED"/><qti-base-value base-type="integer">50</qti-base-value></qti-gte>
              <qti-set-outcome-value identifier="PASSED"><qti-base-value base-type="boolean">true</qti-base-value></qti-set-outcome-value>
            </qti-outcome-if></qti-outcome-condition>
          </qti-outcome-processing>
          <qti-test-feedback identifier="OK" outcome-identifier="FEEDBACK" show-hide="show" access="atEnd"><qti-content-body><p>Well done</p></qti-content-body></qti-test-feedback>
        </qti-assessment-test>"#;
    const READING: &str = r#"
        <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="R"
            title="Reading" visible="true">
          <qti-time-limits max-time="900"/>
          <qti-assessment-item-ref identifier="q4" href="q4.xml"/>
          <qti-assessment-item-ref identifier="q5" href="q5.xml"/>
        </qti-assessment-section>"#;

    /// A version read from its documents.
    struct Version {
        test: AssessmentTest,
        sections: BTreeMap<Identifier, AssessmentSection>,
        items: BTreeMap<Identifier, String>,
    }

    impl Version {
        fn of(test: &str, reading: &str) -> Self {
            let test = AssessmentTest::read(test).expect("the test is valid");
            let reading = AssessmentSection::read(reading).expect("the section is valid");
            let items = test.item_refs().chain(reading.item_refs());
            Self {
                items: items
                    .map(|item_ref| (item_ref.identifier.clone(), item_ref.href.clone()))
                    .collect(),
                sections: BTreeMap::from([(Identifier::from_static("M"), reading)]),
                test,
            }
        }

        fn resolved(&self) -> ResolvedTest<'_, String> {
            ResolvedTest {
                test: &self.test,
                sections: &self.sections,
                items: &self.items,
            }
        }
    }

    /// The version whose test or section document holds `new` in the place
    /// of `old`, which one of them holds once.
    fn with(old: &str, new: &str) -> Version {
        assert_eq!(
            TEST.matches(old).count() + READING.matches(old).count(),
            1,
            "{old} stands once in the documents"
        );
        Version::of(&TEST.replace(old, new), &READING.replace(old, new))
    }

    fn compared(corrected: &Version) -> ScoringComparison {
        let delivered = Version::of(TEST, READING);
        delivered.resolved().compare_scoring(&corrected.resolved())
    }

    #[test]
    fn a_member_that_may_differ_is_scoring_or_nothing() {
        let named = |part| BTreeSet::from([part]);
        let cases: &[(&str, &str, bool, BTreeSet<ScoringPart>)] = &[
            ("title=\"English\"", "title=\"English 2\"", false, BTreeSet::new()),
            ("tool-name=\"Writer\"", "tool-name=\"Editor\"", false, BTreeSet::new()),
            ("tool-version=\"1\"", "tool-version=\"2\"", false, BTreeSet::new()),
            ("href=\"reading.xml\"", "href=\"reading-2.xml\"", false, BTreeSet::new()),
            ("target-value=\"50\"", "target-value=\"57\"", true, named(ScoringPart::ConversionTable)),
            ("mastery-value=\"50\"", "mastery-value=\"55\"", true, named(ScoringPart::PassMark)),
            (
                "<qti-base-value base-type=\"integer\">50<",
                "<qti-base-value base-type=\"integer\">55<",
                true,
                named(ScoringPart::PassMark),
            ),
            ("identifier=\"W\" value=\"1\"", "identifier=\"W\" value=\"2\"", true, named(ScoringPart::Weight)),
            ("target-identifier=\"POINTS\"", "target-identifier=\"MARKS\"", true, BTreeSet::new()),
            ("category=\"ears\"", "category=\"eyes\"", true, BTreeSet::new()),
            ("normal-minimum=\"0\" normal-maximum=\"2\"", "normal-maximum=\"3\"", true, BTreeSet::new()),
            ("interpretation=\"Score\"", "interpretation=\"Scaled score\"", true, BTreeSet::new()),
            ("long-interpretation=\"scale.html\" ", "", true, BTreeSet::new()),
            ("view=\"candidate\"\n", "view=\"scorer\"\n", true, BTreeSet::new()),
            ("<qti-default-value><qti-value>0", "<qti-default-value><qti-value>1", true, BTreeSet::new()),
            ("<qti-sum>", "<qti-sum><qti-base-value base-type=\"float\">1</qti-base-value>", true, BTreeSet::new()),
            (
                "<qti-outcome-declaration identifier=\"PASSED\"",
                "<qti-outcome-declaration identifier=\"LEVEL\" cardinality=\"single\" base-type=\"string\"/>
                 <qti-outcome-declaration identifier=\"PASSED\"",
                true,
                BTreeSet::new(),
            ),
        ];
        for (old, new, scoring_differs, changed) in cases {
            let comparison = compared(&with(old, new));
            assert_eq!(comparison.differences, [], "{new}");
            assert_eq!(comparison.scoring_differs, *scoring_differs, "{new}");
            assert_eq!(&comparison.changed, changed, "{new}");
        }
    }

    #[test]
    fn a_member_that_may_not_differ_is_named_with_its_place() {
        let cases: &[(&str, &str, TestDifferenceKind, Option<&str>)] = &[
            ("class=\"calm\"", "class=\"loud\"", Text, None),
            ("data-series=\"a\"", "data-series=\"b\"", Text, None),
            ("identifier=\"ROOM\"", "identifier=\"HALL\"", Arrangement, None),
            ("max-time=\"3600\"", "max-time=\"3000\"", TimeLimit, None),
            ("calm.css", "loud.css", Text, None),
            ("Good luck", "Good bye", Text, None),
            ("Well done", "Sit down", Text, None),
            ("identifier=\"P\"", "identifier=\"P1\"", Arrangement, None),
            ("title=\"Paper\"", "title=\"Page\"", Text, Some("Paper")),
            ("class=\"part\"", "class=\"papers\"", Text, Some("Paper")),
            ("navigation-mode=\"linear\"", "navigation-mode=\"nonlinear\"", Arrangement, Some("Paper")),
            ("submission-mode=\"individual\"", "submission-mode=\"simultaneous\"", Arrangement, Some("Paper")),
            ("data-part=\"1\"", "data-part=\"2\"", Text, Some("Paper")),
            ("<qti-pre-condition><qti-base-value base-type=\"boolean\">true", "<qti-pre-condition><qti-base-value base-type=\"boolean\">false", Arrangement, Some("Paper")),
            ("max-time=\"1800\"", "max-time=\"1900\"", TimeLimit, Some("Paper")),
            ("First paper", "Last paper", Text, Some("Paper")),
            ("Part done", "Part gone", Text, Some("Paper")),
            ("identifier=\"M\" href=\"reading.xml\"", "identifier=\"M2\" href=\"reading.xml\"", Arrangement, Some("Paper")),
            ("class=\"ref\"", "class=\"deref\"", Text, Some("Paper")),
            ("data-ref=\"1\"", "data-ref=\"2\"", Text, Some("Paper")),
            ("title=\"Listening\"", "title=\"Hearing\"", Text, Some("Listening")),
            ("class=\"ears\"", "class=\"eyes\"", Text, Some("Listening")),
            ("data-section=\"1\"", "data-section=\"2\"", Text, Some("Listening")),
            ("title=\"Listening\" class=\"ears\" visible=\"true\"", "title=\"Listening\" class=\"ears\" visible=\"false\"", Arrangement, Some("Listening")),
            ("required=\"true\" fixed=\"true\" keep-together", "required=\"false\" fixed=\"true\" keep-together", Arrangement, Some("Listening")),
            ("required=\"true\" fixed=\"true\" keep-together", "required=\"true\" fixed=\"false\" keep-together", Arrangement, Some("Listening")),
            ("keep-together=\"true\"", "keep-together=\"false\"", Arrangement, Some("Listening")),
            ("target=\"EXIT_TEST\"", "target=\"EXIT_TESTPART\"", Arrangement, Some("Listening")),
            ("max-attempts=\"1\"", "max-attempts=\"2\"", Arrangement, Some("Listening")),
            ("max-time=\"600\"", "max-time=\"700\"", TimeLimit, Some("Listening")),
            ("select=\"2\"", "select=\"1\"", Arrangement, Some("Listening")),
            ("shuffle=\"false\"", "shuffle=\"true\"", Arrangement, Some("Listening")),
            ("Listen once", "Listen twice", Text, Some("Listening")),
            ("class=\"short\"", "class=\"long\"", Text, Some("Listening")),
            ("data-item=\"1\"", "data-item=\"2\"", Text, Some("Listening")),
            ("required=\"true\" fixed=\"false\" data-item", "required=\"false\" fixed=\"false\" data-item", Arrangement, Some("Listening")),
            ("show-feedback=\"false\"", "show-feedback=\"true\"", Arrangement, Some("Listening")),
            ("max-time=\"60\"", "max-time=\"70\"", TimeLimit, Some("Listening")),
            ("base-type=\"integer\">4<", "base-type=\"integer\">5<", Questions, Some("Listening")),
            ("href=\"q1.xml\"", "href=\"q9.xml\"", Questions, Some("Listening")),
            ("identifier=\"q2\"", "identifier=\"q9\"", Questions, Some("Listening")),
            ("identifier=\"q3\"", "identifier=\"q9\"", Questions, Some("L2")),
            ("identifier=\"R\"", "identifier=\"R2\"", Arrangement, Some("Reading")),
            ("max-time=\"900\"", "max-time=\"950\"", TimeLimit, Some("Reading")),
            ("href=\"q4.xml\"", "href=\"q9.xml\"", Questions, Some("Reading")),
            (
                "<qti-assessment-item-ref identifier=\"q5\" href=\"q5.xml\"/>",
                "",
                Questions,
                Some("Reading"),
            ),
            (
                "<qti-assessment-item-ref identifier=\"q4\" href=\"q4.xml\"/>\n          <qti-assessment-item-ref identifier=\"q5\" href=\"q5.xml\"/>",
                "<qti-assessment-item-ref identifier=\"q5\" href=\"q5.xml\"/>\n          <qti-assessment-item-ref identifier=\"q4\" href=\"q4.xml\"/>",
                Arrangement,
                Some("Reading"),
            ),
            (
                "<qti-outcome-declaration identifier=\"RAW\" cardinality=\"single\" base-type=\"float\"",
                "<qti-outcome-declaration identifier=\"SUM\" cardinality=\"single\" base-type=\"float\"",
                OutcomeMissing,
                Some("RAW"),
            ),
            ("identifier=\"SCALED\" cardinality=\"single\" base-type=\"integer\"", "identifier=\"SCALED\" cardinality=\"single\" base-type=\"float\"", OutcomeKind, Some("Score")),
            ("identifier=\"FEEDBACK\" cardinality=\"single\"", "identifier=\"FEEDBACK\" cardinality=\"multiple\"", OutcomeKind, Some("FEEDBACK")),
            ("external-scored=\"human\"", "external-scored=\"externalMachine\"", OutcomeKind, Some("ESSAY")),
            ("normal-maximum=\"9\"", "normal-maximum=\"5\"", OutcomeKind, Some("ESSAY")),
            (
                "<qti-outcome-declaration identifier=\"PASSED\"",
                "<qti-outcome-declaration identifier=\"STYLE\" cardinality=\"single\" base-type=\"float\" external-scored=\"human\"/>
                 <qti-outcome-declaration identifier=\"PASSED\"",
                OutcomeKind,
                Some("STYLE"),
            ),
        ];
        for &(old, new, kind, place) in cases {
            let differences = compared(&with(old, new)).differences;
            let expected = TestDifference {
                kind,
                place: place.map(str::to_owned),
            };
            assert!(differences.contains(&expected), "{new}: {differences:?}");
        }
    }
}
