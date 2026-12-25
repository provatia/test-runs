//! Each test template filled with the questions of a reference simulation,
//! as an author fills it with their own.

#[cfg(test)]
mod scripts;

use provatia_platform::content::test_templates::{PlacedQuestion, fill};
use provatia_qti::{AssessmentSection, AssessmentTest, Identifier, SectionMember, TestPartSection};

use crate::Result;
use crate::format_sheet::{FormatSheet, Section};
use crate::sheets::Programme;
use crate::templates::{self, Template, Templates};

/// The document of each of `templates` that serves candidates of
/// `programme`, in their order, filled with the questions of its reference
/// simulation, whose test is the document `test`.
pub(crate) fn filled(
    programme: &Programme,
    templates: &Templates,
    test: &str,
) -> Result<Vec<String>> {
    let simulation = AssessmentTest::read(test)?;
    let serving = templates.serving(&programme.name).into_iter();
    let filled = serving.map(|(template, parts)| {
        let own = templates::kept(&programme.format, Some(&parts))?;
        with_questions(template, &own, &simulation)
            .map_err(|error| format!("{}: {error}", template.stated.summary.id).into())
    });
    filled.collect()
}

/// `template`, whose test parts stand for those of `own`, with the questions
/// that these have in `simulation`, each in its first version.
fn with_questions(
    template: &Template,
    own: &FormatSheet,
    simulation: &AssessmentTest,
) -> Result<String> {
    let stated = template.stated.parts.iter().flat_map(|part| &part.sections);
    let own: Vec<&Section> = own.parts.iter().flat_map(|part| &part.sections).collect();
    if stated.clone().count() != own.len() {
        return Err("the parts it stands for have another number of sections".into());
    }
    let mut held = Vec::new();
    for (section, own) in stated.zip(own) {
        let own = own.identifier.as_str();
        let questions = section_named(simulation, own).map(questions);
        let questions = questions.ok_or_else(|| format!("the test has no section {own}"))?;
        let (places, items) = (section.places.len(), questions.len());
        if places != 0 && places != items {
            return Err(format!("{own} has {items} items for {places} places").into());
        }
        held.push(questions);
    }
    let placed: Vec<Vec<PlacedQuestion<'_>>> = held
        .iter()
        .map(|questions| {
            let first = questions.iter().map(|versions| versions[0].1);
            first.map(PlacedQuestion::Item).collect()
        })
        .collect();
    Ok(fill(
        &template.document,
        Identifier::from_static("FILLED"),
        "Filled".to_owned(),
        &placed,
    ))
}

/// The section of `test` whose identifier is `identifier`.
fn section_named<'a>(test: &'a AssessmentTest, identifier: &str) -> Option<&'a AssessmentSection> {
    let mut sections = test.test_parts.iter().flat_map(|part| &part.sections);
    sections.find_map(|section| match section {
        TestPartSection::Section(section) if section.identifier.as_str() == identifier => {
            Some(&**section)
        }
        _ => None,
    })
}

/// The identifier and the path of the item of each question of `section`, or
/// of each of its versions.
fn questions(section: &AssessmentSection) -> Vec<Vec<(&str, &str)>> {
    let members = section.members.iter().filter_map(|member| match member {
        SectionMember::ItemRef(item) => Some(vec![(item.identifier.as_str(), item.href.as_str())]),
        SectionMember::Section(versions) => Some(questions(versions).concat()),
        SectionMember::SectionRef(_) | SectionMember::Include(_) => None,
    });
    members.collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::package::TEST;
    use crate::test_material::{programme, template_list, written_file};

    /// The error of filling the template of the made-up testing programme,
    /// whose second part times each question, with the questions of `test`.
    fn error(test: impl Fn(String) -> String) -> String {
        let mut programme = programme();
        programme.format["parts"][1]["sections"][0]["questionTimeLimit"] =
            json!({ "seconds": 60, "demands": [] });
        let test = test(written_file(&programme.format, TEST));
        let programmes = [programme];
        let templates = templates::written(&template_list(&[Value::Null]), &programmes);
        let templates = templates.expect("the template is written");
        let filled = filled(&programmes[0], &templates, &test);
        filled.expect_err("it is not filled").to_string()
    }

    #[test]
    fn a_test_without_the_questions_of_a_section_or_a_place_is_named_with_the_template() {
        assert_eq!(
            error(|test| test.replace(r#"identifier="listening1""#, r#"identifier="heard""#)),
            "template-0: the test has no section listening1"
        );
        assert_eq!(
            error(|test| {
                let start = test.rfind("<qti-assessment-item-ref").expect("an item");
                let end = "</qti-assessment-item-ref>";
                let after = test.rfind(end).expect("its end") + end.len();
                format!("{}{}", &test[..start], &test[after..])
            }),
            "template-0: reading1 has 49 items for 50 places"
        );
    }
}
