//! Assemblies: what an author states of a test the assessment platform
//! writes (`specs/platform/test-assembly`), kept for each version of the
//! test, so that it is returned and revised. The module owns the table
//! `assemblies`.

pub(crate) mod endpoints;
pub mod qti_document;
pub(crate) mod storing;

use std::collections::HashSet;

use provatia_kernel_client::ResourceId;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use utoipa::ToSchema;

use super::questions::documents::texts::Text;
use crate::id::{ItemId, OrganizationId, SectionId, TestId};

provatia_api::named_values! {
    /// How a candidate moves through the items of an assembled test.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum NavigationMode(
        "a navigation mode",
        "How a candidate moves through the items of a test: `linear`, in order without returning \
         to an item left, or `nonlinear`, to any item in any order."
    ) {
        /// In order, without returning to an item left.
        Linear = "linear",
        /// To any item, in any order.
        Nonlinear = "nonlinear",
    }
}

provatia_api::named_values! {
    /// When a candidate reads the explanations of a test.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum ExplanationsShown(
        "a value of when explanations are shown",
        "When a candidate reads the explanation of each item of a test, its feedback: after the test, \
         or after each item, as they submit it."
    ) {
        /// After the test, in the review that the examination allows.
        #[default]
        AfterTest = "after_test",
        /// After each item, as the candidate submits it, during the test.
        AfterEachItem = "after_each_item",
    }
}

provatia_api::named_values! {
    /// What the score of an assembled test is.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum ScoreScale(
        "a scale of a score",
        "What the score of a test is: `points`, or `out_of_100`, the points multiplied by 100 and divided by \
         the maximum of all the questions the candidate was given, seen or not, rounded to 2 decimals, a \
         half upwards, and no less than 0."
    ) {
        /// The candidate's points.
        #[default]
        Points = "points",
        /// Their share of the most points to reach, out of 100.
        OutOf100 = "out_of_100",
    }
}

provatia_api::named_values! {
    /// What candidates read a score of beside the test's.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShownEach(
        "what a score is of",
        "What candidates read a score of after that of the test: each `section`, by its title, or \
         each `topic` that its items have when the version is assembled, by its words."
    ) {
        /// Each section, a question set in the place of one among them.
        Section = "section",
        /// Each topic of its items.
        Topic = "topic",
    }
}

/// What a test is assembled from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Assembly {
    /// The test's title.
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    /// How a candidate moves through the items of a test part. From one test
    /// part to the next they go forward alone, whichever it is.
    pub navigation_mode: NavigationMode,
    /// When a candidate reads the explanation of each item, its feedback:
    /// `after_test`, which is taken when absent from a request, in the review
    /// that the examination allows; or `after_each_item`, as they submit the
    /// item, whatever the examination says. An adaptive item needs
    /// `after_each_item`: the test otherwise takes one response of each item.
    #[serde(default)]
    #[schema(required = false, default = "after_test")]
    pub explanations_shown: ExplanationsShown,
    /// The seconds a candidate has for the test; no limit of its own when
    /// absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 86400)]
    pub time_limit_seconds: Option<i32>,
    /// The seconds before which a candidate cannot end it, at most its time
    /// limit; none when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 86400)]
    pub least_time_seconds: Option<i32>,
    /// What candidates read with each of its items, such as how to answer:
    /// a text of a question, without pictures and sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, required = false, nullable = false)]
    pub instructions: Option<String>,
    /// What the test's score is; those of its test parts, sections, and
    /// topics are points whichever it is. Every item of a score out of 100
    /// declares a maximum, and no candidate is given questions that hold no
    /// point together.
    #[serde(default)]
    #[schema(required = false, default = "points")]
    pub score_scale: ScoreScale,
    /// The least score of the test with which a candidate passes, of at most
    /// 2 decimals and at most the test's maximum, where it declares one: 100
    /// where its score is out of 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub pass_score: Option<f64>,
    /// The label, of 1 to 100 characters, by which candidates read whether
    /// they passed, which the test declares as its outcome `PASS`; given
    /// where the test or a section has a `pass_score`, and nowhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, min_length = 1, max_length = 100)]
    pub pass_label: Option<String>,
    /// The scores that candidates read, with whether they passed 20 at most.
    /// When absent they read the test's alone, labelled in their language, or,
    /// where it has a `pass_label`, whether they passed alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub scores_shown: Option<ScoresShown>,
    /// Its test parts, in order, with at most 100 sections and 1,000 items
    /// in all, those of its question sets among them.
    #[schema(min_items = 1, max_items = 50)]
    pub parts: Vec<AssemblyPart>,
}

/// The scores that candidates read, which the test declares for the view
/// `candidate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ScoresShown {
    /// The label, of 1 to 100 characters, by which they read the test's.
    #[schema(min_length = 1, max_length = 100)]
    pub total_label: String,
    /// What they read a score of after it; of nothing when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub each: Option<ShownEach>,
    /// The label, of 1 to 100 characters, by which they read the score of the
    /// items without a topic; required where they read that of each topic and
    /// the test holds such an item, and given there alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, min_length = 1, max_length = 100)]
    pub without_topic_label: Option<String>,
}

impl Assembly {
    /// Whether candidates read a score of `each` of it.
    #[must_use]
    pub fn shows(&self, each: ShownEach) -> bool {
        let shown = self.scores_shown.as_ref();
        shown.is_some_and(|shown| shown.each == Some(each))
    }

    /// Whether the test or a section of it has a least score.
    #[must_use]
    pub fn has_pass_mark(&self) -> bool {
        let of_sections = self.sections().map(PartSection::pass_score);
        of_sections
            .chain([self.pass_score])
            .any(|least| least.is_some())
    }

    /// Its sections, in order.
    pub fn sections(&self) -> impl Iterator<Item = &PartSection> {
        self.parts.iter().flat_map(|part| &part.sections)
    }

    /// The items it names, in the order of its sections.
    pub fn items(&self) -> impl Iterator<Item = &AssemblyItem> {
        self.sections().flat_map(PartSection::items)
    }

    /// The question sets it names, in the order of its sections.
    pub fn question_sets(&self) -> impl Iterator<Item = &SetInTest> {
        self.sections().filter_map(|section| match section {
            PartSection::Stated(_) => None,
            PartSection::QuestionSet(set) => Some(set),
        })
    }

    /// The QTI identifiers that its test parts and sections have.
    #[must_use]
    pub fn identifiers(&self) -> HashSet<String> {
        let parts = self.parts.iter().map(|part| part.qti_identifier.as_deref());
        let sections = self.sections().map(PartSection::qti_identifier);
        let identifiers = parts.chain(sections).flatten();
        identifiers.map(ToOwned::to_owned).collect()
    }

    /// Gives each test part and section stated without a QTI identifier one
    /// unique within the test: `P` or `S` and the first number that makes one
    /// no other has and that `earlier`, those of the versions before it,
    /// lacks.
    pub fn identify(&mut self, earlier: HashSet<String>) {
        let mut used = self.identifiers();
        used.extend(earlier);
        for part in &mut self.parts {
            part.qti_identifier
                .get_or_insert_with(|| unused("P", &mut used));
            for section in &mut part.sections {
                let identifier = match section {
                    PartSection::Stated(section) => &mut section.qti_identifier,
                    PartSection::QuestionSet(set) => &mut set.qti_identifier,
                };
                identifier.get_or_insert_with(|| unused("S", &mut used));
            }
        }
    }
}

/// The first of `letter` and a number from 1 that `used` lacks, which is
/// added to it.
pub(crate) fn unused(letter: &str, used: &mut HashSet<String>) -> String {
    // Of the first `used.len() + 1` numbers, one at least is not used.
    let identifier = (1..=used.len() + 1)
        .map(|number| format!("{letter}{number}"))
        .find(|identifier| !used.contains(identifier))
        .expect("of n + 1 identifiers, n used leave one");
    used.insert(identifier.clone());
    identifier
}

/// What a candidate may do at the items of a test part or a section.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Rules {
    /// How often a candidate may submit an item, 1 to 100, or 0 for as often
    /// as they want; once when absent. Not 1 only where the test has
    /// `explanations_shown` as `after_each_item`, since the answers of
    /// another are submitted together, once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0, maximum = 100)]
    pub tries: Option<i32>,
    /// Whether they may leave an item unanswered; they may when absent.
    /// `false` only where each item is submitted by itself, as for `tries`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_skip: Option<bool>,
    /// Whether an answer is accepted that breaks what its item asks, such as
    /// how many to choose; it is when absent. `false` only where each item is
    /// submitted by itself, as for `tries`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_be_incomplete: Option<bool>,
    /// Whether they may write a comment on an item; they may not when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_comment: Option<bool>,
    /// Whether they may read an item again once it is submitted; they may
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_read_again: Option<bool>,
    /// Whether they may be shown the explanations of the items, their
    /// feedback, when `explanations_shown` and the examination say; they may
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_read_explanations: Option<bool>,
    /// Whether they may be shown the right answers, when the examination
    /// says; they may when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub may_read_solutions: Option<bool>,
}

impl Rules {
    /// Whether they state nothing.
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A test part of an assembly: sections that a candidate moves through
/// together, before those of the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AssemblyPart {
    /// Its title.
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    /// Its QTI identifier, which names the outcome of its score; one the
    /// assessment platform generates, unique within the test, when absent
    /// from a request, and always present in a response.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub qti_identifier: Option<String>,
    /// What a candidate may do at its items, which its sections may state
    /// otherwise.
    #[serde(default, skip_serializing_if = "Rules::is_default")]
    #[schema(required = false)]
    pub rules: Rules,
    /// Its sections, in order.
    #[schema(min_items = 1, max_items = 100)]
    pub sections: Vec<PartSection>,
}

/// A section of a test part of an assembly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(untagged)]
pub enum PartSection {
    /// A question set of the item bank, in the place of a section.
    QuestionSet(SetInTest),
    /// A section that the assembly states.
    Stated(AssemblySection),
}

impl PartSection {
    /// Its QTI identifier, once it has one.
    #[must_use]
    pub fn qti_identifier(&self) -> Option<&str> {
        match self {
            Self::QuestionSet(set) => set.qti_identifier.as_deref(),
            Self::Stated(section) => section.qti_identifier.as_deref(),
        }
    }

    /// The least score of it with which a candidate passes the test, if it
    /// has one.
    #[must_use]
    pub fn pass_score(&self) -> Option<f64> {
        match self {
            Self::QuestionSet(set) => set.pass_score,
            Self::Stated(section) => section.pass_score,
        }
    }

    /// The items that the assembly states for it, none for a question set,
    /// which has its own.
    #[must_use]
    pub fn items(&self) -> &[AssemblyItem] {
        match self {
            Self::QuestionSet(_) => &[],
            Self::Stated(section) => &section.items,
        }
    }
}

/// A question set in the place of a section, once in a test, whose title,
/// instructions, and items are its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SetInTest {
    /// The question set, by its identifier in the kernel.
    #[schema(value_type = String)]
    pub question_set: SectionId,
    /// The number of its version; its latest when the test was assembled,
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    pub version: Option<u32>,
    /// The QTI identifier it has in the test, which names the outcome of its
    /// score there; one as that of a section when absent from a request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub qti_identifier: Option<String>,
    /// The least score of it with which a candidate passes the test, as the
    /// test's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub pass_score: Option<f64>,
}

/// A section of an assembly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AssemblySection {
    /// Its title, which a candidate is shown.
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    /// Its QTI identifier, which names the outcome of its score; one the
    /// assessment platform generates, unique within the test, when absent
    /// from a request, and always present in a response.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub qti_identifier: Option<String>,
    /// The seconds a candidate has for it; no limit of its own when absent.
    /// The next test part opens when the time of one of a single section
    /// ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 86400)]
    pub time_limit_seconds: Option<i32>,
    /// What a candidate may do at its items; what it does not state is that
    /// of its test part.
    #[serde(default, skip_serializing_if = "Rules::is_default")]
    #[schema(required = false)]
    pub rules: Rules,
    /// What candidates read with each of its items, such as how to answer:
    /// a text of a question, without pictures and sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, required = false, nullable = false)]
    pub instructions: Option<String>,
    /// The least score of it with which a candidate passes the test, as the
    /// test's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub pass_score: Option<f64>,
    /// Whether the items presented are put in a random order for each
    /// attempt; they are not when absent.
    #[serde(default)]
    #[schema(required = false, default = false)]
    pub shuffle: bool,
    /// How many of its items, chosen at random for each attempt, are
    /// presented, from 1 to as many as it names; every one when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 1000)]
    pub select: Option<i32>,
    /// Its items, in order.
    #[schema(min_items = 1, max_items = 1000)]
    pub items: Vec<AssemblyItem>,
}

/// An item of a section of an assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AssemblyItem {
    /// The item, in the kernel.
    #[schema(value_type = String)]
    pub item: ItemId,
    /// The number of its version; its latest when the test was assembled,
    /// when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub version: Option<u32>,
}

/// The assembly of a version of a test.
#[derive(Debug, Clone)]
pub struct AssembledVersion {
    /// The number of the version.
    pub version: i32,
    /// The test's QTI identifier.
    pub qti_identifier: String,
    /// What the version was assembled from.
    pub assembly: Assembly,
}

/// Stores `assembled` for `test`, of the organisation `organization`, which
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    test: TestId,
    assembled: &AssembledVersion,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO assemblies (organization_id, test_id, version, qti_identifier, assembly)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(organization.uuid())
    .bind(test.to_string())
    .bind(assembled.version)
    .bind(&assembled.qti_identifier)
    .bind(Json(&assembled.assembly))
    .execute(transaction)
    .await?;
    Ok(())
}

/// The QTI identifiers that the test parts and sections of every version of
/// `test` have, of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the failure of the database.
pub async fn identifiers(
    transaction: &mut PgConnection,
    test: TestId,
) -> Result<HashSet<String>, sqlx::Error> {
    let identifiers: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT identifier #>> '{}'
         FROM assemblies, jsonb_path_query(assembly, 'strict $.**.qti_identifier') AS identifier
         WHERE test_id = $1",
    )
    .bind(test.to_string())
    .fetch_all(transaction)
    .await?;
    Ok(identifiers.into_iter().collect())
}

/// The assembly of version `version` of `test`, or of its latest assembled
/// version when `None`, of the organisation `transaction` acts for, if the
/// version was assembled.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    test: TestId,
    version: Option<i32>,
) -> Result<Option<AssembledVersion>, sqlx::Error> {
    let row: Option<(i32, String, Json<Assembly>)> = sqlx::query_as(
        "SELECT version, qti_identifier, assembly FROM assemblies
         WHERE test_id = $1 AND version = coalesce($2, version)
         ORDER BY version DESC LIMIT 1",
    )
    .bind(test.to_string())
    .bind(version)
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(
        |(version, qti_identifier, Json(assembly))| AssembledVersion {
            version,
            qti_identifier,
            assembly,
        },
    ))
}

/// Deletes the assemblies of every version of `test`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(transaction: &mut PgConnection, test: &ResourceId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM assemblies WHERE test_id = $1")
        .bind(test.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    /// The stored form of an assembly, which a later release reads.
    #[test]
    fn the_stored_form_of_an_assembly_is_pinned() {
        let item = ItemId::generate();
        let written = json!({
            "title": "SKD CPNS",
            "navigation_mode": "nonlinear",
            "explanations_shown": "after_each_item",
            "time_limit_seconds": 6000,
            "least_time_seconds": 60,
            "instructions": "<p>Kerjakan sendiri.</p>",
            "score_scale": "points",
            "pass_score": 311.0,
            "pass_label": "Lulus",
            "scores_shown": {
                "total_label": "Total",
                "each": "topic",
                "without_topic_label": "Lainnya",
            },
            "parts": [{
                "title": "SKD",
                "qti_identifier": "SKD",
                "rules": {
                    "tries": 2,
                    "may_skip": true,
                    "may_be_incomplete": false,
                    "may_comment": true,
                    "may_read_again": false,
                    "may_read_explanations": true,
                    "may_read_solutions": false,
                },
                "sections": [{
                    "title": "Tes Wawasan Kebangsaan",
                    "qti_identifier": "TWK",
                    "pass_score": 65.0,
                    "time_limit_seconds": 1800,
                    "rules": { "tries": 0 },
                    "shuffle": true,
                    "select": 1,
                    "items": [
                        { "item": item.to_string() },
                        { "item": item.to_string(), "version": 2 },
                    ],
                }],
            }],
        });
        let assembly: Assembly = serde_json::from_value(written.clone()).expect("an assembly");
        assert_eq!(assembly.parts[0].sections[0].items()[1].version, Some(2));
        assert_eq!(
            serde_json::to_value(&assembly).expect("the assembly is written"),
            written
        );
    }
}
