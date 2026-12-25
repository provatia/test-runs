//! Each test template filled with the questions of a reference simulation,
//! as an author fills it with their own.

#[cfg(test)]
mod scripts;

use std::collections::BTreeSet;

use provatia_authoring::templates::{PlacedQuestion, fill};
use provatia_qti::xml::{self, Element};
use provatia_qti::{AssessmentSection, AssessmentTest, Identifier, SectionMember, TestPartSection};

use crate::format_sheet::{FormatSheet, Section};
use crate::sheets::{FORMAT, Programme};
use crate::templates::{self, Template, Templates};
use crate::{Result, package};

/// Each element, and each attribute of one, that the test of `programme` has
/// and none of the `templates` that serve it has once it is filled, unless
/// the test has it for something that the matrix says they leave out.
pub(crate) fn problems(programme: &Programme, templates: &Templates) -> Result<Vec<String>> {
    let test = package::test(&programme.name, &programme.sheet)?;
    let mut held = BTreeSet::new();
    for filled in filled(programme, templates, &test)? {
        add_names(&xml::parse(&filled)?, &mut held);
    }
    let mut stated = BTreeSet::new();
    if !held.is_empty() {
        add_names(&xml::parse(&test)?, &mut stated);
    }
    let missing = stated.difference(&held).filter(|(element, attribute)| {
        let name = if attribute.is_empty() {
            element
        } else {
            attribute
        };
        !templates::is_left_out(&programme.sheet, name)
            // An element that is missing is named without its attributes.
            && (attribute.is_empty() || held.contains(&(element.clone(), String::new())))
    });
    let named = missing.map(|(element, attribute)| {
        let of = if attribute.is_empty() { "" } else { " of " };
        format!(
            "{}: the templates lack {attribute}{of}{element}, and the matrix does not say why",
            programme.path(FORMAT)
        )
    });
    Ok(named.collect())
}

/// Adds the name of `element`, and that of each of its attributes beside it,
/// to `names`, and those of the elements in it.
fn add_names(element: &Element, names: &mut BTreeSet<(String, String)>) {
    let name = &element.name.local;
    names.insert((name.clone(), String::new()));
    let attributes = element.attributes.iter();
    names.extend(attributes.map(|attribute| (name.clone(), attribute.name.local.clone())));
    for child in element.elements() {
        add_names(child, names);
    }
}

/// The document of each of `templates` that serves candidates of
/// `programme`, in their order, filled with the questions of its reference
/// simulation, whose test is the document `test`.
fn filled(programme: &Programme, templates: &Templates, test: &str) -> Result<Vec<String>> {
    let simulation = AssessmentTest::read(test)?;
    let serving = templates.serving(&programme.name).into_iter();
    let filled = serving.map(|(template, parts)| {
        let own = templates::kept(&programme.sheet, Some(&parts))?;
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
    let own: Vec<&Section> = own.sections().collect();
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
    let placed = held
        .iter()
        .map(|questions| {
            let first = questions.iter().map(|versions| versions[0].1.to_owned());
            first.map(PlacedQuestion::Item).collect()
        })
        .collect();
    Ok(fill(
        &template.document,
        Identifier::from_static("FILLED"),
        "Filled".to_owned(),
        placed,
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
    use crate::test_material::{cited, programme, template_list, written_file};

    /// The error of filling the template of the made-up testing programme,
    /// whose second part times each question, with the questions of `test`.
    fn error(test: impl Fn(String) -> String) -> String {
        let mut programme = programme();
        programme.format["parts"][1]["sections"][0]["questionTimeLimit"] =
            cited(json!({ "seconds": 60 }));
        let test = test(written_file(&programme.format, TEST));
        let programmes = [programme.read()];
        let templates = templates::written(&template_list(&[Value::Null]), &programmes);
        let templates = templates.expect("the template is written");
        let filled = filled(&programmes[0], &templates, &test);
        filled.expect_err("it is not filled").to_string()
    }

    #[test]
    fn what_the_templates_lack_is_named_unless_the_matrix_says_why() {
        // programmes/coverage#Something left out without a reason
        let templates = templates::written(&template_list(&[Value::Null]), &[programme().read()]);
        let templates = templates.expect("the template is written");
        let mut programme = programme();
        let part = &mut programme.format["parts"][0];
        part["minimumTime"] = cited(json!({ "seconds": 60 }));
        part["sections"][0]["shuffled"] = cited(json!({}));
        part["sections"][0]["parallelForms"] = cited(json!({ "count": 2 }));
        assert_eq!(
            problems(&programme.read(), &templates).expect("the template is filled"),
            [
                "programmes/toefl-itp/format.json: the templates lack qti-ordering, and the matrix does not say why",
                "programmes/toefl-itp/format.json: the templates lack min-time of qti-time-limits, and the matrix does not say why",
            ]
        );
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
