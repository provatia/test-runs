//! The number of each item of a test, by which a person speaks of it where
//! the kernel names its key. A test whose items each attempt may be given in
//! an order of its own has none.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use futures_util::FutureExt;
use provatia_kernel_client::{Client, QtiIdentifier, RequestError, TestId};
use provatia_qti::{
    AssessmentSection, AssessmentTest, Controls, NavigationMode, SectionAssembly, SectionMember,
    TestPartSection,
};

use super::descriptions::Descriptions;
use super::version_cache::{Kept, VersionCache};
use crate::id::OrganizationId;

/// The bytes of numberings an instance keeps. Chosen: that of a test of 100
/// items was measured at 5,300.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// The numbers of the items of a version of a test, by their keys, and how
/// many questions an attempt at it has, where each has as many.
#[derive(Debug, Default)]
pub(crate) struct Numbering {
    numbers: HashMap<String, u32>,
    questions: Option<u32>,
}

impl Numbering {
    /// The numbering of the test that `document` holds: the number of the
    /// first question of each item reference, counted from 1 in the order it
    /// names them, where an item is as many questions as `questions` gives
    /// for its reference, or one, and has no number where it is none; or no
    /// number at all when it selects or shuffles them, leaves them to a CAT
    /// engine, may pass some over by a pre-condition or a branch rule, or
    /// holds sections in documents of their own.
    pub(crate) fn of(document: &str, questions: &BTreeMap<QtiIdentifier, u32>) -> Self {
        let Ok(test) = AssessmentTest::read(document) else {
            return Self::default();
        };
        let parts = test.test_parts.iter().map(|part| {
            if may_pass_over(&part.controls) {
                return None;
            }
            // QTI ignores the rules within a part navigated in nonlinear mode.
            let is_linear = part.navigation_mode == NavigationMode::Linear;
            Given::all(part.sections.iter().map(|section| match section {
                TestPartSection::Section(section) => Given::of(section, is_linear, questions),
                TestPartSection::SectionRef(_) => None,
            }))
        });
        let Some(given) = Given::all(parts) else {
            return Self::default();
        };
        let mut next = 1;
        let numbered = given.items.into_iter().flatten();
        let numbered = numbered.filter_map(|(key, questions)| {
            let number = next;
            next += questions;
            (questions > 0).then(|| (key.to_owned(), number))
        });
        Self {
            numbers: numbered.collect(),
            questions: Some(given.questions),
        }
    }

    /// How many questions an attempt at the test has, where each has as many.
    pub(crate) fn questions(&self) -> Option<u32> {
        self.questions
    }

    /// The number of the item `key`, if it has one.
    pub(crate) fn get(&self, key: &str) -> Option<u32> {
        self.numbers.get(key).copied()
    }
}

/// Whether `controls` may have an attempt pass over an item, by a
/// pre-condition or a branch rule.
fn may_pass_over(controls: &Controls) -> bool {
    !controls.pre_conditions.is_empty() || !controls.branch_rules.is_empty()
}

/// What every attempt is given of a part of a test, where each is given as
/// many questions of it.
struct Given<'a> {
    questions: u32,
    /// The key of each item, in their order, with how many questions it is;
    /// `None` where attempts may differ in the items or in their order.
    items: Option<Vec<(&'a str, u32)>>,
}

impl<'a> Given<'a> {
    /// What is given of `members`, one after another.
    fn all(members: impl Iterator<Item = Option<Self>>) -> Option<Self> {
        let mut all = Self {
            questions: 0,
            items: Some(Vec::new()),
        };
        for member in members {
            let member = member?;
            all.questions += member.questions;
            all.items = all.items.zip(member.items).map(|(mut items, more)| {
                items.extend(more);
                items
            });
        }
        Some(all)
    }

    /// What is given of `section`, in a part navigated in linear mode where
    /// `is_linear`, an item being as many questions as `questions` gives.
    /// `None` where attempts may be given more or fewer: a rule may pass over
    /// an item, a CAT engine chooses them, a section draws among members of
    /// different sizes, or a section is in a document of its own.
    fn of(
        section: &'a AssessmentSection,
        is_linear: bool,
        questions: &BTreeMap<QtiIdentifier, u32>,
    ) -> Option<Self> {
        let may_pass_over = |controls| is_linear && may_pass_over(controls);
        if may_pass_over(&section.controls) {
            return None;
        }
        let mut members = section.members.iter().map(|member| match member {
            SectionMember::ItemRef(item) if may_pass_over(&item.controls) => None,
            SectionMember::ItemRef(item) => {
                let key = item.identifier.as_str();
                let questions = questions.get(key).copied().unwrap_or(1);
                Some(Self {
                    questions,
                    items: Some(vec![(key, questions)]),
                })
            }
            SectionMember::Section(section) => Self::of(section, is_linear, questions),
            SectionMember::SectionRef(_) => None,
        });
        match &section.assembly {
            SectionAssembly::Adaptive(_) => None,
            SectionAssembly::Rules {
                selection: Some(selection),
                ..
            } => {
                let drawn = u32::try_from(*selection.select.value()).ok()?;
                let first = members.next()??.questions;
                let is_even = members.all(|other| other.is_some_and(|it| it.questions == first));
                is_even.then(|| Self {
                    questions: first.saturating_mul(drawn),
                    items: None,
                })
            }
            SectionAssembly::Rules { ordering, .. } => {
                let mut given = Self::all(members)?;
                let shuffle = ordering.as_ref().and_then(|it| it.shuffle.as_ref());
                if shuffle.is_some_and(|shuffle| *shuffle.value()) {
                    given.items = None;
                }
                Some(given)
            }
        }
    }
}

impl Kept for Numbering {
    fn bytes(&self) -> usize {
        let keys = self.numbers.keys();
        keys.map(|key| size_of::<(String, u32)>() + key.len()).sum()
    }
}

/// The numberings an instance keeps, [`MAX_BYTES`] of them.
#[derive(Debug)]
pub struct Numberings(VersionCache<Numbering>);

impl Numberings {
    /// The numbering of the version `version` of `test`, whose document is
    /// read with `client`, whose tenant is that of `organization`, and whose
    /// description is of `descriptions`, unless it is kept.
    pub(crate) async fn of_test(
        &self,
        client: &Client,
        descriptions: &Descriptions,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Result<Arc<Numbering>, RequestError> {
        let read = async {
            let (document, described) = tokio::try_join!(
                client.read_content_version(test, version),
                descriptions.of_test(client, organization, (test, version)),
            )?;
            let questions = described.questions.as_ref();
            Ok(Numbering::of(
                &document,
                questions.unwrap_or(&BTreeMap::new()),
            ))
        };
        self.0
            .get_or_read(organization, (test, version), read.boxed())
            .await
    }

    /// The numbering of the version `version` of `test`, of the tenant of
    /// `organization`, when it is kept.
    pub(crate) fn kept_of_test(
        &self,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Option<Arc<Numbering>> {
        self.0.get(organization, (test, version))
    }
}

impl Default for Numberings {
    fn default() -> Self {
        Self(VersionCache::of(MAX_BYTES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test of two sections, the first with `rules`, the second with a
    /// section in it.
    fn test(rules: &str) -> String {
        format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                identifier="planets" title="Planets">
              <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
                <qti-assessment-section identifier="S1" title="One" visible="true">
                  {rules}
                  <qti-assessment-item-ref identifier="MOONS" href="moons.xml"/>
                  <qti-assessment-item-ref identifier="ESSAY" href="essay.xml"/>
                </qti-assessment-section>
                <qti-assessment-section identifier="S2" title="Two" visible="true">
                  <qti-assessment-section identifier="S3" title="Three" visible="true">
                    <qti-assessment-item-ref identifier="DUST" href="dust.xml"/>
                  </qti-assessment-section>
                  <qti-assessment-item-ref identifier="RINGS" href="rings.xml"/>
                </qti-assessment-section>
              </qti-test-part>
            </qti-assessment-test>"#
        )
    }

    /// The numbering of the test that `document` holds, each item of which is
    /// one question.
    fn numbered(document: &str) -> Numbering {
        Numbering::of(document, &BTreeMap::new())
    }

    /// The numbers of the items of the test with `rules`.
    fn numbers(rules: &str) -> [Option<u32>; 4] {
        let numbering = numbered(&test(rules));
        ["MOONS", "ESSAY", "DUST", "RINGS"].map(|key| numbering.get(key))
    }

    #[test]
    fn a_numbering_takes_the_bytes_of_its_identifiers_at_least() {
        let long = "M".repeat(1_000);
        let numbering = numbered(&test("").replace("MOONS", &long));
        assert!(numbering.bytes() > 1_000, "{} bytes", numbering.bytes());
    }

    #[test]
    fn the_items_of_a_test_of_a_fixed_order_are_numbered_through_its_sections() {
        assert_eq!(numbers(""), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!(
            numbers(r#"<qti-ordering shuffle="false"/>"#),
            [Some(1), Some(2), Some(3), Some(4)]
        );
        assert_eq!(numbered(&test("")).get("NONE"), None);
    }

    /// platform/admission#Questions that attempts are given as many of
    /// platform/admission#Questions that attempts differ in
    #[test]
    fn a_test_has_a_number_of_questions_where_every_attempt_has_as_many() {
        let several = |key: &str| BTreeMap::from([(QtiIdentifier::from(key.to_owned()), 10)]);
        let count = |rules: &str, of: &str| Numbering::of(&test(rules), &several(of)).questions();

        assert_eq!(count("", "MOONS"), Some(13));
        assert_eq!(
            count(r#"<qti-ordering shuffle="true"/>"#, "MOONS"),
            Some(13)
        );
        assert_eq!(count(r#"<qti-selection select="1"/>"#, "DUST"), Some(12));
        assert_eq!(count(r#"<qti-selection select="1"/>"#, "MOONS"), None);
        assert_eq!(
            count(
                r#"<qti-pre-condition><qti-base-value base-type="boolean">true</qti-base-value></qti-pre-condition>"#,
                "MOONS"
            ),
            None
        );
    }

    /// platform/marking#Essay after an item of several questions
    #[test]
    fn an_item_after_one_of_several_questions_has_the_number_the_candidate_reads() {
        let questions = BTreeMap::from([(QtiIdentifier::from("MOONS".to_owned()), 10)]);
        let numbering = Numbering::of(&test(""), &questions);
        assert_eq!(
            ["MOONS", "ESSAY", "RINGS"].map(|key| numbering.get(key)),
            [Some(1), Some(11), Some(13)]
        );
    }

    /// platform/marking#Essay after a page that asks nothing
    #[test]
    fn an_item_of_no_question_has_no_number_and_changes_none() {
        let questions = BTreeMap::from([(QtiIdentifier::from("MOONS".to_owned()), 0)]);
        let numbering = Numbering::of(&test(""), &questions);
        assert_eq!(
            ["MOONS", "ESSAY", "RINGS"].map(|key| numbering.get(key)),
            [None, Some(1), Some(3)]
        );
    }

    #[test]
    fn a_test_that_shuffles_or_selects_its_items_numbers_none() {
        for rules in [
            r#"<qti-ordering shuffle="true"/>"#,
            r#"<qti-selection select="1"/>"#,
        ] {
            assert_eq!(numbers(rules), [None; 4], "{rules}");
        }
        assert_eq!(numbered("<no-test/>").get("MOONS"), None);
    }

    /// platform/marking#Test that may pass over an item
    #[test]
    fn a_linear_test_that_may_pass_over_an_item_numbers_none() {
        let never = r#"<qti-base-value base-type="boolean">false</qti-base-value>"#;
        let condition = format!("<qti-pre-condition>{never}</qti-pre-condition>");
        let branch = format!(r#"<qti-branch-rule target="EXIT_SECTION">{never}</qti-branch-rule>"#);
        for rule in [&condition, &branch] {
            let item = r#"identifier="MOONS" href="moons.xml""#;
            let linear = test("").replace(
                &format!("<qti-assessment-item-ref {item}/>"),
                &format!("<qti-assessment-item-ref {item}>{rule}</qti-assessment-item-ref>"),
            );
            assert!(AssessmentTest::read(&linear).is_ok(), "{linear}");
            assert_eq!(numbered(&linear).get("RINGS"), None, "{rule}");
            let nonlinear = linear.replace(r#"mode="linear""#, r#"mode="nonlinear""#);
            assert_eq!(numbered(&nonlinear).get("RINGS"), Some(4), "{rule}");
            assert_eq!(numbers(rule), [None; 4], "of a section: {rule}");
        }
    }
}
