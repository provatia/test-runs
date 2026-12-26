//! Making a test from a template: an author's questions, held against what
//! each section asks of them, and stored in the template's document.

use std::collections::HashMap;

use provatia_api::{InvalidField, RequestError};
use provatia_authoring::templates::{
    AnswerPoints, INSTRUCTIONS, PlacedQuestion, TemplateSection, TestTemplate, fill,
};
use provatia_kernel_client::{Client, Root};
use provatia_qti::decimal;
use serde::Serialize;
use utoipa::ToSchema;

use super::made_tests;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::Once;
use crate::api::problem::ApiError;
use crate::content::placing::{GivenPoints, MAX_ITEMS, NamedItem, ToPlace, in_words, item_points};
use crate::content::question_sets::{self, StoredSet};
use crate::content::questions::storing::{self, Target};
use crate::content::storing::{Document, generated, store};
use crate::content::test_assembly::qti_document::href;
use crate::content::{ContentKind, content_named};
use crate::database::organization_transaction;
use crate::id::{ItemId, OrganizationId, SectionId, TestId};
use crate::kernel::descriptions::ItemVersion;
use crate::state::ApiState;

/// What a test is made of from a template.
#[derive(Debug, ToSchema)]
pub(crate) struct TestFromTemplate {
    /// The test's title.
    #[schema(min_length = 1, max_length = 200)]
    pub(super) title: String,
    /// Each section of the template that asks for questions, in any order.
    #[schema(min_items = 1, max_items = 100)]
    pub(super) sections: Vec<FilledSection>,
}

/// A section of a template with an author's questions.
#[derive(Debug, ToSchema)]
pub(crate) struct FilledSection {
    /// The section's QTI identifier.
    pub(super) qti_identifier: String,
    /// Its questions and question sets, in order.
    #[schema(min_items = 1, max_items = 1000)]
    pub(super) questions: Vec<NamedQuestion>,
}

/// A question of a section, or a question set, whose items it holds.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum NamedQuestion {
    /// A question.
    Item(NamedItem),
    /// A question set.
    QuestionSet(NamedSet),
}

/// A question set in a section of a template.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NamedSet {
    /// The question set's identifier in the kernel, that of a section, which
    /// the test holds once.
    pub(super) question_set: SectionId,
    /// The number of its version; its latest when the test is stored, when
    /// absent.
    #[schema(required = false, nullable = false, minimum = 1)]
    pub(super) version: Option<u32>,
}

/// A section of a template, with that of a request that fills it, if any, and
/// its place there.
type StatedSection<'a> = (&'static TemplateSection, usize, Option<&'a FilledSection>);

/// A section of a template and what an author puts in it.
struct Section<'a> {
    asked: &'static TemplateSection,
    /// The JSON pointer of its questions in the request.
    pointer: String,
    /// Each question, with the pointer of its entry there.
    questions: Vec<(String, Question<'a>)>,
}

/// What stands in a section.
enum Question<'a> {
    /// An item, in a version or its latest.
    Item(ItemId, Option<u32>),
    /// A question set, whole.
    QuestionSet(SectionId, &'a StoredSet),
}

/// Makes a test of `template` with the questions `stated` in the kernel, asked
/// with `client`, once for the request `once` of `authenticated`, and records
/// it. Returns the test and its version; a repeat returns those of the first
/// request.
///
/// # Errors
///
/// Refuses, by its place in the request, what does not fill the template as
/// its sections ask and what the item bank lacks; or returns what the kernel
/// refuses, with its code and diagnostics, or its failure.
pub(super) async fn make(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (template, stated): (&'static TestTemplate, TestFromTemplate),
) -> Result<(TestId, u32), ApiError> {
    let organization = authenticated.organization();
    let filled = filled(template, &stated.sections)?;
    let sets = sets_named(state, organization, &stated.sections).await?;
    let page = if filled.iter().all(|(.., stated)| stated.is_some()) {
        None
    } else {
        Some(instructions((state, client), authenticated).await?)
    };
    let sections = sections(filled, page.as_ref(), &sets)?;
    let key = once.kernel_key(organization, "assemble root");
    let root = to_place(&sections).place(client, &key).await?;
    let items = items_held(&sections, &root);
    let given = item_points(state, client, organization, &items).await?;
    unless_any(other_points(&sections, given))?;
    let qti_identifier = generated(&root);
    let xml = fill(
        template.document(),
        qti_identifier.clone(),
        stated.title,
        placed(&sections, &root),
    );
    let document = Document::of_test(None, &root.id, &qti_identifier, xml);
    let keep = async |transaction: &mut _, (test, _)| {
        made_tests::insert(transaction, organization, test, &template.summary.id).await
    };
    store((state, client), authenticated, once, document, keep).await
}

/// What fills a section that asks for no question: the page of instructions
/// in the item bank of `authenticated`, asked with `client`, where the first
/// test that holds it stores it.
///
/// # Errors
///
/// Returns the failure of the kernel or of the database.
async fn instructions(
    asked @ (_, client): (&ApiState, &Client),
    authenticated: &Authenticated,
) -> Result<FilledSection, ApiError> {
    let (identifier, document) = INSTRUCTIONS;
    let find = || content_named(client, ContentKind::Item, identifier);
    let item = if let Some(item) = find().await? {
        item
    } else {
        let page = storing::Written::Instructions(identifier, document);
        let (once, target) = (Once::without_key(), Target::New(None));
        match storing::store(asked, authenticated, &once, (page, target)).await {
            Ok(((item, _), _)) => item,
            // Another request may have stored it since it was looked for.
            Err(error) => find().await?.ok_or(error)?,
        }
    };
    let version = Some(1);
    Ok(FilledSection {
        qti_identifier: String::new(),
        questions: vec![NamedQuestion::Item(NamedItem { item, version })],
    })
}

/// Refuses the request for `refused`, unless there are none.
fn unless_any(refused: Vec<InvalidField>) -> Result<(), ApiError> {
    if refused.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(refused).into())
    }
}

/// Each section of `template`, in its order, with that of `stated` that fills
/// it and its place there, or none where it asks for no question.
///
/// # Errors
///
/// Refuses a section stated that is none that asks for questions or that
/// another states, and one that asks for them and has none.
fn filled<'a>(
    template: &'static TestTemplate,
    stated: &'a [FilledSection],
) -> Result<Vec<StatedSection<'a>>, ApiError> {
    let sections = template.parts.iter().flat_map(|part| &part.sections);
    let asked = sections
        .clone()
        .filter(|section| section.question_count > 0);
    let mut unfilled: HashMap<&str, Option<(usize, &FilledSection)>> = asked
        .clone()
        .map(|section| (section.qti_identifier.as_str(), None))
        .collect();
    let mut refused = Vec::new();
    for (place, section) in stated.iter().enumerate() {
        let detail = match unfilled.get_mut(section.qti_identifier.as_str()) {
            Some(held @ None) => {
                *held = Some((place, section));
                continue;
            }
            Some(Some(_)) => "must not be that of another section".to_owned(),
            None => {
                let names: Vec<&str> = asked
                    .clone()
                    .map(|section| section.qti_identifier.as_str())
                    .collect();
                format!(
                    "must be a section of the template that asks for questions: {}",
                    names.join(", ")
                )
            }
        };
        let pointer = format!("/sections/{place}/qti_identifier");
        refused.push(InvalidField::new(pointer, detail));
    }
    let mut filled = Vec::new();
    for section in sections {
        let Some(held) = unfilled.get(section.qti_identifier.as_str()) else {
            filled.push((section, 0, None));
            continue;
        };
        match *held {
            Some((place, held)) if !held.questions.is_empty() => {
                filled.push((section, place, Some(held)));
            }
            _ => refused.push(InvalidField::new(
                held.map_or("/sections".to_owned(), |(place, _)| questions_of(place)),
                format!(
                    "must hold a question for {}, which asks for {} points",
                    section.qti_identifier, section.points
                ),
            )),
        }
    }
    unless_any(refused)?;
    Ok(filled)
}

/// The JSON pointer of the questions of the section at `place`.
fn questions_of(place: usize) -> String {
    format!("/sections/{place}/questions")
}

/// The question sets of `organization` that `stated` names, each in the
/// version named or its latest, by their identifiers in the kernel.
async fn sets_named(
    state: &ApiState,
    organization: OrganizationId,
    stated: &[FilledSection],
) -> Result<HashMap<String, StoredSet>, ApiError> {
    let questions = stated.iter().flat_map(|section| &section.questions);
    let named: Vec<(String, Option<u32>)> = questions
        .filter_map(|question| match question {
            NamedQuestion::Item(_) => None,
            NamedQuestion::QuestionSet(set) => Some((set.question_set.to_string(), set.version)),
        })
        .collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let sets = question_sets::list(&mut transaction, &named).await?;
    transaction.commit().await?;
    Ok(sets)
}

/// The sections `filled` with their questions, or with `page` where none are
/// stated, of whose question sets `sets` holds those of the item bank. The
/// items of a set take the places of a section that has them.
///
/// # Errors
///
/// Refuses a question set that the item bank lacks or that presents only some
/// of its items, a section with another number of places than of questions,
/// and more items than a test holds.
fn sections<'a>(
    filled: Vec<StatedSection<'a>>,
    page: Option<&'a FilledSection>,
    sets: &'a HashMap<String, StoredSet>,
) -> Result<Vec<Section<'a>>, ApiError> {
    let mut refused = Vec::new();
    let mut held = 0;
    let mut sections = Vec::new();
    for (asked, place, stated) in filled {
        let pointer = questions_of(place);
        let faults = refused.len();
        let mut questions = Vec::new();
        let stated = stated.or(page).into_iter();
        let stated = stated.flat_map(|section| &section.questions);
        for (place, question) in stated.enumerate() {
            let pointer = format!("{pointer}/{place}");
            let named = match question {
                NamedQuestion::Item(item) => {
                    questions.push((pointer, Question::Item(item.item, item.version)));
                    held += 1;
                    continue;
                }
                NamedQuestion::QuestionSet(set) => set.question_set,
            };
            let Some(set) = sets.get(&named.to_string()) else {
                refused.push(InvalidField::new(
                    pointer,
                    "names no question set of the item bank, or a version it does not have; a \
                     section that was imported is no question set",
                ));
                continue;
            };
            let (presented, items) = (set.question_set.presented(), set.question_set.items.len());
            if presented < items {
                refused.push(InvalidField::new(
                    pointer,
                    format!(
                        "must present all of its items: it presents {presented} of {items}, whose \
                         points differ from one candidate to another"
                    ),
                ));
                continue;
            }
            held += items;
            if asked.places.is_empty() {
                questions.push((pointer, Question::QuestionSet(named, set)));
            } else {
                let items = set.items();
                questions.extend(
                    items.map(|(item, version)| {
                        (pointer.clone(), Question::Item(item, Some(version)))
                    }),
                );
            }
        }
        let places = asked.places.len();
        if refused.len() == faults && places > 0 && places != questions.len() {
            refused.push(InvalidField::new(
                pointer.clone(),
                format!(
                    "must hold {places} questions, one for each place of {}, and holds {}",
                    asked.qti_identifier,
                    questions.len()
                ),
            ));
        }
        sections.push(Section {
            asked,
            pointer,
            questions,
        });
    }
    if held > MAX_ITEMS {
        refused.push(InvalidField::new(
            "/sections",
            format!(
                "must hold at most {MAX_ITEMS} items in all, those of question sets among them, \
                 and holds {held}"
            ),
        ));
    }
    unless_any(refused)?;
    Ok(sections)
}

/// The items and the question sets of `sections`, in order.
fn to_place(sections: &[Section<'_>]) -> ToPlace {
    let mut to_place = ToPlace::default();
    for (pointer, question) in sections.iter().flat_map(|section| &section.questions) {
        let pointer = pointer.clone();
        match question {
            Question::Item(item, version) => to_place.item(pointer, *item, *version),
            Question::QuestionSet(named, set) => {
                to_place.question_set(pointer, *named, Some(set.version));
            }
        }
    }
    to_place
}

/// The item versions of `sections`, in order, as `root` holds them and as
/// their question sets name theirs.
fn items_held(sections: &[Section<'_>], root: &Root) -> Vec<ItemVersion> {
    let mut placed = root.items.iter();
    let mut items = Vec::new();
    for (_, question) in sections.iter().flat_map(|section| &section.questions) {
        match question {
            Question::Item(..) => {
                let placed = placed.next().into_iter();
                items.extend(placed.map(|item| (item.item.clone(), item.version)));
            }
            Question::QuestionSet(_, set) => {
                items.extend(
                    set.items()
                        .map(|(item, version)| (item.to_string().into(), version)),
                );
            }
        }
    }
    items
}

/// What refuses `sections` for their points, whose items, in order, give
/// `items`: each question that declares no maximum, gives other points than
/// its place asks for, or gives others for one answer than its section, and
/// each section whose questions give others together than it asks for.
fn other_points(sections: &[Section<'_>], items: Vec<GivenPoints>) -> Vec<InvalidField> {
    let mut given_points = items.into_iter();
    let mut refused = Vec::new();
    for Section {
        asked,
        pointer,
        questions,
    } in sections
    {
        let section = &asked.qti_identifier;
        let faults = refused.len();
        let mut points = Vec::new();
        for (place, (pointer, question)) in questions.iter().enumerate() {
            let items = match question {
                Question::Item(..) => 1,
                Question::QuestionSet(_, set) => set.item_versions.len(),
            };
            for (item, given) in given_points.by_ref().take(items).enumerate() {
                let detail = match (given.most, question, asked.places.get(place)) {
                    (None, ..) if asked.question_count == 0 => continue,
                    (None, Question::Item(..), _) => format!(
                        "must declare the maximum of its score, by which {section} counts its points"
                    ),
                    (None, Question::QuestionSet(..), _) => format!(
                        "must hold items that declare the maximum of their score, by which {section} \
                         counts its points, and its /items/{item} declares none"
                    ),
                    (Some(maximum), _, Some(asks)) if maximum.total_cmp(&asks.points).is_ne() => {
                        format!(
                            "must give {} points, as place {} of {section} asks, and gives {maximum}",
                            asks.points,
                            place + 1
                        )
                    }
                    (Some(maximum), ..) => {
                        let asks = [asked.answer_points];
                        if given.answer_points.is_empty()
                            || AnswerPoints::are_alike(&given.answer_points, &asks)
                        {
                            points.push(maximum);
                            continue;
                        }
                        let of_item = match question {
                            Question::Item(..) => "gives".to_owned(),
                            Question::QuestionSet(..) => format!("its /items/{item} gives"),
                        };
                        format!(
                            "must give {} for one answer, as {section} asks, and {of_item} {}",
                            in_words(&asks),
                            in_words(&given.answer_points)
                        )
                    }
                };
                refused.push(InvalidField::new(pointer.clone(), detail));
            }
        }
        let given = decimal::sum(&points);
        if refused.len() == faults
            && asked.places.is_empty()
            && given.total_cmp(&asked.points).is_ne()
        {
            refused.push(InvalidField::new(
                pointer.clone(),
                format!(
                    "must give the {} points that {section} asks for, and gives {given}",
                    asked.points
                ),
            ));
        }
    }
    refused
}

/// The questions of `sections`, by references to their paths in `root`.
fn placed(sections: &[Section<'_>], root: &Root) -> Vec<Vec<PlacedQuestion>> {
    let (mut items, mut sets) = (root.items.iter(), root.sections.iter());
    let sections = sections.iter().map(|section| {
        let questions = section.questions.iter();
        let questions = questions.filter_map(|(_, question)| match question {
            Question::Item(..) => items
                .next()
                .map(|item| PlacedQuestion::Item(href(&item.path))),
            Question::QuestionSet(..) => sets
                .next()
                .map(|set| PlacedQuestion::QuestionSet(href(&set.path))),
        });
        questions.collect()
    });
    sections.collect()
}

#[cfg(test)]
mod tests {
    use provatia_authoring::templates::TEMPLATES;
    use serde_json::json;

    use super::*;

    #[test]
    fn a_question_is_named_by_a_reference_in_which_its_path_is_encoded() {
        let item = "itm_00000000000000000000000001";
        let root = json!({
            "id": "rot_00000000000000000000000001",
            "items": [{ "item": item, "version": 1, "path": "items/100%/q#2.xml" }],
            "sections": [],
        });
        let root: Root = serde_json::from_value(root).expect("a root");
        let item = Question::Item(item.parse().expect("an item"), None);
        let section = Section {
            asked: &TEMPLATES[0].parts[0].sections[0],
            pointer: String::new(),
            questions: vec![(String::new(), item)],
        };
        let reference = "items/100%25/q%232.xml".to_owned();
        assert_eq!(
            placed(&[section], &root),
            [[PlacedQuestion::Item(reference)]]
        );
    }
}
