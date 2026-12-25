//! The document of a test made from a template: the template's, with an
//! author's questions in its sections.

use std::collections::HashSet;

use provatia_qti::{AssessmentTest, Identifier, SectionMember, TestPartSection};

use crate::references::{item_ref, section_ref, unused};

/// A question of a section, by the reference from the test that names its
/// document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacedQuestion {
    /// An item.
    Item(String),
    /// The section of a question set, which stands whole in its section, with
    /// its order and its instructions.
    QuestionSet(String),
}

/// The document of the test `identifier`, titled `title`, that has in each
/// section of `template`, the document of a template, in its order, its
/// `questions`: in a section with places, an item in each, with the weight
/// and the time of its place. All else is as the template has it.
///
/// # Panics
///
/// Panics if `template` is no document of a template, if `questions` has not
/// one entry for each section, or if a section with places is given another
/// number of items or a question set.
#[must_use]
pub fn fill(
    template: &str,
    identifier: Identifier,
    title: String,
    questions: Vec<Vec<PlacedQuestion>>,
) -> String {
    let mut test = AssessmentTest::read(template)
        .expect("the command writes the document of a template as QTI");
    test.identifier = identifier;
    test.title = title;
    let mut used = HashSet::new();
    for part in &test.test_parts {
        used.insert(part.identifier.to_string());
        used.extend(part.sections.iter().map(|section| match section {
            TestPartSection::Section(section) => section.identifier.to_string(),
            TestPartSection::SectionRef(section) => section.identifier.to_string(),
        }));
    }
    let mut next = |letter| {
        Identifier::try_from(unused(letter, &mut used))
            .expect("a letter and a number are a QTI identifier")
    };
    let mut questions = questions.into_iter();
    let sections = test
        .test_parts
        .iter_mut()
        .flat_map(|part| &mut part.sections);
    for section in sections {
        let TestPartSection::Section(section) = section else {
            panic!("a section of a template stands in its document");
        };
        let placed = questions
            .next()
            .expect("each section is given its questions");
        if section.members.is_empty() {
            let members = placed.into_iter().map(|question| match question {
                PlacedQuestion::Item(href) => item_ref(next("I"), href, None),
                PlacedQuestion::QuestionSet(href) => {
                    SectionMember::SectionRef(section_ref(next("S"), href))
                }
            });
            section.members = members.collect();
            continue;
        }
        assert_eq!(section.members.len(), placed.len(), "each place is filled");
        for (place, question) in section.members.iter_mut().zip(placed) {
            match (place, question) {
                (SectionMember::ItemRef(reference), PlacedQuestion::Item(href)) => {
                    reference.href = href;
                }
                _ => panic!("a place is filled by an item"),
            }
        }
    }
    assert!(questions.next().is_none(), "no section is left to fill");
    test.to_xml()
}

#[cfg(test)]
mod tests {
    use super::super::{TEMPLATES, TestTemplate};
    use super::*;

    /// The template `id`.
    fn template(id: &str) -> &'static TestTemplate {
        let mut templates = TEMPLATES.iter();
        templates
            .find(|template| template.summary.id.as_str() == id)
            .expect("a template of this release")
    }

    /// The test of `template` with `questions` in its sections.
    fn filled(template: &TestTemplate, questions: Vec<Vec<PlacedQuestion>>) -> AssessmentTest {
        let identifier = Identifier::from_static("T");
        let document = fill(
            template.document(),
            identifier,
            "Tryout & tes".to_owned(),
            questions,
        );
        AssessmentTest::read(&document).expect("the test is QTI")
    }

    /// The members of each section of `test`, in order.
    fn members(test: &mut AssessmentTest) -> Vec<&mut Vec<SectionMember>> {
        let sections = test
            .test_parts
            .iter_mut()
            .flat_map(|part| &mut part.sections);
        let sections = sections.map(|section| match section {
            TestPartSection::Section(section) => &mut section.members,
            TestPartSection::SectionRef(_) => panic!("a section of another document"),
        });
        sections.collect()
    }

    #[test]
    fn a_filled_test_is_that_of_its_template_but_for_its_name_and_its_questions() {
        for template in TEMPLATES.iter() {
            let sections = template.parts.iter().flat_map(|part| &part.sections);
            let item = PlacedQuestion::Item("items/q1.xml".to_owned());
            let questions = sections
                .map(|section| match section.places.len() {
                    0 => vec![item.clone(); 2],
                    places => vec![item.clone(); places],
                })
                .collect();
            let mut test = filled(template, questions);
            assert_eq!(
                (test.identifier.as_str(), test.title.as_str()),
                ("T", "Tryout & tes")
            );
            let mut stated = AssessmentTest::read(template.document()).expect("QTI");
            for (held, stated) in members(&mut test).into_iter().zip(members(&mut stated)) {
                for member in &mut *held {
                    let SectionMember::ItemRef(reference) = member else {
                        panic!("an item was placed");
                    };
                    assert_eq!(reference.href, "items/q1.xml", "{}", template.summary.id);
                    "".clone_into(&mut reference.href);
                }
                if stated.is_empty() {
                    held.clear();
                }
                for member in stated {
                    if let SectionMember::ItemRef(reference) = member {
                        "".clone_into(&mut reference.href);
                    }
                }
            }
            test.identifier = stated.identifier.clone();
            test.title.clone_from(&stated.title);
            assert_eq!(test, stated, "{}", template.summary.id);
        }
    }

    #[test]
    fn a_question_set_stands_whole_among_the_items_of_a_section() {
        let set = || PlacedQuestion::QuestionSet("sections/passage.xml".to_owned());
        let item = || PlacedQuestion::Item("items/q1.xml".to_owned());
        let mut test = filled(
            template("civil-service-job-competence-with-psychological-test"),
            vec![vec![item(), set(), item()], vec![set()]],
        );
        let held: Vec<Vec<(&str, &str)>> = members(&mut test)
            .into_iter()
            .map(|members| {
                let members = members.iter().map(|member| match member {
                    SectionMember::ItemRef(item) => (item.identifier.as_str(), &*item.href),
                    SectionMember::SectionRef(set) => (set.identifier.as_str(), &*set.href),
                    _ => panic!("neither an item nor a question set"),
                });
                members.collect()
            })
            .collect();
        let set = "sections/passage.xml";
        assert_eq!(
            held,
            [
                vec![("I1", "items/q1.xml"), ("S1", set), ("I2", "items/q1.xml")],
                vec![("S2", set)],
            ]
        );
    }
}
