//! The number of each item of a test, by which a person speaks of it where
//! the kernel names its key. A test whose items each attempt may be given in
//! an order of its own has none.

use std::collections::{BTreeMap, HashMap};
use std::mem::size_of;
use std::sync::Arc;

use provatia_kernel_client::{Client, QtiIdentifier, RequestError, TestId};
use provatia_qti::{
    AssessmentSection, AssessmentTest, Controls, NavigationMode, SectionAssembly, SectionMember,
    TestPartSection,
};
use quick_cache::Weighter;
use quick_cache::sync::Cache;

use super::descriptions::Descriptions;
use crate::id::OrganizationId;

/// The bytes of numberings an instance keeps: those of some 600 tests of 100
/// items. Chosen, not measured.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// The numberings [`MAX_BYTES`] is expected to hold, by which the cache
/// sizes its table.
const EXPECTED_NUMBERINGS: usize = 512;

/// An organisation, a test of its tenant, and the number of a version.
type Key = (OrganizationId, String, u32);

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
        let count = question_count(&test, questions);
        let mut keys = Vec::new();
        let is_fixed = test.test_parts.iter().all(|part| {
            // QTI ignores the rules within a part navigated in nonlinear mode.
            let is_linear = part.navigation_mode == NavigationMode::Linear;
            !may_pass_over(&part.controls)
                && part.sections.iter().all(|section| match section {
                    TestPartSection::Section(section) => add_fixed(section, is_linear, &mut keys),
                    TestPartSection::SectionRef(_) => false,
                })
        });
        if !is_fixed {
            return Self {
                numbers: HashMap::new(),
                questions: count,
            };
        }
        let mut next = 1;
        let numbered = keys.into_iter().filter_map(|key| {
            let number = next;
            next += questions
                .get(&QtiIdentifier::from(key.clone()))
                .copied()
                .unwrap_or(1);
            (next > number).then_some((key, number))
        });
        Self {
            numbers: numbered.collect(),
            questions: count,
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

/// Adds to `keys` the keys of the items of `section`, in order; `false` when
/// an attempt may be given them in another order, or not all of them.
/// `is_linear` is whether its test part is navigated in linear mode.
fn add_fixed(section: &AssessmentSection, is_linear: bool, keys: &mut Vec<String>) -> bool {
    let is_fixed = match &section.assembly {
        SectionAssembly::Adaptive(_) => false,
        SectionAssembly::Rules {
            selection,
            ordering,
        } => {
            let shuffles = ordering
                .as_ref()
                .and_then(|ordering| ordering.shuffle.as_ref())
                .is_some_and(|shuffle| *shuffle.value());
            selection.is_none() && !shuffles
        }
    };
    is_fixed
        && !(is_linear && may_pass_over(&section.controls))
        && section.members.iter().all(|member| match member {
            SectionMember::ItemRef(item) => {
                keys.push(item.identifier.as_str().to_owned());
                !(is_linear && may_pass_over(&item.controls))
            }
            SectionMember::Section(section) => add_fixed(section, is_linear, keys),
            SectionMember::SectionRef(_) | SectionMember::Include(_) => false,
        })
}

/// How many questions an attempt at `test` has, `questions` giving those of
/// an item as in [`Numbering::of`]; `None` where attempts may differ in it: a
/// rule may pass over an item, a CAT engine chooses them, a section draws
/// among members of different sizes, or a section is in a document of its own.
fn question_count(test: &AssessmentTest, questions: &BTreeMap<QtiIdentifier, u32>) -> Option<u32> {
    test.test_parts
        .iter()
        .map(|part| {
            let is_linear = part.navigation_mode == NavigationMode::Linear;
            if may_pass_over(&part.controls) {
                return None;
            }
            part.sections
                .iter()
                .map(|section| match section {
                    TestPartSection::Section(section) => count_in(section, is_linear, questions),
                    TestPartSection::SectionRef(_) => None,
                })
                .sum::<Option<u32>>()
        })
        .sum()
}

/// As [`question_count`], of `section` in a part that is navigated in linear
/// mode where `is_linear`.
fn count_in(
    section: &AssessmentSection,
    is_linear: bool,
    questions: &BTreeMap<QtiIdentifier, u32>,
) -> Option<u32> {
    if is_linear && may_pass_over(&section.controls) {
        return None;
    }
    let mut members = section.members.iter().map(|member| match member {
        SectionMember::ItemRef(item) if is_linear && may_pass_over(&item.controls) => None,
        SectionMember::ItemRef(item) => {
            let key = QtiIdentifier::from(item.identifier.as_str().to_owned());
            Some(questions.get(&key).copied().unwrap_or(1))
        }
        SectionMember::Section(section) => count_in(section, is_linear, questions),
        SectionMember::SectionRef(_) | SectionMember::Include(_) => None,
    });
    match &section.assembly {
        SectionAssembly::Adaptive(_) => None,
        SectionAssembly::Rules { selection, .. } => match selection {
            None => members.sum(),
            Some(selection) => {
                let first = members.next()??;
                let drawn = u32::try_from(*selection.select.value()).ok()?;
                members
                    .all(|other| other == Some(first))
                    .then(|| first.saturating_mul(drawn))
            }
        },
    }
}

/// The numberings an instance keeps, since a version never changes, the
/// least used making way for another.
#[derive(Debug)]
pub struct Numberings(Cache<Key, Arc<Numbering>, Bytes>);

impl Numberings {
    /// The numbering of the version `version` of `test`, whose document is
    /// read with `client`, whose tenant is that of `organization`, and whose
    /// description is of `descriptions`, unless it is kept. A document longer
    /// than the client reads gives no numbers.
    pub(crate) async fn of_test(
        &self,
        client: &Client,
        descriptions: &Descriptions,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Result<Arc<Numbering>, RequestError> {
        let key = (organization, test.as_str().to_owned(), version);
        let read = async {
            let (document, described) = tokio::try_join!(
                client.read_content_version(test, version),
                descriptions.of_test(client, organization, (test, version)),
            )?;
            let document = document.unwrap_or_default();
            let document = String::from_utf8_lossy(&document);
            Ok(Arc::new(Numbering::of(&document, &described.questions)))
        };
        self.0.get_or_insert_async(&key, Box::pin(read)).await
    }

    /// The numbering of the version `version` of `test`, of the tenant of
    /// `organization`, when it is kept.
    pub(crate) fn kept_of_test(
        &self,
        organization: OrganizationId,
        (test, version): (&TestId, u32),
    ) -> Option<Arc<Numbering>> {
        self.0
            .get(&(organization, test.as_str().to_owned(), version))
    }
}

impl Default for Numberings {
    fn default() -> Self {
        Self(Cache::with_weighter(EXPECTED_NUMBERINGS, MAX_BYTES, Bytes))
    }
}

/// Weighs a numbering by the memory it and its key take.
#[derive(Debug, Clone)]
struct Bytes;

impl Weighter<Key, Arc<Numbering>> for Bytes {
    fn weight(&self, (_, id, _): &Key, numbering: &Arc<Numbering>) -> u64 {
        let keys: usize = numbering
            .numbers
            .keys()
            .map(|key| size_of::<(String, u32)>() + key.len())
            .sum();
        let bytes = size_of::<Key>() + id.len() + size_of::<Numbering>() + keys;
        u64::try_from(bytes).expect("a numbering's size is a u64")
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
