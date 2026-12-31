//! The variables of a test that its expressions read: what they may name when
//! they are built, and their values as a session runs. A test names an item
//! variable as [`ItemVariableName`] reads it. Outcome processing also reads
//! the durations of the test, `duration`, and of its parts and sections, such
//! as `S1.duration` (section 2.8.5), and an item's outcome variable by the
//! name a variable mapping of its reference gives it (section 7.48).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{
    AssessmentTest, BaseType, Cardinality, Identifier, ItemVariableName, OutcomeDeclaration,
    ResponseDeclaration, Single, VariableValue,
};

use super::setup::SessionContext;
use super::{ItemKey, Place, TestContent, TestSession, item_subset};
use crate::expression::{
    ItemScope, ItemSubsetExpression, Pattern, Scope, Tables, Variables, Work, holds_text,
};
use crate::item_session::{BuiltIn, ItemSession, QTI_CONTEXT};
use crate::random::Random;
use crate::unsupported::ItemSupportError;

/// What the expressions of a test may name: the test's outcome variables,
/// its context variables and the built-in `QTI_CONTEXT`, and, given the
/// places of its item references, the variables of its items; in outcome
/// processing, also the durations of the test, its parts, and its sections.
pub(crate) struct TestScope<'t> {
    pub(crate) test: &'t AssessmentTest,
    /// The index of each of the test's outcome declarations, by identifier.
    pub(crate) outcomes: &'t BTreeMap<Identifier, usize>,
    /// The places of the test's item references, by identifier, when the
    /// expressions may read the variables of items.
    pub(crate) places: Option<&'t BTreeMap<Identifier, &'t Place>>,
    /// The identifiers of the test's parts and sections, when the
    /// expressions are those of outcome processing.
    pub(crate) groups: Option<&'t BTreeSet<Identifier>>,
    /// The tables that the expressions and the rules share.
    pub(crate) tables: &'t Tables,
}

impl<'t> TestScope<'t> {
    /// The declaration of the test's outcome variable `identifier`.
    pub(crate) fn outcome(&self, identifier: &Identifier) -> Option<&'t OutcomeDeclaration> {
        let index = *self.outcomes.get(identifier)?;
        self.test.outcome_declarations.get(index)
    }

    /// The place of the item reference an item variable `identifier` names,
    /// and the variable's identifier, as a variable mapping of the
    /// reference maps it in outcome processing, when it names one.
    fn item_variable(&self, identifier: &Identifier) -> Option<(&Place, Identifier)> {
        let places = self.places?;
        let named = ItemVariable::of(identifier, |reference| places.contains_key(reference))?;
        let place = places.get(&named.key.reference)?;
        let variable = if self.groups.is_some() {
            item_subset::mapped(place, &named.variable).clone()
        } else {
            named.variable
        };
        Some((*place, variable))
    }

    /// Whether the variable `identifier` names, one the expressions may
    /// read, holds at most one value, and none of text, whose length nothing
    /// bounds.
    pub(crate) fn bounded(&self, identifier: &Identifier) -> bool {
        let bounded = |cardinality: Cardinality, base_type: Option<BaseType>| {
            cardinality == Cardinality::Single
                && base_type.is_some_and(|base_type| !holds_text(base_type))
        };
        if let Some(outcome) = self.outcome(identifier) {
            return bounded(outcome.cardinality, outcome.base_type);
        }
        if is_context(self.test, identifier) {
            return self
                .test
                .context_declaration(identifier)
                .is_some_and(|declaration| {
                    bounded(declaration.cardinality, declaration.base_type)
                });
        }
        self.duration(identifier)
            || self
                .item_variable(identifier)
                .is_some_and(|(place, variable)| {
                    BuiltIn::from_token(variable.as_str()).is_some()
                        || place.item.declared(&variable).is_some_and(|declared| {
                            bounded(declared.cardinality, declared.base_type)
                        })
                })
    }

    /// Whether `identifier` names the duration of the test or of one of its
    /// parts or sections, which outcome processing reads.
    fn duration(&self, identifier: &Identifier) -> bool {
        self.groups
            .is_some_and(|groups| match Timed::named(identifier) {
                Some(Timed::Test) => true,
                Some(Timed::Group(group)) => groups.contains(&group),
                None => false,
            })
    }
}

impl Scope for TestScope<'_> {
    fn variable<'i>(&self, identifier: &'i Identifier) -> Result<&'i Identifier, ItemSupportError> {
        if self.outcome(identifier).is_some()
            || is_context(self.test, identifier)
            || self.duration(identifier)
        {
            return Ok(identifier);
        }
        if let Some((place, variable)) = self.item_variable(identifier) {
            ItemScope {
                item: place.item.item(),
                declarations: place.item.declarations(),
                spaces: &BTreeMap::new(),
                tables: self.tables,
            }
            .variable(&variable)?;
            return Ok(identifier);
        }
        Err(ItemSupportError::UndeclaredVariable(identifier.clone()))
    }

    fn response(&self, identifier: &Identifier) -> Result<&ResponseDeclaration, ItemSupportError> {
        self.item_variable(identifier)
            .and_then(|(place, variable)| place.item.response_declaration(&variable))
            .ok_or_else(|| ItemSupportError::UndeclaredVariable(identifier.clone()))
    }

    fn parameter(&self, identifier: &Identifier) -> bool {
        self.outcome(identifier).is_some()
    }

    fn template(&self, _identifier: &Identifier) -> bool {
        false
    }

    fn tables(&self) -> &Tables {
        self.tables
    }

    fn outcome_processing(&self) -> bool {
        self.groups.is_some()
    }
}

/// The variables of a test session as its expressions read them while it
/// runs: its outcome variables, and the variables of the item sessions it
/// holds, an item the candidate was never at as its session is derived;
/// in outcome processing, also the durations of the test, its parts, and
/// its sections, the subsets of its items, and the weights and variable
/// mappings of its item references.
pub(crate) struct RunningVariables<'s> {
    pub(crate) session: &'s TestSession,
    pub(crate) content: &'s TestContent,
    pub(crate) random: &'s Random,
    pub(crate) work: &'s Work,
    pub(crate) outcome_processing: bool,
    /// The test's outcomes whose value rests on a score still awaited.
    pub(crate) unsettled: &'s BTreeSet<Identifier>,
    /// Set once an expression reads one of them, a score still awaited, or a
    /// number drawn at random, which is another where a score decides what is
    /// drawn before it.
    pub(crate) reads_unsettled: &'s Cell<bool>,
    /// The sessions of the items that hold none, by position, each derived
    /// once for the expressions that read it.
    pub(crate) derived: RefCell<BTreeMap<usize, ItemSession>>,
}

impl RunningVariables<'_> {
    /// The value `read` reads from the item session of the item variable
    /// `identifier` names, with the content of its item and its place, or
    /// NULL.
    fn item(
        &self,
        identifier: &Identifier,
        read: impl Fn(&ItemSession, &Place, &Identifier) -> VariableValue,
    ) -> VariableValue {
        let named = ItemVariable::of(identifier, |reference| {
            self.content.place(reference).is_some()
        });
        named
            .and_then(|named| {
                let position = self
                    .session
                    .position_of(&named.key)
                    .or_else(|| self.last_instance(&named.key))?;
                let instance = self.session.items.get(&position)?;
                let place = self.session.place_at(self.content, position)?;
                let variable = if self.outcome_processing {
                    item_subset::mapped(place, &named.variable)
                } else {
                    &named.variable
                };
                if let Some(session) = &instance.session {
                    return Some(read(session, place, variable));
                }
                let mut derived = self.derived.borrow_mut();
                let session = derived.entry(position).or_insert_with(|| {
                    let instance = (position, instance);
                    self.session.derived_session(self.content, place, instance)
                });
                Some(read(session, place, variable))
            })
            .unwrap_or(VariableValue::Null)
    }

    /// The position of the last item presented of those that `key` names
    /// without its number, or of the last where none was presented, where a
    /// section selects with replacement and the items of its test part are
    /// submitted together: a variable named so "is taken from the last
    /// instance submitted if submission is simultaneous, otherwise it is
    /// undefined" (section 2.11.1.2).
    fn last_instance(&self, key: &ItemKey) -> Option<usize> {
        let (_, place) = self.content.place(&key.reference)?;
        if key.occurrence.is_some() || !self.content.simultaneous(&place.test_part) {
            return None;
        }
        let instances = self.session.items.iter().rev().filter(|(position, _)| {
            self.session
                .key_at(**position)
                .is_some_and(|held| held.reference == key.reference)
        });
        let mut presented = instances.clone().filter(|(_, instance)| {
            let session = instance.session.as_ref();
            session.is_some_and(|session| session.num_attempts() > 0)
        });
        let last = presented.next().or_else(|| instances.clone().next());
        last.map(|(position, _)| *position)
    }

    /// The duration `identifier` names, of the test or of one of its parts
    /// or sections, in outcome processing, or `None`.
    fn duration(&self, identifier: &Identifier) -> Option<VariableValue> {
        if !self.outcome_processing {
            return None;
        }
        let spent = match Timed::named(identifier)? {
            Timed::Test => self.session.test_duration,
            Timed::Group(group) => {
                let group = self.content.group(&group)?;
                self.session
                    .durations
                    .get(group)
                    .copied()
                    .unwrap_or_default()
            }
        };
        Some(VariableValue::Single(Single::Duration(spent.as_secs_f64())))
    }
}

impl Variables for RunningVariables<'_> {
    fn value(&self, identifier: &Identifier) -> VariableValue {
        if let Some(value) = self.session.outcomes.get(identifier) {
            if self.unsettled.contains(identifier) {
                self.reads_unsettled.set(true);
            }
            return value.clone();
        }
        let context = self.session.context.as_ref();
        if let Some(value) = context_value(context, self.content.test(), identifier) {
            return value;
        }
        if let Some(duration) = self.duration(identifier) {
            return duration;
        }
        self.item(identifier, |session, place, variable| {
            let in_adaptive = self.content.in_adaptive(place);
            if session.is_unsettled(&place.item, in_adaptive, variable) {
                self.reads_unsettled.set(true);
            }
            session.submitted(variable)
        })
    }

    fn correct(&self, identifier: &Identifier) -> VariableValue {
        self.item(identifier, |session, place, variable| {
            session.correct_response(&place.item, variable)
        })
    }

    fn default(&self, identifier: &Identifier) -> VariableValue {
        if self.session.outcomes.contains_key(identifier)
            || is_context(self.content.test(), identifier)
        {
            return outcome_default(self.content, identifier);
        }
        self.item(identifier, |session, place, variable| {
            session.default_value(&place.item, variable)
        })
    }

    fn random(&self) -> &Random {
        self.reads_unsettled.set(true);
        self.random
    }

    // A test declares no template variable, which alone holds a pattern.
    fn pattern(&self, _identifier: &Identifier) -> Option<&Pattern> {
        None
    }

    fn work(&self) -> &Work {
        self.work
    }

    fn weighted(&self, identifier: &Identifier, weight: &Identifier) -> VariableValue {
        let factor = ItemVariable::of(identifier, |reference| {
            self.content.place(reference).is_some()
        })
        .and_then(|named| self.content.place(&named.key.reference))
        .map(|(_, place)| item_subset::weight_of(place, weight));
        let value = self.value(identifier);
        match factor {
            Some(factor) => item_subset::weighted(value, factor),
            // A test outcome variable takes no weight.
            None => value,
        }
    }

    fn items(&self, expression: &ItemSubsetExpression) -> VariableValue {
        item_subset::value(self.session, self.content, expression, self.reads_unsettled)
    }
}

/// Whether `identifier` names a variable of an item of `content`, or the
/// duration of its test or of one of its parts or sections.
pub(crate) fn names_a_unit(content: &TestContent, identifier: &Identifier) -> bool {
    let timed = match Timed::named(identifier) {
        Some(Timed::Test) => true,
        Some(Timed::Group(group)) => content.group(&group).is_some(),
        None => false,
    };
    timed || ItemVariable::of(identifier, |item| content.place(item).is_some()).is_some()
}

/// What a duration outcome processing reads is the time of.
enum Timed {
    /// The test, whose duration is `duration`.
    Test,
    /// The test part or section whose identifier comes before the period
    /// of a duration such as `S1.duration`.
    Group(Identifier),
}

impl Timed {
    /// What the duration `identifier` names is the time of, or `None` when
    /// it names no duration.
    fn named(identifier: &Identifier) -> Option<Self> {
        let text = identifier.as_str();
        let duration = BuiltIn::Duration.token();
        if text == duration {
            return Some(Self::Test);
        }
        let group = text.strip_suffix(duration)?.strip_suffix('.')?;
        group.parse().ok().map(Self::Group)
    }
}

/// An item variable as a test names it.
struct ItemVariable {
    key: ItemKey,
    variable: Identifier,
}

impl ItemVariable {
    /// The item variable `identifier` names in a test whose item references
    /// `is_reference` accepts.
    fn of(identifier: &Identifier, is_reference: impl Fn(&Identifier) -> bool) -> Option<Self> {
        let named = ItemVariableName::of(identifier, |reference| {
            reference.parse().is_ok_and(|it| is_reference(&it))
        })?;
        Some(Self {
            key: ItemKey {
                reference: named.reference.parse().ok()?,
                occurrence: named.instance,
            },
            variable: named.variable.parse().ok()?,
        })
    }
}

/// The default value the test of `content` declares for its outcome or
/// context variable `identifier`, or NULL.
fn outcome_default(content: &TestContent, identifier: &Identifier) -> VariableValue {
    let declared = content
        .outcome_declaration(identifier)
        .map(|declaration| (declaration.cardinality, declaration.default_value.as_ref()))
        .or_else(|| {
            content
                .test()
                .context_declaration(identifier)
                .map(|declaration| (declaration.cardinality, declaration.default_value.as_ref()))
        });
    declared
        .and_then(|(cardinality, default)| {
            Some(VariableValue::from_declared(cardinality, &default?.values))
        })
        .unwrap_or(VariableValue::Null)
}

/// Whether `identifier` names a context variable of `test`, or the built-in
/// `QTI_CONTEXT`, which every test has (QTI 3.0.1 information model,
/// section 2.2.2.1).
fn is_context(test: &AssessmentTest, identifier: &Identifier) -> bool {
    *identifier == *QTI_CONTEXT || test.context_declaration(identifier).is_some()
}

/// The value of the context variable `identifier` of `test`, or of
/// `QTI_CONTEXT`, in a session with the context `context`; `None` for an
/// identifier that names neither.
fn context_value(
    context: Option<&SessionContext>,
    test: &AssessmentTest,
    identifier: &Identifier,
) -> Option<VariableValue> {
    if *identifier == *QTI_CONTEXT {
        return Some(context.map_or(VariableValue::Null, |context| context.qti_context.clone()));
    }
    SessionContext::test_value(context, test, identifier)
}
