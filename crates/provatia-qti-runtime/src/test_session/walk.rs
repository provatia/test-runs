//! The walk over the parts of a test, when its content is built: it finds
//! each item reference with its item and its place, and what the test
//! parts, the sections, and the references declare.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::content::TestRubricBlock;
use provatia_qti::expression::Expression;
use provatia_qti::{
    AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentTest, Controls,
    Identifier, Lexical, SectionAssembly, SectionMember, TestPartSection,
};

use super::ItemKey;
use super::content::{Heading, Place, TestContentError};
use super::control::ItemControl;
use super::plan::{self, ItemMember, Member, PartPlan, Placement, Selection};
use super::timing::Limits;
use crate::item_session::ItemContent;

/// What the walks over the parts of a test have found.
pub(super) struct Walked {
    /// The items the walks have still to find, by reference identifier.
    items: BTreeMap<Identifier, Arc<ItemContent>>,
    /// The places of the item references found, in document order.
    pub(super) places: Vec<Place>,
    /// The identifiers of the sections and section references walked.
    pub(super) sections: BTreeSet<Identifier>,
    /// The title and visibility of each section walked, by its identifier.
    pub(super) headings: BTreeMap<Identifier, Heading>,
    /// The item references inside a section that selects with replacement.
    pub(super) numbered: BTreeSet<Identifier>,
    /// Whether no section walked selects or shuffles its members.
    pub(super) fixes_plan: bool,
    /// The pre-conditions of the test parts, sections, and item references
    /// walked, each with the identifier of what declares it, in document
    /// order.
    pub(super) pre_conditions: Vec<(Identifier, Expression)>,
    /// Their branch rules, each with the identifier of what declares it and
    /// its target, in document order.
    pub(super) branch_rules: Vec<(Identifier, Identifier, Expression)>,
    /// The template defaults of the item references walked, each with the
    /// identifier of the reference and of its template variable, in
    /// document order.
    pub(super) template_defaults: Vec<(Identifier, Identifier, Expression)>,
    /// Their time limits, by the identifier of what declares them.
    pub(super) time_limits: BTreeMap<Identifier, Limits>,
    /// The rubric blocks of the test parts and sections walked that declare
    /// any, by identifier.
    pub(super) rubric_blocks: BTreeMap<Identifier, Vec<TestRubricBlock>>,
    /// The CAT engine of each section walked that selects adaptively, by the
    /// section's identifier.
    pub(super) adaptive: BTreeMap<Identifier, String>,
    /// The section each section reference walked includes, where its
    /// identifier is another than that of the reference.
    included: BTreeMap<Identifier, Identifier>,
}

impl Walked {
    /// What the walks over the parts of `test`, with the section documents
    /// `sections` gives and the items `items` gives, find, and the test
    /// parts as their selection and ordering rules see them.
    pub(super) fn of(
        test: &AssessmentTest,
        sections: &BTreeMap<Identifier, AssessmentSection>,
        items: BTreeMap<Identifier, Arc<ItemContent>>,
    ) -> Result<(Self, Vec<PartPlan>), TestContentError> {
        let mut walked = Walked {
            items,
            places: Vec::new(),
            sections: BTreeSet::new(),
            headings: BTreeMap::new(),
            numbered: BTreeSet::new(),
            fixes_plan: true,
            pre_conditions: Vec::new(),
            branch_rules: Vec::new(),
            template_defaults: Vec::new(),
            time_limits: BTreeMap::new(),
            rubric_blocks: BTreeMap::new(),
            adaptive: BTreeMap::new(),
            included: BTreeMap::new(),
        };
        let mut parts = Vec::new();
        for part in &test.test_parts {
            walked.conditioned(&part.identifier, &part.controls);
            walked.add_rubric_blocks(&part.identifier, &part.rubric_blocks);
            let mut walk = Walk {
                documents: sections,
                test_part: &part.identifier,
                enclosing: Vec::new(),
                replacing: 0,
                control: ItemControl::default().within(part.controls.item_session_control.as_ref()),
                walked: &mut walked,
            };
            let mut members = Vec::new();
            for section in &part.sections {
                let member = match section {
                    TestPartSection::Section(section) => walk.section(section)?,
                    TestPartSection::SectionRef(section_ref) => walk.section_ref(section_ref)?,
                };
                members.push(Member::Section(member));
            }
            parts.push(PartPlan {
                identifier: part.identifier.clone(),
                members,
            });
        }
        // A branch to a reference leads to the section in its place.
        for (_, target, _) in &mut walked.branch_rules {
            if let Some(section) = walked.included.get(target) {
                target.clone_from(section);
            }
        }
        // "Branch rules which target items in an adaptive section are also
        // not permitted, and such branch rules should also be ignored" (CAT
        // 1.0 implementation guide, section 2.3).
        let pooled: BTreeSet<&Identifier> = walked
            .places
            .iter()
            .filter(|place| {
                place
                    .sections
                    .iter()
                    .any(|section| walked.adaptive.contains_key(section))
            })
            .map(|place| &place.key.reference)
            .collect();
        walked
            .branch_rules
            .retain(|(_, target, _)| !pooled.contains(target));
        Ok((walked, parts))
    }

    /// Records `blocks`, the rubric blocks of `holder`.
    fn add_rubric_blocks(&mut self, holder: &Identifier, blocks: &[TestRubricBlock]) {
        if !blocks.is_empty() {
            self.rubric_blocks
                .entry(holder.clone())
                .or_default()
                .extend(blocks.iter().cloned());
        }
    }

    /// Records the pre-conditions, branch rules, and time limits `controls`,
    /// of `holder`, declares.
    fn conditioned(&mut self, holder: &Identifier, controls: &Controls) {
        self.pre_conditions.extend(
            controls
                .pre_conditions
                .iter()
                .map(|condition| (holder.clone(), condition.expression.clone())),
        );
        if let Some(limits) = &controls.time_limits {
            self.time_limits.insert(holder.clone(), Limits::of(limits));
        }
        self.branch_rules.extend(
            controls
                .branch_rules
                .iter()
                .map(|rule| (holder.clone(), rule.target.clone(), rule.expression.clone())),
        );
    }
}

/// The walk over the sections of a test part, in document order, that finds
/// its item references and the item each names, and the selection and
/// ordering rules of its sections.
struct Walk<'w> {
    /// The section documents, by the identifier of the reference that
    /// includes each.
    documents: &'w BTreeMap<Identifier, AssessmentSection>,
    /// The identifier of the test part walked.
    test_part: &'w Identifier,
    /// The sections and section references that hold the walk's place,
    /// outermost first.
    enclosing: Vec<Identifier>,
    /// How many of the sections that hold the walk's place select with
    /// replacement.
    replacing: usize,
    /// The item session control the test part and the sections that hold
    /// the walk's place declare.
    control: ItemControl,
    walked: &'w mut Walked,
}

impl Walk<'_> {
    /// Walks `section` and what it holds.
    fn section(
        &mut self,
        section: &AssessmentSection,
    ) -> Result<plan::SectionMember, TestContentError> {
        let (selection, shuffled) = match &section.assembly {
            SectionAssembly::Rules {
                selection,
                ordering,
            } => (
                selection.as_ref().map(|selection| Selection {
                    count: usize::try_from(*selection.select.value()).unwrap_or(0),
                    with_replacement: is_true(selection.with_replacement.as_ref()),
                }),
                ordering
                    .as_ref()
                    .is_some_and(|ordering| is_true(ordering.shuffle.as_ref())),
            ),
            SectionAssembly::Adaptive(_) => (None, false),
        };
        let adaptive = if let SectionAssembly::Adaptive(selection) = &section.assembly {
            let engine = selection.adaptive_engine_ref.href.clone();
            self.walked
                .adaptive
                .insert(section.identifier.clone(), engine);
            Some(section.identifier.clone())
        } else {
            None
        };
        let replacing = selection.is_some_and(|selection| selection.with_replacement);
        self.walked.fixes_plan &= selection.is_none() && !shuffled && adaptive.is_none();
        self.enter(&section.identifier);
        self.walked.headings.insert(
            section.identifier.clone(),
            Heading {
                title: section.title.clone(),
                visible: *section.visible.value(),
            },
        );
        self.walked
            .conditioned(&section.identifier, &section.controls);
        self.walked
            .add_rubric_blocks(&section.identifier, &section.rubric_blocks);
        self.replacing += usize::from(replacing);
        let enclosing = self.control;
        self.control = enclosing.within(section.controls.item_session_control.as_ref());
        let mut members = Vec::new();
        for member in &section.members {
            self.member(member, &mut members)?;
        }
        self.control = enclosing;
        self.replacing -= usize::from(replacing);
        self.enclosing.pop();
        Ok(plan::SectionMember {
            placement: Placement {
                required: is_true(section.required.as_ref()),
                fixed: is_true(section.fixed.as_ref()),
            },
            kept_together: *section.visible.value()
                || section
                    .keep_together
                    .as_ref()
                    .is_none_or(|keep_together| *keep_together.value()),
            selection,
            shuffled,
            adaptive,
            members,
        })
    }

    /// Walks `member`, a member of the section the walk is in, and what it
    /// holds or stands for, adding to `members` what the section's rules
    /// arrange.
    fn member(
        &mut self,
        member: &SectionMember,
        members: &mut Vec<Member>,
    ) -> Result<(), TestContentError> {
        match member {
            SectionMember::ItemRef(item_ref) => {
                self.item_ref(item_ref)?;
                members.push(Member::Item(ItemMember {
                    reference: item_ref.identifier.clone(),
                    placement: Placement {
                        required: is_true(item_ref.required.as_ref()),
                        fixed: is_true(item_ref.fixed.as_ref()),
                    },
                }));
            }
            SectionMember::Section(section) => {
                members.push(Member::Section(self.section(section)?));
            }
            SectionMember::SectionRef(section_ref) => {
                members.push(Member::Section(self.section_ref(section_ref)?));
            }
            SectionMember::Include(include) => {
                for member in include.fallback_contents() {
                    self.member(member, members)?;
                }
            }
        }
        Ok(())
    }

    /// Walks the section document `section_ref` includes, whose section
    /// stands in the place of the reference: the test "should behave exactly
    /// the same as a document that has all the same sections aggregated in
    /// one document" (QTI 3.0.1 information model, section 7.5). The items
    /// of a section of another identifier are in the reference too.
    fn section_ref(
        &mut self,
        section_ref: &AssessmentSectionRef,
    ) -> Result<plan::SectionMember, TestContentError> {
        let documents = self.documents;
        let document = documents
            .get(&section_ref.identifier)
            .ok_or_else(|| TestContentError::MissingSection(section_ref.identifier.clone()))?;
        if self.enclosing.contains(&section_ref.identifier) {
            return Err(TestContentError::NestedInItself(
                section_ref.identifier.clone(),
            ));
        }
        if document.identifier == section_ref.identifier {
            return self.section(document);
        }
        self.walked
            .included
            .insert(section_ref.identifier.clone(), document.identifier.clone());
        self.enter(&section_ref.identifier);
        let section = self.section(document);
        self.enclosing.pop();
        section
    }

    /// Records the place of `item_ref`, with its item.
    fn item_ref(&mut self, item_ref: &AssessmentItemRef) -> Result<(), TestContentError> {
        let reference = &item_ref.identifier;
        let item = self
            .walked
            .items
            .remove(reference)
            .ok_or_else(|| TestContentError::MissingItem(reference.clone()))?;
        if self.replacing > 0 {
            self.walked.numbered.insert(reference.clone());
        }
        self.walked.conditioned(reference, &item_ref.controls);
        for default in &item_ref.template_defaults {
            let template = &default.template_identifier;
            if item.template_declaration(template).is_none() {
                return Err(TestContentError::TemplateDefault {
                    reference: reference.clone(),
                    template: template.clone(),
                });
            }
            self.walked.template_defaults.push((
                reference.clone(),
                template.clone(),
                default.expression.clone(),
            ));
        }
        self.walked.places.push(Place {
            key: ItemKey::from(reference.clone()),
            test_part: self.test_part.clone(),
            sections: self.enclosing.clone(),
            categories: item_ref
                .category
                .as_ref()
                .map_or_else(Vec::new, |category| category.0.clone()),
            control: self
                .control
                .within(item_ref.controls.item_session_control.as_ref()),
            weights: item_ref
                .weights
                .iter()
                .map(|weight| (weight.identifier.clone(), *weight.value.value()))
                .collect(),
            mappings: item_ref
                .variable_mappings
                .iter()
                .map(|mapping| {
                    (
                        mapping.target_identifier.clone(),
                        mapping.source_identifier.clone(),
                    )
                })
                .collect(),
            item,
        });
        Ok(())
    }

    /// Enters the section or section reference `identifier`.
    fn enter(&mut self, identifier: &Identifier) {
        self.walked.sections.insert(identifier.clone());
        self.enclosing.push(identifier.clone());
    }
}

/// Whether a boolean attribute is given and true; an absent one is false.
fn is_true(attribute: Option<&Lexical<bool>>) -> bool {
    attribute.is_some_and(|value| *value.value())
}
