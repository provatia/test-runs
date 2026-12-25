//! What a caller supplies when it creates a test session beside the content
//! and the time: the seed, the context, additional testing time, and the
//! schedule of test parts; and the context as a session holds it (QTI 3.0.1
//! information model, sections 2.2.2.1 and 5.34).

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::pnp::AdditionalTime;
use provatia_qti::{AssessmentTest, BaseType, Cardinality, Identifier, VariableValue};

use super::{PartWindow, TestContent, TestInputError};
use crate::item_session::{Context, ItemContent, QTI_CONTEXT, is_qti_context};
use crate::saved::RestoreError;

/// What a test session is created with.
#[derive(Debug, Clone, PartialEq)]
pub struct TestSetup {
    /// The seed every random choice of the session is drawn from.
    pub seed: u64,
    /// The context of the session: the fields of `QTI_CONTEXT`, and values
    /// of the context variables the test or its items declare, which the
    /// test's expressions and the session of each item read.
    pub context: Context,
    /// The additional testing time, which adjusts every maximum time limit
    /// of the session, or `None` for none.
    pub additional_time: Option<AdditionalTime>,
    /// The time added to the maximum of each timed unit named, the test or a
    /// test part, section, or item reference by its identifier, in place of
    /// `additional_time`, which applies to every other unit.
    pub unit_additional_time: BTreeMap<Identifier, Duration>,
    /// When each test part named opens and closes, which the session enters
    /// no earlier than its opening and leaves at its close, later by the
    /// time added and granted to it; empty for no schedule.
    pub part_schedule: BTreeMap<Identifier, PartWindow>,
}

impl TestSetup {
    /// The setup that supplies `seed` alone.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            context: Context::default(),
            additional_time: None,
            unit_additional_time: BTreeMap::new(),
            part_schedule: BTreeMap::new(),
        }
    }
}

/// The context a test session holds: the built-in `QTI_CONTEXT`, and the
/// values supplied for context variables, each declared by the test or by an
/// item of it, which takes the value of each variable it declares.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SessionContext {
    /// The built-in `QTI_CONTEXT`: a record of the fields supplied.
    pub(crate) qti_context: VariableValue,
    /// The values supplied, by context variable.
    pub(super) values: BTreeMap<Identifier, VariableValue>,
}

impl SessionContext {
    /// The context `supplied` gives a session of `content`, or `None` when
    /// it supplies nothing.
    ///
    /// Rejects a value of a variable neither the test nor an item of it
    /// declares as a context variable, and one that does not have the
    /// cardinality and base type of each declaration of its variable.
    pub(super) fn of(
        content: &TestContent,
        supplied: Context,
    ) -> Result<Option<Self>, TestInputError> {
        let qti_context = supplied.qti_context();
        let mut values = BTreeMap::new();
        for (identifier, value) in supplied.variables {
            let value = value.normalized();
            let declared = declarations(content, &identifier);
            if declared.is_empty() || !fits_each(&value, &declared) {
                return Err(TestInputError::ContextVariable(identifier));
            }
            values.insert(identifier, value);
        }
        Ok(
            (!qti_context.is_null() || !values.is_empty()).then_some(Self {
                qti_context,
                values,
            }),
        )
    }

    /// The value of the test's context variable `identifier`, the value
    /// supplied or else its declared default; `None` for a variable the test
    /// does not declare.
    pub(crate) fn test_value(
        context: Option<&Self>,
        test: &AssessmentTest,
        identifier: &Identifier,
    ) -> Option<VariableValue> {
        let declaration = test.context_declaration(identifier)?;
        let supplied = context.and_then(|context| context.values.get(identifier));
        Some(supplied.cloned().unwrap_or_else(|| {
            declaration
                .default_value
                .as_ref()
                .map_or(VariableValue::Null, |default| {
                    VariableValue::from_declared(declaration.cardinality, &default.values)
                })
        }))
    }

    /// The values supplied for the context variables `item` declares.
    pub(super) fn item_values(
        context: Option<&Self>,
        item: &ItemContent,
    ) -> BTreeMap<Identifier, VariableValue> {
        context.map_or_default(|context| item.context_values(&context.values))
    }

    /// Checks the context, restored, against `content`: `QTI_CONTEXT` is
    /// NULL or a record of its fields, and each value is of a context
    /// variable the test or an item delivered with it declares, with the
    /// cardinality and base type of each declaration.
    pub(super) fn check(&self, content: &TestContent) -> Result<(), RestoreError> {
        if !is_qti_context(&self.qti_context) {
            return Err(RestoreError::MistypedVariable(QTI_CONTEXT.clone()));
        }
        for (identifier, value) in &self.values {
            match declarations(content, identifier) {
                declared if declared.is_empty() => {
                    return Err(RestoreError::UndeclaredVariable(identifier.clone()));
                }
                declared if !fits_each(value, &declared) => {
                    return Err(RestoreError::MistypedVariable(identifier.clone()));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The cardinality and base type of each declaration of the context
/// variable `identifier` by the test or an item of `content` as delivered,
/// for which its values were supplied, whatever a version that corrects the
/// item declares.
fn declarations(
    content: &TestContent,
    identifier: &Identifier,
) -> Vec<(Cardinality, Option<BaseType>)> {
    let test = content
        .test()
        .context_declaration(identifier)
        .map(|declaration| (declaration.cardinality, declaration.base_type));
    let items = content.places().iter().filter_map(|place| {
        content
            .delivered_item(&place.key.reference)?
            .context_declaration(identifier)
            .map(|declaration| (declaration.cardinality, declaration.base_type))
    });
    test.into_iter().chain(items).collect()
}

/// Whether `value` has the cardinality and base type of each of `declared`.
fn fits_each(value: &VariableValue, declared: &[(Cardinality, Option<BaseType>)]) -> bool {
    declared
        .iter()
        .all(|(cardinality, base_type)| value.fits(*cardinality, *base_type))
}
