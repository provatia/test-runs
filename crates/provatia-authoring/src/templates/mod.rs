//! Test templates: the tests of the testing programmes without their
//! questions, which an author fills with their own
//! (`specs/platform/test-templates`). They come with the release, the same
//! for every organisation: the command that writes the reference simulations
//! writes them to `written/` from the format sheets of `programmes/`.

mod filling;
mod written;

use std::fmt;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use self::filling::{PlacedQuestion, fill};
pub use self::written::INSTRUCTIONS;
use crate::cohort_score::CohortScore;
use crate::question_kind::QuestionKind;

provatia_api::named_values! {
    /// What the tests of a group of templates are for, in the order they are
    /// offered.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TemplateGroup(
        "a group of templates",
        "What a template's test is for: `civil_service`, the civil service and its colleges; \
         `higher_education`, entry to university; `school`, the end of a school level; \
         `school_subject`, one subject of it that a candidate chooses; `english`, \
         `japanese_and_korean`, and `indonesian`, proficiency in a language."
    ) {
        /// The civil service and its colleges.
        CivilService = "civil_service",
        /// Entry to university.
        HigherEducation = "higher_education",
        /// The end of a school level.
        School = "school",
        /// One subject of the end of a school level that a candidate chooses.
        SchoolSubject = "school_subject",
        /// Proficiency in English.
        English = "english",
        /// Proficiency in Japanese or in Korean.
        JapaneseAndKorean = "japanese_and_korean",
        /// Proficiency in Indonesian.
        Indonesian = "indonesian",
    }
}

/// The identifier of a template, the same in every release that has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(pattern = "^[a-z0-9]+(-[a-z0-9]+)*$", example = "korean-for-work")]
pub struct TemplateId(String);

impl TemplateId {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for TemplateId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl fmt::Display for TemplateId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A text of a template in the languages of the staff interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TemplateText {
    /// In English.
    pub en: String,
    /// In Indonesian.
    pub id: String,
}

/// What a template is found and chosen by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TemplateSummary {
    /// Its identifier.
    pub id: TemplateId,
    /// What its test is for.
    pub group: TemplateGroup,
    /// Its name, which says what its test is for and names no testing
    /// programme.
    pub name: TemplateText,
    /// What sets it apart from the others.
    pub description: TemplateText,
    /// Words it is found by besides those of its name and description.
    pub search_words: Vec<String>,
}

/// A template, with the form of the tests made from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TestTemplate {
    /// What it is found and chosen by.
    #[serde(flatten)]
    pub summary: TemplateSummary,
    /// The seconds a candidate has for the whole test; absent where each
    /// test part has its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub time_limit_seconds: Option<u32>,
    /// Its test parts, in order.
    pub parts: Vec<TemplatePart>,
    /// The scores that are estimates of the simulation, since the owner of
    /// the testing programme does not publish how it computes them, each by
    /// the label candidates read it by.
    pub estimated_scores: Vec<String>,
    /// The cohort scores that an examination of its test states.
    pub cohort_scores: Vec<CohortScore>,
}

/// A test part of a template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TemplatePart {
    /// Its title, which candidates read.
    pub title: String,
    /// The seconds a candidate has for it; absent where the test or its
    /// sections have the limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub time_limit_seconds: Option<u32>,
    /// Its sections, in order.
    pub sections: Vec<TemplateSection>,
}

/// A section of a template, which an author fills with questions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TemplateSection {
    /// Its QTI identifier, unique within the test, by which a request names
    /// it.
    pub qti_identifier: String,
    /// Its title, which candidates read.
    pub title: String,
    /// The seconds a candidate has for it within its test part, where it has
    /// a limit of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub time_limit_seconds: Option<u32>,
    /// How many questions the testing programme has in it. A test may have
    /// another number, unless the section has `places`, or 0 here: it then
    /// holds a page of instructions, which the template brings.
    pub question_count: u32,
    /// The kinds of its questions, each once.
    pub question_kinds: Vec<QuestionKind>,
    /// The points its questions give together, each multiplied by the weight
    /// of its place.
    pub points: f64,
    /// What one answer gives.
    pub answer_points: AnswerPoints,
    /// Its places, in order, where each question has a weight or a time of
    /// its own; the section is then filled by as many questions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub places: Vec<TemplatePlace>,
}

/// What one answer to a question gives, such as an option chosen or a gap
/// filled, from the worst to the best.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AnswerPoints {
    /// What the worst answer gives: less than 0 where it takes points away,
    /// and more than 0 where every answer gives some.
    pub least: f64,
    /// What the best answer gives.
    pub most: f64,
}

impl AnswerPoints {
    /// Whether questions score alike whose answers give `these` and `others`,
    /// each range of a question once: their worst answers give the same, and,
    /// where that is not 0, their best ones too. Where it is 0, the points of
    /// the questions say the rest.
    #[must_use]
    pub fn are_alike(these: &[Self], others: &[Self]) -> bool {
        let is_alike = |one: &Self, other: &Self| {
            one.least.total_cmp(&other.least).is_eq()
                && (one.least.total_cmp(&0.0).is_eq() || one.most.total_cmp(&other.most).is_eq())
        };
        let are_among = |some: &[Self], all: &[Self]| {
            some.iter()
                .all(|one| all.iter().any(|other| is_alike(one, other)))
        };
        are_among(these, others) && are_among(others, these)
    }
}

/// The place of one question in a section of a template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TemplatePlace {
    /// The points the question gives.
    pub points: f64,
    /// What they are multiplied by in the section's.
    pub weight: f64,
    /// The seconds a candidate has for the question, where it has a limit of
    /// its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub time_limit_seconds: Option<u32>,
}

/// The templates of this release, in the order they are offered.
pub static TEMPLATES: LazyLock<Vec<TestTemplate>> = LazyLock::new(|| {
    serde_json::from_str(written::TEMPLATES).expect("the command writes the templates as JSON")
});

/// The template of this release whose identifier is `template`.
#[must_use]
pub fn named(template: &str) -> Option<&'static TestTemplate> {
    TEMPLATES
        .iter()
        .find(|held| held.summary.id.as_str() == template)
}

impl TestTemplate {
    /// The QTI document of its test. A section without `places` holds no
    /// question, and one with them a reference for each, whose `href` names
    /// no file until [`fill`] makes a test of it.
    ///
    /// # Panics
    ///
    /// Panics if it is no template of this release.
    #[must_use]
    pub fn document(&self) -> &'static str {
        written::DOCUMENTS
            .iter()
            .find_map(|(id, document)| (*id == self.summary.id.as_str()).then_some(*document))
            .expect("the command writes the document of each template")
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::{AssessmentItem, AssessmentTest, SectionMember, TestPartSection};

    use super::*;

    #[test]
    fn the_document_of_each_template_has_its_parts_and_sections_and_a_reference_for_each_place() {
        for template in TEMPLATES.iter() {
            let test = AssessmentTest::read(template.document()).expect("the document is read");
            let held: Vec<Vec<(String, usize)>> = test
                .test_parts
                .iter()
                .map(|part| {
                    let sections = part.sections.iter().map(|section| {
                        let TestPartSection::Section(section) = section else {
                            panic!("{}: a section of another document", template.summary.id);
                        };
                        let is_reference = |member| matches!(member, &SectionMember::ItemRef(_));
                        assert!(section.members.iter().all(is_reference));
                        (section.identifier.to_string(), section.members.len())
                    });
                    sections.collect()
                })
                .collect();
            let stated: Vec<Vec<(String, usize)>> = template
                .parts
                .iter()
                .map(|part| {
                    let sections = part.sections.iter();
                    sections
                        .map(|section| (section.qti_identifier.clone(), section.places.len()))
                        .collect()
                })
                .collect();
            assert_eq!(held, stated, "{}", template.summary.id);
        }
        assert_eq!(TEMPLATES.len(), written::DOCUMENTS.len());
    }

    #[test]
    fn the_page_of_instructions_has_the_identifier_it_is_found_by_and_stands_for_no_question() {
        let (identifier, document) = INSTRUCTIONS;
        let page = AssessmentItem::read(document).expect("the page is read");
        assert_eq!(page.identifier.as_str(), identifier);
        assert_eq!(page.questions(), 0);
    }
}
